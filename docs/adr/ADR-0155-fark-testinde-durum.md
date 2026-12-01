# ADR-0155: Fark Testinde Durum — Register, `prev()` ve `prev()`'li Değişmez Üretilir; Model Vektör Dizisi Üzerinde Çevrim Çevrim Koşar

> Statü: Uygulandı — 2026-12-01
> İlgili: ADR-0108 (model derleyiciden bağımsız kalır; harness'ın çevrim düzeni, karşılaştırma anı ve yeni biçimler bu ADR'de), ADR-0144 (kapsam raporunun durum satırları ve beklenen ret ölçütünün durum tablosu bu ADR'de), ADR-0040 (`prev()`; §5'in ilk döngüsü model için tanımsız), ADR-0064 (`--emit=sva`'da `$past`'in reset içindeki örneği; ölçüm), ADR-0141 (`prev()`'in genişliği ve işareti; aşamanın v0.1.3'te yeniden bulduğu hata, #413), ADR-0151 (E2021; durum tablosunun reset satırları, #209)
> Issue: #458 (aşama 2; yeniden bulunan #413, ret tablosunda #209)
> Tarih: 2026-12-01
> Etkilenen: `crates/volt-difftest/src/state.rs` (YENİ), `crates/volt-difftest/src/{gen,harness,run,coverage,reject,lib}.rs`, `crates/volt-difftest/examples/volt-difftest-run.rs` (YENİ), `crates/volt-difftest/examples/volt-difftest-reject.rs`, `crates/volt-difftest/tests/state_tests.rs` (YENİ), `crates/volt-difftest/tests/{coverage_tests,reject_tests}.rs`, `crates/volt-driver/tests/difftest_reject_tests.rs`, `CHANGELOG.md`

## Sorun

Fark testinin üreteci (ADR-0108, ADR-0144) yalnız kombinasyonel ifade
üretiyordu: register, `on` bloğu, reset, `prev()` ve `prev()`'li kontrat
yoktu. Son üç sürümün sessiz yanlışları (#208, #209, #507) register, reset
ve saat ailesindendi; #413 (`prev()`'in yardımcı register'ının genişliği ve
işareti) de öyleydi. Üreteç bunların hiçbirini üretemezdi. #458'in aşama
2'si register'ı, `prev(x)`'i, `prev(x, N)`'i ve `prev()`'li değişmezi
ister; model vektör dizisi üzerinde çevrim çevrim koşar, reset değeri
0'dan başlar; aşama #413'ü onu hâlâ taşıyan v0.1.3'te bulmalıdır.

## Karar

### 1. Harness: saat, reset dizisi, çevrim, karşılaştırma anı

Testbench (`harness::testbench`) değişmez, tek satır ekler:

1. `rst = 1` iken bir saat kenarı (reset kenarı), sonra `rst = 0`.
2. Her vektör i (çevrim i) için girişler yazılır, `#1` beklenir, girişler
   ve çıkışlar basılır (`I`, `R`), çevrimin kenar zamanı basılır
   (`C <i> <zaman>`, yeni), saatin yükselen kenarı üretilir.

Çıkışlar kenardan önce okunur: çevrim i'nin değeri girişlerin ve
register'ların kenar i'den önceki değeriyle hesaplanır. Kontratlar kenar
i'de örneklenir (`@(posedge clk) disable iff (rst)`), yine çevrim i'nin
değerleriyle. Verilator kontrat iletisini zamanıyla basar
(`[6000] %Error: Dt.sv:71: Assertion failed …`); koşucu zamanı `C`
satırlarıyla çevrime eşler (Verilator 5.054'te ikisi de pikosaniye). Kenar
durumu i'den i + 1'e taşır.

### 2. Model: durum ve güncelleme sırası (`state.rs`)

| Kural | Model | Kaynak |
|---|---|---|
| Reset değeri | Çevrim 0'da her register bildirimindeki sabit değerdedir (register'ın tipine check kipinde atanır) | sv-mapping.md §3, §4; type-inference.md §5, §6 |
| `on clk { r <= e }` | Kenar i'de `r` çevrim i'nin değerleriyle hesaplanan `e`'yi alır; bütün register'lar aynı kenarda, kenardan önceki değerlerle (`<=`) | sv-mapping.md §4, §19.2 |
| `if c { r <= a }` | c yanlışsa `r` değerini tutar | sv-mapping.md §4 (`if (enable) count <= …`) |
| `if c { r <= a } else { r <= b }` | c'ye göre | sv-mapping.md §4 |
| Atamanın değeri | Register'ın tipine check kipinde (ADR-0041 itmesi, `Model::eval_check`) | type-inference.md §5 |
| x | Bir değer x ise (sıfıra bölme, sınır dışı değişken seçim) register bilinmez olur, yeniden atanana kadar; onu okuyan ifade o çevrimde karşılaştırılmaz | ADR-0035; ADR-0108 (x karşılaştırılmaz) |
| `prev(x)`, `prev(x, N)` | Çevrim i'de x'in çevrim i − N'deki değeri, x'in tipinde (esnek tipte doğal genişlik, işaret tipten) | type-inference.md §3.10, ADR-0040, ADR-0141 |
| İlk N çevrim | `prev(x, N)` çevrim i < N'de tanımsızdır: karşılaştırılmaz | ADR-0040 §5, ADR-0064 "Ölçüm" (`--emit=sva`'nın `$past`'i reset içindeki örneği okur, araç tanımlı) |

Model derleyiciden bağımsızdır (ADR-0108 §1): `state.rs` yalnız
`model.rs`'in ifade anlamını çağırır.

### 3. Üreteç

- **Register.** Geçerli olması amaçlanan bir ifadenin tam sayı ya da
  `bits<N>` yaprağı %7 olasılıkla o ifadenin bir register'ıdır (en çok 4;
  `gen::Pool::owner`). Register havuzda bir yuvadır (`p<yuva>`): ifade onu
  bir port gibi okur, değeri durumdan gelir. Reset değeri sabittir, yarısı
  0, yarısı 0 olmayan (tam sayıda literal, `bits<N>`'de `K as bits<N>`,
  A14). Ataması `r <= e`, `if c { r <= e }` ya da `if c { r <= e } else {
  r <= f }`; değer çoğu zaman bir ifade, bazen register'ın kendisinden
  (`r + K`, `r ^ x`, `~r`, `r << 1`). Atama sahibinin öteki register'larını
  okuyabilir.
