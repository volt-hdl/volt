# ADR-0194: Kalite Hattının Planı — Bütün Boru Hattını Koşan Fuzz, Dilbilgisinden Türetim, Fark Testine Bağlanan Üreteç

> Statü: Önerildi
> İlgili: ADR-0080 (§6: PR'daki fuzz işi), ADR-0093 (`dist` profili), ADR-0108 (fark testi: üretecin baytla sürülmesi), ADR-0117 (metamorfik test: üretilen tasarımların gece katmanı), ADR-0123 (gecelik saatler ve havuz), ADR-0143 (başarısızlıkta kapalı kuralları yeni hedeflere de uygulanır), ADR-0171 (sabit gölgesi fuzz'da kâhin olur), ADR-0186 (IR doğrulayıcısı ve IR gölgesi fuzz'da kâhin olur), ADR-0195 (LibAFL gece işi)
> Issue: #459 (ana iş), #387, #458, #255, #187, #694; #759 ve #220 (yöntem boşluğunu gösteren hatalar)
> Tarih: 2026-12-22
> Etkilenen: bu PR'da yalnız `docs/adr/`. Uygulama, "Uygulama sırası" bölümündeki PR'larda

## Özet

Bugün fuzz yalnız ayrıştırıcıyı çağırır; fark testi yalnız kendi
üretecinin yazdıklarını görür. Bu ADR iki prototip ailesini aynı sürede
ölçer ve bir sıra önerir. Sonuç: **dilbilgisinden türetim çökme bulur,
geçerli tasarım üreteci değer hatası arayan yavaş kâhinleri besler.** İkisi
aynı işi yapmaz; ikisi de önerilir, ilki önce.

## Sorun

- Fuzz hedefi tektir (`fuzz/fuzz_targets/parse_never_panics.rs`). Ad
  çözümleme, tip denetimi ve SV üretimi hiç fuzz edilmez (#387, #459).
- #759 ayrıştırıcıdaki bir taşmaydı; libFuzzer'ın geceleri ona ulaşamadı,
  yayımlanan ikili ise taşmayı sessizce sarıyordu.
- #311 ve #738 tek hakemin (Verilator) kendi hatalarına dayanır; #567'de
  `volt test` ile `volt verify` aynı SV'yi farklı okur; #220'de SV ile
  sürücü haritası yanlış girdide sınanmamıştı.

## Envanter

Hangi katman hangi aşamaya ulaşıyor (● girer ve sonucunu denetler, ○ geçer
ama sonucuna bakmaz, – ulaşmaz):

| Katman | Ayrıştırma | Ad çöz. | Tip | Alan, güven, zaman | SV üretimi | SV'nin değeri | Girdi |
|---|---|---|---|---|---|---|---|
| Fuzz (PR 120 s, gece 30 dk, LibAFL) | ● panik | – | – | – | – | – | bayt mutasyonu |
| Fark testi | ○ | ○ | ● | ○ | ● | ● model | üreteç; gecede 13 250 ifade |
| Metamorfik test | ● | ● | ● | ● | ● | ● iki yazım | derlem; 838 tasarım, 12 yeniden yazım |
| `tests/ui`, `tests/real_bugs` | ● | ● | ● | ● | ● | kısmen | 674 ve 105 dosya, elle |
| Mutasyon kapısı | ● | ● | ● | ● | ● | testler kadar | PR'ın değiştirdiği satırlar |
| Gölgeler (genişlik, sabit, IR) | – | – | ● | – | ● | – | derlem, `cargo test` içinde |
| LSP testleri | ○ | ○ | ○ | ○ | – | – | elle; düzenleme dizisi fuzz'ı yok |

Satır kapsamı (CI koşusu 51097475106, dd1a1d84, araçsız iş): toplam %93,11.

| Crate | % | Crate | % |
|---|---|---|---|
| volt-syntax | 92,75 | volt-sw-emit | 94,90 |
| volt-hir | 94,64 | volt-sdc-emit | 98,76 |
| volt-sv-emit | 95,37 | volt-ir | 98,17 |
| volt-driver | 91,94 | volt-lsp | 91,69 |

En çok kapsanmayan satır: `parser/item.rs` 219, `consteval.rs` 139,
`parser/mmio.rs` 125, `sim_struct.rs` 119. Araçlı işin kapsamı
**ölçülemedi** (#380): kapsam işi Verilator kurmaz. Katman başına kapsam da
**ölçülemedi**: CI tek birleşik sayı verir.

Dilin yapıları: fark testi ifade düzeyindeki 72 öğeden 47'sini üretir (koşu
50925107160). Hiç üretmedikleri: 64 bitten geniş tam sayı, `clock`,
`reset`, dizi, tuple, struct, enum; `&&`, `||`, `->`, `if` ifadesi, `match`,
alan erişimi, struct/dizi/tuple literali, `todo!`, `declassify`; üç literal
yazımı; dört durum satırı (bool ve Trit register, struct ve dizi register,
`on` içinde `match` ve `for`, `sync()`'li çok alan). Bildirim düzeyi
(modül örneği, generic, `pipeline`, `@mmio`, `struct port`, `extern`, CDC)
bu listede yer almaz ve üretilmez. Bu yapıları bugün yalnız elle yazılmış
derlem gezer; en seyrekleri `tests/ui/pass`'te tuple (4 dosya), `inout`
(4), zamanlama kısıtı (4), `Delayed` (5), `declassify` (6), `@mmio` (7),
`pipeline` (7).

## Ölçüm: tasarım üretmenin yolları (#459)

Yerel prototip, depoda yok. Boru hattı bellekte koşar: ayrıştırma → ad
çözümleme → tip denetimi → alan/güven/zaman → SV. Beş yol:

- **T, metin:** bayt mutasyonu, tohumlar `tests/ui/pass` ve `examples/`
  (248 dosya).
- **A:** fark testinin üreteci olduğu gibi; rastgele sayılar fuzzer'ın
  baytlarından okunur.
- **A2:** A'nın ifadeleri, 16 yapı şablonunun içinde (enum durum makinesi,
  struct ve dizi register, CDC, FIFO/RAM, fn, generic, pipeline, `@mmio`,
  `Delayed`, `struct port`, kontrat, güven, `match`, Handshake).
- **B′:** `grammar-full.ebnf`'ten otomatik çevrilen 630 kuraldan bayt
  güdümlü türetim, libFuzzer ile.
- **B:** aynı kurallarla LibAFL'ın Nautilus mutatörü.

Docker (4 işlemci), dört hedef aynı anda, 12 dakika, ASAN'sız, taşma
denetimi ve `debug_assertions` açık, bütün kâhinler açık:

| | exec/s | Ayrıştırma | Ad çöz. | Tip | SV'ye ulaşan | SV'ye ulaşan/s |
|---|---|---|---|---|---|---|
| T | 1 241 | %3,3 | %2,1 | %1,7 | %1,4 | 18 |
| A | 148 | %100 | %100 | %83,8 | %81,8 | 121 |
| A2 | 261 | %100 | %100 | %99,7 | **%99,7** | 261 |
| B′ | **3 476** | %49,0 | %36,1 | %23,6 | %14,8 | **515** |
| B (Nautilus) | 354 | %52,9 | %28,5 | %17,0 | %8,9 | 31 |
| T + A2 tek ikili | 460 | %41,4 | %40,7 | %40,5 | %40,3 | 185 |

B′'nin SV'ye ulaşan tasarımları kısadır (rastgele baytta ortalama 128
bayt; A2'de 992); oran tek başına iyi bir ölçü değildir. Bu yüzden her
derlem tasarım metnine çevrildi ve **aynı** ikiliyle, kâhinsiz yeniden
oynatıldı. Tohumların kapsamı 29 915 kenardır:

| Tohumlarla birlikte | 3 dk | 6 dk | 12 dk | Tohumların üstüne |
|---|---|---|---|---|
| T | 37 021 | 38 118 | 39 382 | **+9 467** |
| A | 31 220 | 31 308 | 31 346 | +1 431 |
| A2 | 31 162 | 31 193 | 31 243 | +1 328 |
| B′ | 35 706 | 36 460 | 37 260 | **+7 345** |
| B (Nautilus) | – | – | 36 114 | +6 199 |
| T + A2 tek ikili | 35 542 | 36 771 | 38 129 | +8 214 |

| T'nin derlemine eklenince (T: 39 061) | Kenar | Eklediği |
|---|---|---|
| A | 39 697 | +636 |
| A2 | 39 692 | +631 |
| B (Nautilus) | 41 844 | +2 783 |
| B′ | 42 403 | **+3 342** |
| A2 ve B′ | 42 912 | +3 851 |

Nautilus'un ara kesitleri ölçülemedi: derlem dosyalarının zamanı kesitlere
ayrılmaya uygun değildi.

**Bulunanlar.**

| Bulgu | Bulan | Sınıf |
|---|---|---|
| `enum E { A = E::A }` derleyicinin yığınını taşırır (`consteval.rs`, `variant_value`) | B′, 30 s içinde | Çökme |
| Boş dizi literali `[]` her tipte tanısız geçer; SV'ye `'{}` yazılır, Verilator reddeder | B′, genişlik gölgesiyle | Açık hata (sessiz yanlış değil) |
| Genişlik gölgesi tekli işlemin genişletilmiş biçimini (`-p0`, i7 → i9) tanımaz | A, A2 | Kâhinin boşluğu; SV'nin değeri doğru |

T, A, A2, B ve T + A2 12 dakikada panik ya da çökme bulmadı. B′ aynı sürede
32 kez yığın taşmasıyla düştü ve sürenin 520 saniyesinde koştu; sonradan
saklanan çökme girdilerinin hepsi yukarıdaki enum döngüsünü taşır, 32'sinin
de aynı kök olduğu denetlenmedi.

**Kâhinlerin maliyeti** (248 dosya, tek iş parçacığı, üç koşunun en iyisi;
tabanın kendisi 0,38-0,40 s):

| Kâhin | s | Bulgu |
|---|---|---|
| Panik yok, taşma denetimi | taban | derlemeyle gelir |
| Her tanı `Diagnostic::validate`'ten geçer | 0,39 | ölçülemeyecek kadar ucuz |
| IR kurucusu, doğrulayıcısı, gölgesi | 0,42 | açılabilir; ayrışma yok |
| Genişlik gölgesi | 0,43 | açılabilir; önce tekli işlem kuralı gerekir |
| Sabit gölgesi | 0,49 | açılabilir; ayrışma yok |
| İki üretim bayt bayt aynı | 0,64 | açılabilir; fark yok |
| Hepsi | 0,74 | taban + %84 |

Fuzz içinde A2 kâhinsiz 371, hepsiyle 261 exec/s koştu (iki ayrı koşu).

## Ölçüm: `overflow-checks`

Bugün `[profile.release]` ve `[profile.dist]` ikisi de Rust'ın varsayılanını
kullanır: taşma denetimi kapalı. İki `dist` ikilisi aynı makinede (Windows,
`CARGO_BUILD_JOBS=2`) sırayla üçer kez baştan derlendi; ortancalar:

| | Kapalı | Açık | Fark |
|---|---|---|---|
| `dist` derlemesi | 206,3 s (205,7-210,4) | 216,0 s (215,0-222,3) | +%4,7 |
| İkilinin boyutu | 11 885 568 bayt | 11 874 304 bayt | -%0,1 |
| `volt build`, `examples/` ve `tests/ui/pass` (248 dosya, üç koşu) | 3,60 s (3,42-4,25) | 3,58 s (3,45-4,05) | ölçüm gürültüsü içinde |
| `volt build`, tek dosyada 20 579 satır (15 koşu) | 0,389 s | 0,389 s | yok |

248 dosyanın hepsi iki ikiliyle de derlendi; 402 çıktı dosyası bayt bayt
aynı, iletiler (süre satırı dışında) aynı. #759'un fuzz girdisinde kapalı
ikili taşmayı geçip öteki hataları yazar (çıkış 1); açık ikili
`attempt to add with overflow` ile durur (çıkış 101).

## Karar

**Bu bölüm öneridir; bakımcının onayını bekler. Her madde ayrı
onaylanabilir.**

### K1. İki yol da, iki ayrı iş için; B′ önce

1. **B′, dilbilgisinden türetim** çökme ve iç tutarsızlık arar. Kurallar
   `grammar-full.ebnf`'ten bir betikle üretilir; dilbilgisi değişince
   yeniden üretilmeyen dosya testi düşürür.
2. **A, geçerli tasarım üreteci** kapsam için değil, değer karşılaştıran
   yavaş kâhinler için baytla sürülür (K4). A2'nin şablonları ayrı bir
   üreteç olarak yaşamaz: fark testinin üretecine #458'in sırasıyla girer,
   çünkü değerin doğruluğunu yalnız modeli olan yapı söyler.
3. **Nautilus alınmaz.** B′ aynı kurallarla on kat hızlıdır, daha çok kapsar
   ve LibAFL'a bağımlılık getirmez.

### K2. Bütün boru hattı için ayrı bir hedef

`compile_never_panics` metinden SV'ye kadar koşar; B′ üçüncü bir ikilidir.
Tek ikili önerilmez: aynı sürede T + A2 tek ikilisi 38 129, T tek başına
39 382 kenara ulaştı; ayrıca bir hedefin bilinen çökmesi ötekini
durdurmaz.

- Kâhinler: panik, `Diagnostic::validate`, IR doğrulayıcısı ve gölgesi,
  sabit gölgesi, iki üretimin eşitliği. Yeni kâhin: hata tanısı olmayan bir
  tasarımda tipi `<hata>` olan ifade (boş dizi bulgusunun sınıfı).
  Genişlik gölgesi sınıflaması genişleyince eklenir.
- **PR işi:** 120 s bugünkü hedefte kalır (ADR-0080 §6). Yeni hedef PR'da
  yalnız tohumları yeniden oynatır ve 60 s fuzz eder, zorunlu olmadan. İki
  hafta yanlış alarmsız geçerse 120 s, 60 + 60 olarak bölünür ve ikisi de
  zorunlu olur; bu ikinci adım bakımcının ayrı onayını ister.

### K3. `overflow-checks` `dist`'te açılır

Sessizce yanlış bir adres yerine derleyici durur; ölçülen bedeli derlemede
%4,7, çalışmada sıfıra yakındır. Doğru tasarımın çıktısı değişmez. #694 kapanana kadar
kullanıcı ham bir Rust paniği ve 101 kodunu görür; bu kabul edilir, çünkü
öteki yol yanlış donanımdır. Yalnız `dist` değişir: `cargo build --release`
geliştirme içindir ve bu ölçümün dışındadır. #759'un kendisi düzeldi (#760);
denetim aynı sınıftan bilinmeyen taşmalar içindir.

| Seçenek | Neden (değil) |
|---|---|
| Kapalı kalır | #759 sınıfı kullanıcıya sessiz yanlış olarak gider |
| #694'ü bekler | İleti düzgün olur; o güne kadar sessiz yanlış sürer |
| **Şimdi açılır (öneri)** | Bedeli ölçüldü; iletiyi #694 sonra düzeltir |

### K4. Yavaş kâhinler: gecenin derlemi fark testine ve metamorfik teste

1. Fuzz'ın gecesi A hedefini kâhinleriyle koşar ve derlemini küçültür
   (`-merge=1`). Derlem bayt dizisidir; tasarım onlardan yeniden kurulur.
2. **Fark testi:** gecenin derleminden o gece eklenen girdiler, en çok
   2 000'i, beşinci parça olarak koşar. Bugünkü dört parça rastgele tohumla
   aynen kalır. 13 250 ifade 30-35 iş dakikasıdır; 2 000 girdi (girdi
   başına ortalama iki ifade) ~10 dakika eder (tahmin).
3. **Metamorfik test:** aynı kümeden 300 tasarım gece derlemine eklenir.
   838 tasarım bugün 2-3 dakikada koşar; eklenen ~1 dakikadır (tahmin).
4. Haftada bir, derlemin tamamı iki teste birden gider.
5. Kırmızı gece girdiyi artifact olarak bırakır; bulunan kök neden küçültülüp
   `regress.rs` ya da `tests/real_bugs/`'a girer (var olan kural).

## Uygulama sırası

Satır sayıları tahmindir.

| # | PR | Kapsam | Büyüklük | Bağımlılık |
|---|---|---|---|---|
| 1 | İki bulgunun düzeltmesi | enum değer döngüsü E2020; boş dizi literaline tanı | ~100 satır, testlerle | yok; 4'ü engeller |
| 2 | LibAFL kalıcı | ADR-0195 | ~150 satır, iş akışı ve betik | 2026-12-31'den önce |
| 3 | `compile_never_panics` | hedef, kâhinler, gece ve PR işi; gölge karşılaştırıcıları testlerden ortak modüle | ~500 satır | yok |
| 4 | B′ hedefi | EBNF çevirici, türetim, güncellik testi, gece işi | ~400 satır | 1, 3 |
| 5 | `overflow-checks` | K3: bir satır ve bir test | ~20 satır | yok (#759 düzeldi, #760) |
| 6 | @mmio çapraz denetimi | üreteç; kaynaktan 128 bitle hesaplanan harita ile SV, C, Rust, regmap | ~400 satır, test | yok |
| 7 | Genişlik gölgesinin tekli işlem kuralı | sınıflama ve testi | ~80 satır | 3 |
| 8 | Baytla sürülen A ve köprü | K4 | ~400 satır | 3 |
| 9 | Fark testinin yapıları | #458, aşağıdaki sırayla, her biri ayrı PR | her biri ~300-600 satır | 8'den bağımsız |

## Öteki boşluklar, yarar/maliyet sırasıyla

| Sıra | Boşluk | Neyi yakalar | Maliyet | Issue |
|---|---|---|---|---|
| 1 | @mmio: SV haritası ile C, Rust, regmap | #220, #759 | Araçsız, `cargo test` içinde | yeni |
| 2 | Fark testinin yapı kapsamı. Sıra: yazma konumu (#686, #687); `if`, `match`, enum (#215, #216, #662); struct ve dizi (#443); bool ve Trit register, `sync()`; kalan işleçler | Değer hataları | Model de büyür | #458, #255 |
| 3 | `volt test` ile `volt verify` aynı kontratta | #567 | Gecede formal koşu; süresi ölçülmedi | yeni |
| 4 | İkinci hakem, haftada bir parça | #311, #738 | Başka bir Verilator sürümü ucuz ama akraba; Icarus bağımsız, SV'nin ne kadarını okuduğu ölçülmedi | #255 |
| 5 | Sıralı tasarımlar: koşu ortasında reset, durum makinesi, iki saat | Reset ve sıra hataları | 2'nin üstüne | #187 |
| 6 | LSP için düzenleme dizisi fuzz'ı | Sunucuyu düşüren düzenlemeler | Yeni hedef | yeni |

## Actions bütçesi

Son dört gecenin iş dakikası (toplam, işlerin toplamı):

| İş | Bugün | Öneriyle |
|---|---|---|
| Fark testi (5 iş) | 30-35 | ~45 (tahmin) |
| Metamorfik | 2-3 | ~4 (tahmin) |
| libFuzzer, ayrıştırıcı | 36 | 36 |
| LibAFL | 64-95 | ~48, haftada bir ~80 (tahmin; ADR-0195) |
| `compile_never_panics`, B′, A (üç iş, 30'ar dk fuzz) | – | ~110 (tahmin) |
| **Gece toplamı** | **~130-170** | **~245** (tahmin) |

Depo herkese açıktır, dakika ücretsizdir; kısıt eşzamanlı 20 işlik
havuzdur (ADR-0168 karar 10). Fark testinin beş işi kısa süre aynı anda
koşar; yeni üç iş gece saatlerinde ayrı dakikalara konursa havuzda aynı anda
en çok sekiz gece işi olur (tahmin). PR başına ek ~3 dakika (tahmin): bugünkü fuzz
işi 2,9-3,5 dakikadır.

## Seçenekler

| Konu | Seçenek | Neden (değil) |
|---|---|---|
| #459 | Yalnız A | Kapsama +636 kenar ekler; çökme bulmadı |
| | Yalnız B′ | Değer hatasını göremez: hangi sonucun doğru olduğunu bilmez |
| | **İkisi, B′ önce (öneri)** | İki ayrı iş; B′ iki gerçek hata buldu |
| | B (Nautilus) | B′'den yavaş, kapsamı az, yeni bağımlılık |
| Hedef | Tek ikili | Aynı sürede az kapsam; tohum ve çökme yönetimi karışır |
| | **Ayrı ikililer (öneri)** | Ortak kod tek kütüphanede |
| PR'daki 120 s | Hemen yeni hedefe geçmek | Ölçülmemiş bir hedef zorunlu denetim olurdu |
| | **Bugünkünde kalır, yenisi bilgi olarak (öneri)** | İki haftalık kanıttan sonra bölünür |

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; dilin yazımı değişmez.
2. **Çıkarım (İ2):** uygulanmaz.
3. **Anlam değişikliği (İ3):** geçerli tasarımın çıktısı değişmez. K3'te
   bugün sessizce saran bir iç hesap iç hata olur.
4. **Niyet tahmini (İ4):** uygulanmaz.
5. **Metamorfik yeniden yazım:** yeni yeniden yazım yok; K4 var olanlara
   girdi ekler.

## Sınırlar

- Her yol bir kez 12 dakika koştu; tekrar yok. Kenar sayılarının geceler
  arası oynaması ölçülmedi.
- İki tur ayrı kaplardı. İkinci turda (B, T + A2, kâhinsizler) ~100 saniye
  başka bir derleme aynı makineyi paylaştı: exec/s değerleri biraz düşük
  okunabilir.
- Prototip ASAN'sız koştu; gece işleri ASAN'la koşar ve yavaş olur. Farkı
  ölçülmedi.
- A2'nin 16 şablonunun oranı şablonların elle geçerli yazılmasındandır; yeni
  yapı eklemek elle iş ister.
- `grammar-full.ebnf` iki adı kullanır ve tanımlamaz (`SeqBlockStmt`,
  `IntLit`). Prototip ikisini kendi eşledi; şartnamenin düzeltilmesi ayrı bir iştir.
