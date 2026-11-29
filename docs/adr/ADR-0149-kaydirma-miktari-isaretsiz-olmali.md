# ADR-0149: Kaydırma Miktarı İşaretsiz Olmalı — İşaretli Tamsayı Tipli Miktar E2003, Yardım Aynı Genişlikte

> Statü: Önerildi
> İlgili: ADR-0147 (aynı kural indekste; Sınırlar'ın "Kaydırma miktarı" maddesini bu ADR kapatır), ADR-0120 (genişlik kadar ya da daha fazla kaydırmanın değeri; değişmez, yardım onu söyler), ADR-0148 (Karar 3: Trit dışındaki generic const literal kalır; generic Trit sabiti miktar olarak E2003 kalır), ADR-0100 (sessiz yanlış düzeltmesi önce kabul edileni reddedebilir; yamada yeni kod yok), ADR-0125 (tanının üç parçası, help'teki kod sınanır), ADR-0137 (kural tek yerde), ADR-0144 (ret tablosuna iki satır), ADR-0108 (modelin "signed shift amount" okuması), ADR-0117 (gerçek hata derlemi), ADR-0099 (kullanıcı metninde ADR ve spec yolu yok)
> Issue: #480
> Tarih: 2026-11-29
> Etkilenen: `crates/volt-hir/src/typeck/binop.rs` (`synth_shift`; YENİ: `reject_shift_amount`, `signed_shift_amount_error`), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E2003 notu), `crates/volt-difftest/src/{reject,model}.rs` (`Op::ShiftBy`, iki satır), `crates/volt-difftest/tests/reject_tests.rs`, `crates/volt-hir/tests/{signed_shift_amount_tests,ui_semantic_tests}.rs`, `crates/volt-driver/tests/signed_shift_amount_sim_tests.rs` (YENİ), `tests/ui/fail/345`–`360` (YENİ), `tests/real_bugs/480_signed_shift_amount.volt` (YENİ), `CHANGELOG.md`; spec type-inference.md §3.3 için yama bakımcıda

## Sorun

Spec type-inference.md §3.3 ("Kaydırma: Sol Operandın Tipi") kaydırma
miktarının yalnız sayısal olmasını ister; ADR-0120 miktarın sol işlenenin
genişliğine (N) eşit ya da büyük olduğu durumu tanımlar, negatif miktarı
söylemez. SystemVerilog kaydırma miktarını işaretsiz bir sayı olarak okur
(IEEE 1800 §11.4.10). Tipi işaretli tamsayı olan bir miktar tanısız
derleniyordu ve negatif değeri, miktarın genişliğine bağlı büyük bir
miktar kadar kaydırıyordu. #475'in düzeltmesi sırasında ölçüldü (ADR-0147
Sınırlar; main b237311a, `volt test`, Verilator 5.054), `x : u8`, `s : i8`:

| Biçim | Üretilen SV | i = -1 için |
|---|---|---|
| `x >> i` (i : i3) | `x >> i` | `x >> 7` |
| `x << i` (i : i3) | `x << i` | `x << 7` |
| `s >> i` (i : i3) | `s >>> i` | `s >>> 7` |
| `x >> j` (j : i4) | `x >> j` | miktar 15, sonuç 0 |
| `s >> j` (j : i4) | `s >>> j` | miktar 15, sonuç işaret bitleri |