- **Sahiplik.** Register'lar ifadeler arasında paylaşılmaz: bildirimi ve
  `on` bloğu sahibinin satırlarıdır (S biçimi); derleyici bir register
  satırını reddederse yalnız o ifade düşer. İfade modelde geçersiz çıkarsa
  yuvaları giriş portu kalır.
- **`prev()`'li değişmez (P biçimi).** Geçerli ifadelerin yarısında:
  `invariant: prev(e, N) op sağ`, N 1–4 (`N = 1` çoğu zaman `prev(e)`
  yazılır). Sağ yan doğal tipe göre: tam sayıda literal (doğal genişliğe
  sığar), N halkalı gölge register zinciri (`t<id>p_1 <= e`, sonrakiler
  öncekini alır, reset 0; karşılaştırma `==`, `<=` ya da `>=`, hep doğru)
  ya da `e`'nin kendisi; Trit'te {-1, 0, +1}, gölge ya da kendisi;
  `bits<N>`'de gölge ya da kendisi; `bool`'da kendisi.

### 4. Değişmezin çevrim çevrim karşılaştırılması

Model her çevrimde değişmezin değerini verir (doğru, yanlış ya da
karşılaştırılmaz). Kontrat tam modelin yanlış dediği çevrimlerde düşmeli:

- modelin doğru dediği bir çevrimde düşerse `ContractFired`;
- modelin yanlış dediği bir çevrimde düşmezse `ContractMissed` (yeni sınıf).

Çevrimi bilinmeyen kontrat iletisi sınamanın kendisinin bozuk olduğunu
söyler (`Harness`). `ensures: o == e` (g) değişmeden kalır: her düşmesi
farktır.

### 5. Spesifikasyonun yazmadığı iki yer; üretecin kaçındığı biçimler

1. **Kontrat türünün okuyabildiği adlar.** Derleyici `requires`/`ensures`'te
   register'ı E1001 ile reddeder, `invariant`'ta kabul eder
   (`volt-hir/src/typeck/contract.rs`); kitap aynı tabloyu verir
   (`tutorial/contracts-formal.md`). `docs/spec` bunu yazmaz. Üreteç
   register okuyan ifadede `ensures` (g) üretmez, `invariant` (P) üretir;
   kural ret tablosuna girmez. Spec yaması önerisi bakımcıdadır.
2. **`$past` ve değişken indeks.** `--emit=sva` `prev()`'i `$past` yazar.
   Verilator 5.054 `$past`'in içindeki her değişken indeksli seçimi
   (`$past(a[i])`, `$past(a[i -: 4])`) "Selection index is constantly
   unknown or tristated" ile reddeder; SV geçerlidir ve ADR-0040
   "Sınırlar" `$past`'i Verilator'ın hedefi saymaz. Üreteç değişken
   indeksli seçim içeren ifadede P üretmez.

### 6. Beklenen ret: durum tablosu

`reject::STATE_UNDEFINED`, ifade tablosunun (ADR-0144 §4) yanında:

| Biçim | Kod | Kaynak |
|---|---|---|
| `reg r : T = e`, e bir portu okur (uN, iN, `bits<N>`) — #209'un biçimi | E2021 | sv-mapping.md §3, ADR-0151 |
| `let s = e; reg r : T = s` | E2021 | aynı |
| `reg q : T = 0; reg r : T = q` | E2021 | aynı |
| `invariant: prev(x, n) == x`, n bir port | E5017 | ADR-0040 §2 |
| `invariant: prev(x, 0) == x` | E5017 | ADR-0040 §2 |
| `let r = prev(x)` (kontrat dışında) | E5017 | ADR-0040 §2 |

E5017 ad çözümlemededir ve tip denetiminin tanılarını gizler: durum
tablosu iki `volt check` koşusundadır (`rs.volt`: reset satırları,
`rp.volt`: `prev()` satırları). Her örneğin kodu modelden de alınır
(`state::reset_code`, `state::prev_depth_code`) ve tablonunkiyle aynı
olmalıdır.

### 7. Eski bir ikiliyle

`cargo run --release -p volt-difftest --example volt-difftest-run --
--volt <yol> [--skip t]` fark testini verilen ikiliyle koşar
(`volt-difftest-reject`'in karşılığı). `--skip` (ya da
`VOLT_DIFFTEST_SKIP`) biçimden eski bir sürüm için o biçimi üretmez:
v0.1.3 generic Trit sabitini (t, #468) ayrıştıramaz.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; dilin yazımı değişmez.
2. **Çıkarım (İ2):** uygulanmaz; derleyici değişmez. Model durumun anlamını
   spesifikasyonun kurallarından tek cevaplı çıkarır; spesifikasyonun
   yazmadığı iki yer (§5) üretilmez, tahmin edilmez.
3. **Anlam değişikliği (İ3):** dilin anlamı, üretilen SV ve tanılar aynı.
   Değişen fark testidir: aynı tohum başka ifadeler verir, rapora durum
   satırları ve bir bulgu sınıfı (`ContractMissed`) girer.
4. **Niyet tahmini (İ4):** uygulanmaz.
5. **Metamorfik yeniden yazım:** yeni eşdeğerlik ilişkisi yoktur.
   Register'ı okuyan ifade ADR-0108'in bütün biçimlerinden geçer (g
   dışında, §5).

## Doğrulama

- Yerelde, Docker'da sabitlenmiş Verilator 5.054 ile, CI tohumu 20261104,
  2000 ifade: `diffs=0`; 356 register (286 ifade), 876 değişmez;
  değişmezler 3806 çevrimde tam modelin yanlış dediği yerde düştü, 7404
  doğru çevrimde düşmedi, 2806 çevrim karşılaştırılmadı (ilk N çevrim, x).
  Tohum 2026120100, 12 500 ifade: `diffs=0`; 4881 değişmez, 23 736 yanlış
  ve 39 722 doğru çevrim.
- #413 v0.1.3'te (yayımlanmış Linux ikilisi, SHA256SUMS doğrulandı), tohum
  20261104, 2000 ifade, `--skip t`: P biçiminin 16 "contract fired" ve 9
  "contract did not fire" grubu. En küçük biçim `invariant: prev(p142 +
  p4, 2) > 1` (`u3`): v0.1.3 `$past(p142 + p4, 2) > 3'd1` yazar (toplam
  3 bitte), main `$past(4'(p142) + 4'(p4), 2) > 4'd1`.
- Ret ölçütü (tohum 458, satır başına 8): main `diffs=0` (41 satır, 328
  örnek); v0.1.7 `diffs=40`, kırkı da durum tablosunun beş E2021 satırı
  (#209).
- Gece süresi: aynı tohum ve sayıyla (2026120100, 12 500) bir parçanın
  testi main'de 318 sn, bu değişiklikle 414 sn (+%30). Zaman aşımı 300 dk;
  bütçe (4 × 12 500, ADR-0123) değişmez.

## Sınırlar

- Tek saat alanı ve senkron, aktif-yüksek reset (sv-mapping.md §7'nin
  varsayılanı). Birden çok saat alanı ve `sync()` aşama 4'ün, `match`,
  `for` ve `fn` aşama 3'ün işidir; struct ve dizi register'ı aşama 1b'ye
  bağlıdır (#458).
- `bool` ve `Trit` register'ı üretilmez (üretecin `bool` literali yok).
- `prev()` yalnız `invariant`'ta; öteki kontrat türleri (`ensures`,
  `assert`, `cover`) `prev()`'le üretilmez.
- Model `prev()`'i yalnız `--emit=sva`'nın anlamıyla sınar (ilk N çevrim
  karşılaştırılmaz). `volt test` ve `volt verify`'ın yardımcı register'ı
  (reset 0, ADR-0040 §5) bu harness'ta derlenmez.

## Reddedilenler

- **Register'ları bütün ifadelerin paylaşması.** Bir register satırının
  reddi ya da Verilator hatası bütün toplu koşuyu düşürürdü; sahiplik
  ifade başına olunca yalnız sahibi düşer.
- **Değişmezi yalnız hep doğru ilişkilerle sınamak** (`prev(e, N) ==
  gölge`). #413'ün işaret ve genişlik hatası literal karşılaştırmasında
  (`prev(a + b) != 300`) görünür; model yanlış dediği çevrimi de bildiği
  için kontratın tam o çevrimlerde düşmesi beklenir.
- **İlk N çevrimi modelde 0 saymak.** `--emit=sva`'nın `$past`'i reset
  içindeki örneği okur (ADR-0064 ölçümü); spesifikasyon bunu araç tanımlı
  sayar. Karşılaştırmamak tahmini önler.
- **Değişken indeksli `$past`'i bulgu saymak.** SV geçerli, sınır
  Verilator'ındır ve ADR-0040 onu hedef saymaz; her gece kırmızı olurdu.