Aynı -1 değeri miktarın genişliğine göre farklı sonuç verir ve tanı
çıkmaz: sessiz yanlış (#480). Fark testinin modeli bu birleşimi
`Unspecified("signed shift amount")` sayıyordu.

**Kaydırma biçimleri.** Dilde iki kaydırma işleci vardır: `<<` ve `>>`
(grammar-full.ebnf `ShiftExpr`; işaretli `>>` SV'de `>>>` yazılır,
ADR-0036). `>>>`, `<<<`, döndürme, bileşik atama (`<<=`) ya da bir
kaydırma fonksiyonu yoktur; `ShiftRegister` primitifi miktar almaz. Her
kaydırma tip denetiminde tek yoldan geçer: `synth.rs` `ExprKind::Binary`
→ `binop.rs` `synth_binary` → `synth_shift`; ifade, `let`, atamanın sağ
tarafı, sol tarafın indeksi, `const` bildirimi, fn gövdesi ve kontrat
aynı yoldadır. Test dilinin `<<` ve `>>`'i (`TestBinOp`) tipsiz 64 bitlik
bit desenleri üzerinde çalışır; tasarımın tip denetimi ona uygulanmaz.

**Bugünkü kabul kümesi** main'de (8996ba9d) ölçüldü: tip denetiminin
miktara verdiği tipi yazan bir probla (geçici worktree'de, kendi
target'ında) `volt check`, sol işlenen `x : u8`. Hepsi tanısız kabul
ediliyor:

| Miktar | Tip | Üretilen SV |
|---|---|---|
| `i` (i : i3 portu) | `i3` | `x >> i` |
| `a + b`, `a - b` (a, b : i8) | esnek `i9` (`SIntFlex { lo: 8, hi: 9 }`) | `x >> ((9'(a) + 9'(b)))` |
| `-a` | `i9` | `x >> (-(9'(a)))` |
| `const K : i8 = 3` ile `x >> K` | `i8` | `x >> 8'sd3` |
| `const K : i8 = -1` ile `x >> K` | `i8` | `x >> (-8'sd1)` (miktar 255) |
| `3i8` (sonekli literal) | `i8` | `x >> 3` |
| `const C : u8 = 1 << K` (K : i8) | `i8` | — |
| `c + d` (c, d : i64) | esnek `i65` | `x >> ((65'(c) + 65'(d)))` |

Bugün reddedilen ve değişmeyen: Trit, `bits<N>` ve `bool` miktar E2003
(`shift amount must be numeric, found 'Trit'`); generic `const S : Trit`
miktar da (ADR-0148: S Trit kalır). Kabul edilen ve değişmeyen: `uN`,
esnek `uN`, soneksiz literal (negatif `x >> -1` dahil, Sınırlar) ve
generic `const K : i8` (ADR-0148 Karar 3: literal kalır).

**Depoda kullanım:** aynı prob depodaki bütün `volt` dosyalarında
(`tests/` altındaki her şey, `examples`, `templates`, `demo`; 944 dosya)
ve kitabın 31 `volt` bloğunda çalıştı: 183 kaydırma, miktar tipleri
soneksiz literal, `u6`, `u7`, `u8` ve `u32`. İşaretli miktar yok;
`examples/`, kitap ve `tests/ui/pass` işaretli miktar kullanmıyor (kitapta
kaydırma yok). Crate testlerinin kabul edilen girdileri dalın tam test
koşusuyla denetlendi (Doğrulama).

## Karar

Bakımcının kararı (#480, 2026-11-28): reddet, ADR-0147 gibi.

### 1. İşaretli tamsayı tipli kaydırma miktarı E2003'tür

`x << a` ve `x >> a`'nın miktarı `a`, kaydırma nerede yazılırsa yazılsın
(yukarıdaki yolların hepsi), işaretli tamsayı tipinde olamaz: tipi `iN`
ya da esnek `iN` olan miktar E2003'tür. Küme tip arenasının `is_signed`'ıdır
(ADR-0147'nin kullandığı yüklem); miktarın sayısal olma kuralı (§3.3) önce
bakar, bu yüzden işaretli ama sayısal olmayan Trit bugünkü tanısını alır.
Kural değere değil tipe bakar (ADR-0147 gibi): işaretli ifadeler
(yukarıdaki tablo; `t as i3`, `u as i4`, `a >> 1`, `a & b`, dalları `iN`
olan `if` de), işaretli bir `const` (`const K : i8 = 3`, değeri doğru
okunurdu), sonekli literal `3i8` ve değeri hiç negatif olmayan bir `iN`
sinyal de reddedilir. Sol işlenenin tipi önemsiz (`uN`, `iN`, `bits<N>`).

Gerekçe: kaydırma miktarı bir uzaklıktır ve kümesi işaretsizdir; SV de onu
öyle okur. İşaretli bir miktar kaynakta işaretli bir değerdir, donanımda
işaretsiz; aradaki fark tanısız kalıyordu. Kuralın tipe bakması gerekir,
çünkü miktar bir sinyaldir ve değeri derleme zamanında bilinmez.

### 2. Öteki miktar tipleri ve kurallar değişmez

`uN`, esnek `uN` ve soneksiz literal miktar bugünkü gibi kabul edilir;
Trit, `bits<N>` ve `bool` miktar bugünkü tanısını alır. Sol işlenenin
işaretliliği bu kural değildir (işaretli `s >> 3` değişmez, ADR-0036).
Miktarın N ve üstü olduğu durum değişmez (ADR-0120): sabit miktarda W2013,
değeri işaretli `>>`'de işaret bitleri, gerisinde 0. Reddedilen bir
miktara W2013 ayrıca çıkmaz (`const K : i8 = 9` ile `x >> K` tek tanı).

### 3. Tanı: E2003, yeni kod yok

ADR-0100: yamada yeni kod yok. ADR-0125'e göre:

- ileti (ne oldu): `a shift amount must be unsigned, found 'i3'`; bugünkü
  `shift amount must be numeric, found 'Trit'` iletisiyle aynı biçim, o
  ileti değişmez;
- etiket, miktar ifadesinin üstünde: `a negative value of this amount
  would shift by a large amount`;
- `reason` (neden): `SystemVerilog reads a shift amount as an unsigned
  number, so a negative value shifts by a large amount without a
  diagnostic`;
- `help` (ne yapılabilir, ADR-0125 §2 (a), kodla): miktarı aynı
  genişlikte işaretsize açıkça çevirmek; negatif değerin ne olacağını ve
  ADR-0120'nin kuralını da söyler: `convert the amount explicitly to an
  unsigned number of the same width: x >> (i as u3) for i : i3; -1 as u3
  is 7, and a shift by the width of x or more gives 0`. İşaretli sol
  işlenenin `>>`'sinde son cümle `fills every bit with the sign bit` olur
  (ADR-0120); kodda işleç kaydırmanın kendi işlecidir (`x << (i as u3)`).

Dönüşümün genişliği miktarın genişliğidir (tip arenasının `bit_width`'i;
esnek `iN`'de doğal genişlik, `a + b` için 9). Yazılı bir tamsayı tipi en
çok 64 bittir (`as u65` E0003); 64 bitten geniş bir miktarda (`c + d`, c,
d : i64, `i65`) dönüşüm `u64`'tür ve uyarısızdır (main'de ölçüldü). İşaret
değişimi (`iN as uN`) uyarısızdır (§3.6) ve bitleri korur: dönüşüm bugünkü
SV okumasını korur, kaynakta yazılı olarak (i = -1 için `x >> (i as u3)`
yine `x >> 7`). `u64`'e daraltma bundan yalnız miktarın mutlak değeri
2^64 − N'den küçük olmadığında ayrılır (N sol işlenenin genişliği).

Yardım yer tutucu adlar kullanır (`x`, `i`; ADR-0147 gibi); miktar bir
ifadeyse kullanıcı onu parantezle yazar (`x << ((-a) as u9)`: `as`, `-`'den
sıkı bağlar, operator-precedence.md §2.6). Makine önerisi yoktur: negatif
değerin ne olacağı, yani büyük bir miktar mı, bir sınır denetimi mi,
baştan `uN` bir miktar mı, tasarımcının niyetidir (İ4). `volt explain
E2003`'ün notu iki dilde bir paragraf alır.

### 4. Kuralın tek yeri

Kaydırma miktarının kuralı tek fonksiyondadır (ADR-0137):
`binop.rs` `reject_shift_amount`. `synth_shift` onu çağırır; sayısal olma
kuralı (bugünkü tanı, iletisi değişmez) ve işaretli tip kuralı (bu ADR)
orada, bu sırayla. İşaretliliği tip arenasının `is_signed`'ından okur.
Miktar reddedilince kaydırmanın tipi yine sol işlenenin tipidir (§3.3);
zincirleme tanı çıkmaz. Sol işlenen kaydırılamıyorsa onun tanısı tek
tanıdır. Üretici işaretli miktarı ayrıca denetlemez: reddedilen tasarım
üreticiye ulaşmaz.

### 5. Fark testi

ADR-0144'ün ret tablosu (`reject::UNDEFINED`) iki satır alır: `iN: x << a`
ve `iN: x >> a`, beklenen E2003; işlenen üretecin `iN` ifadeleridir (port,
dönüşüm, aritmetik, iç içe), kaydırılan değer `uN`, `iN` ya da `bits<N>`
portu (yeni işlem `Op::ShiftBy`). Modelin `Unspecified("signed shift
amount")` okuması E2003 olur. Üreteç geçerli program olarak işaretli
miktar üretmez (`gen.rs` `shift_amount`: literal, `uN` port ya da işaretsiz
ifade); yeni satırlar beklenen rettir. ADR-0108'in varsayım tablosundaki
"Kaydırma miktarı herhangi bir sayısal tip: işaretli ... miktarın anlamı"
satırının işaretli yarısı böylece kural olur.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni yazım istenmez. `i as uN` zaten
   dildedir (§3.6).
2. **Çıkarım (İ2):** miktarın tipi tek cevaplıdır; kural tip denetiminin
   bir ifadeye verdiği tipi okur.
3. **Anlam değişikliği (İ3):** önce kabul edilen girdi reddedilir: tipi
   işaretli tamsayı olan her kaydırma miktarı, değeri hiç negatif olmayan
   doğru programlar dahil (işaretli bir `const` miktar, sonekli `3i8`, hep
   pozitif bir `iN` sinyal). Gerekçe ADR-0100'ün sessiz yanlış istisnası ve
   tipe bakan kuraldır: önceki çıktı negatif değerde tasarımın
   adlandırmadığı bir miktar kadar tanısız kaydırıyordu, ve bir sinyalin
   değeri derleme zamanında bilinmediğinden yanlış kaydıran programı doğru
   kaydırandan ayıracak bir kural yoktur. CHANGELOG'da "Davranış
   değişikliği" maddesi: kimi etkiler, ne yapmalı (yardımın yolu). Kabul
   edilen başka hiçbir girdinin çıktısı değişmez (Doğrulama).
4. **Niyet tahmini (İ4):** derleyici miktarı kendisi işaretsize çevirmez;
   negatif değerin ne olacağı tasarımcınındır, yardım bir yolu gösterir.
5. **Metamorfik yeniden yazım:** uygulanmaz; reddedilen girdinin eşdeğer
   bir biçimi yoktur.
6. **ADR-0139 denetimi:** uygulanmaz; kural değer kümesine (uzaklık
   işaretsizdir) bakar, Trit'in kodlamasına dokunmaz.

## Doğrulama

- Önce kırmızı (main = 8996ba9d, kaynak değişmeden, yeni testler
  eklendi): `signed_shift_amount_tests`'in 23 testinin 16'sı düşer,
  işaretli miktar tanısız kabul edildiği için; geçen 7'si bugünkü
  davranışı sabitler (öteki miktar tipleri; Trit, `bits<N>` ve `bool`'un
  "sayısal olmalı" tanısı; generic `const K : i8` ve generic `const S :
  Trit`; soneksiz negatif literal; kaydırılamayan sol işlenen; tipi hata
  olan miktar; yardımın kodu tanısız derlenir). `ui_fail_345_359_signed_shift_amount_e2003`,
  `real_bugs` (#480: beklenen E2003, `volt check` PASS),
  `signed_shift_amount_sim_tests` ve `difftest_reject_tests` düşer; on beş
  `tests/ui/fail` dosyası (345–359) ve `tests/real_bugs/480_signed_shift_amount.volt`
  main'in `volt check`'inde tek tek `0 error(s), 0 warning(s)` verir;
  `tests/ui/fail/360` (generic Trit) main'de de E2003'tür. Ret kipi
  (`volt-difftest-reject`, tohum 458, satır başına 8) main'in ikilisiyle 16
  işaretli miktar örneğini kabul eder (`diffs=16`). Sonra hepsi geçer, ret
  kipi `diffs=0`.
- Yardımın kodu (ADR-0125 §4): `signed_shift_amount_tests` onu port
  (`i3`, `i4`), register, esnek `i9` (`a + b`, `-a`), 64 bitten geniş
  miktar (`u64`), sonekli literal ve `const` için miktarın yerine koyar;
  tanı çıkmaz. `signed_shift_amount_sim_tests` yardımı `volt check`'in
  kendi çıktısından alır (i : i3 için `i as u3`, j : i4 için `j as u4`),
  `x >> `, `x << ` ve `s >> ` (x : u8, s : i8) miktarlarının yerine koyar,
  tasarım tanısız geçer ve Verilator'da i = -1, 2, -3 ve j = -1, 3, -4 için
  elle hesaplanan sonuçları verir (x = 151: `x >> 7` = 1, `x << 7` = 128,
  `s >>> 7` = -1; j = -1 için 0, 0, -1; değerler testin başında). Docker'da
  Verilator 5.054 ile `3 passed`. Aynı testler main'in ikilisiyle işaretli
  miktarlı tasarımda da `3 passed` verir: dönüşüm bugünkü SV okumasını
  korur.
- Çıktı karşılaştırması (ADR-0136'nın yöntemi): main ile dalın ikilileri
  depodaki bütün `volt` dosyalarında (gölgenin girdisi, `examples/` dahil
  504; `tests/ui/fail` 348; `tests/suggestions`, `tests/fuzz_regressions`,
  `tests/quickfix` 109) ve kitabın 31 `volt` bloğunda `volt build
  --single-file --emit=sva,sdc` ve `volt check`: 992 girdinin 976'sında
  çıkış kodu, üretilen dosyalar (sürüm satırı dışında) ve tanı kodları
  aynı; 16 fark yeni dosyaların (on beş `tests/ui/fail`, bir
  `tests/real_bugs`) yeni E2003'leridir.
- Değişen mevcut test yok: dalın tam test koşusunda (`just check`) hiçbir
  mevcut test işaretli miktarı kabul edilen girdi olarak kullanmıyordu.
- Gerçek hata derlemi: `tests/real_bugs/480_signed_shift_amount.volt`
  (`//~ E2003`).

## Sınırlar

- **Soneksiz negatif literal miktar** (`x >> -1`) ve negatif argümanlı
  Trit dışı generic const (`module G<const K : i8>`, `G<-1>`, `x >> K`):
  kabul edilir, değişmez. Literalin tipi literaldir, işaretli tamsayı
  değil; generic const literal kalır (ADR-0148 Karar 3). Üretilen SV `x >>
  -1`'dir: SV 32 bitlik -1'i işaretsiz okur (2^32 − 1), sonuç 0 (işaretli
  `>>`'de işaret bitleri) ve tanı çıkmaz. Sabit değerlendirmede negatif
  miktar ise E2024'tür (`consteval.rs` `shift_overflow`). Kapsam dışı (bu
  ADR'nin kuralı tipe bakar); bakımcıya issue metni önerildi.
- **Negatif değerli işaretli sabit:** E2003 alır (Karar 1). Yardımın kodu
  uygulanınca (`x >> (K as u8)`, `const K : i8 = -1`) sabit değerlendirme
  dönüşümü uygulamaz ve değeri -1 sayar (#422'nin kökü, ADR-0147
  Sınırlar): W2013 çıkmaz, oysa miktar 255'tir. Donanımın değeri doğrudur
  (SV miktarı 255 okur, sonuç 0); eksik olan uyarıdır. Sabit miktarın doğru
  yolu onu `uN` tanımlamaktır.
- **64 bitten geniş işaretli miktar:** yardım `u64`'e çevirir (Karar 3);
  sonuç bugünkü SV okumasından yalnız |değer| ≥ 2^64 − N iken ayrılır.
- **Generic `const K : i8` miktar:** literal kalır (ADR-0148 Karar 3);
  `G<3>` ile `x >> K` örnekte `x >> 3`'tür, kural uygulanmaz.
  `a_generic_signed_const_amount_is_a_literal_and_is_unchanged` bugünkü
  davranışı sabitler. Parametrenin tipi tip denetimine ulaştığında kural
  kendiliğinden uygulanır.
- **Test dilinde kaydırma** (`test` bloklarında `a << b`): kapsam dışı;
  test dili tipsizdir ve değerleri 64 bitlik bit deseni olarak okur.
- **Üreticinin kendi kaydırmaları** (adres genişliğine uymayan vektör
  indeksi `1'((x) >> i)`'ye iner, ADR-0108 #123): miktar indekstir ve
  ADR-0147'den beri işaretsizdir.

## Reddedilenler

- **Negatif miktarı ters yönde kaydırma saymak** (`x >> -1` = `x << 1`).
  Dile yeni bir anlam ekler ve üretilen SV bir karşılaştırma ve iki
  kaydırma kazanır; bir yamada yeni anlam eklenmez (ADR-0100).
- **İşaretli miktarı işaretsiz okumayı spec'e yazmak** (bugünkü SV'yi kural
  yapmak). Kaynak işaretli bir değer gösterir, donanım başka bir miktar
  kullanır; aynı -1 miktarın genişliğine göre başka bir sonuç verir ve fark
  yine tanısız kalır.
- **Değere bakan kural** (yalnız negatif olabilen miktarı reddetmek).
  Miktar bir sinyaldir; değeri derleme zamanında bilinmez.
- **Makine önerisi** (`i` → `i as u3`, `MaybeIncorrect`). Negatif değerde
  büyük bir miktarı seçmek tasarımcının niyetidir (İ4); yardım yolu
  gösterir.
- **Üreticide denetlemek.** Kural iki yerde hesaplanırdı (ADR-0137).
