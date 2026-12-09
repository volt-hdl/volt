# ADR-0149: Kaydırma Miktarı İşaretsiz Olmalı — İşaretli Tamsayı Tipli Miktar E2003, Yardım Aynı Genişlikte

> Statü: Uygulandı — 2026-11-29
> İlgili: ADR-0147 (aynı kural indekste; Sınırlar'ın "Kaydırma miktarı" maddesini bu ADR kapatır), ADR-0120 (genişlik kadar ya da daha fazla kaydırmanın değeri; değişmez, yardım onu söyler), ADR-0148 (Karar 3: Trit dışındaki generic const literal kalır; generic Trit sabiti miktar olarak E2003 kalır), ADR-0100 (sessiz yanlış düzeltmesi önce kabul edileni reddedebilir; yamada yeni kod yok), ADR-0125 (tanının üç parçası, help'teki kod sınanır), ADR-0137 (kural tek yerde), ADR-0144 (ret tablosuna iki satır), ADR-0108 (modelin "signed shift amount" okuması), ADR-0117 (gerçek hata derlemi), ADR-0099 (kullanıcı metninde ADR ve spec yolu yok), ADR-0167 (Karar 6'nın "literal tipli miktar" koşulunu kaldırır: değeri bilinen negatif miktar tipinden bağımsız E2024), ADR-0172 (Karar 6'yı blok içi `for`'da çalıştırır: gövde her yineleme değeri için denetlenir)
> Issue: #480, #488 (Karar 6)
> Tarih: 2026-11-29
> Etkilenen: `crates/volt-hir/src/typeck/binop.rs` (`synth_shift`; YENİ: `reject_shift_amount`, `signed_shift_amount_error`, `negative_shift_amount_error`), `crates/volt-hir/src/typeck/mod.rs` (`in_const_item` belgesi), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E2003 ve E2024 notu), `crates/volt-difftest/src/{reject,model}.rs` (`Op::ShiftBy`, `Operand::NegLit`, dört satır), `crates/volt-difftest/tests/reject_tests.rs`, `crates/volt-hir/tests/{signed_shift_amount_tests,negative_shift_amount_tests,ui_semantic_tests}.rs`, `crates/volt-driver/tests/{signed_shift_amount_sim_tests,negative_shift_amount_sim_tests}.rs` (YENİ), `tests/ui/fail/345`–`369` (YENİ), `tests/real_bugs/{480_signed_shift_amount,488_negative_shift_amount}.volt` (YENİ), `CHANGELOG.md`; spec type-inference.md §3.3 için yama bakımcıda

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

`uN`, esnek `uN` ve soneksiz literal miktar bugünkü gibi kabul edilir
(değeri derleme zamanında bilinen negatif literal tipli miktar dışında,
Karar 6); Trit, `bits<N>` ve `bool` miktar bugünkü tanısını alır. Sol işlenenin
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

### 6. Negatif sabit miktar E2024'tür

Bakımcının kararı (#488, 2026-11-29): değeri derleme zamanında bilinen ve
negatif olan bir kaydırma miktarı E2024'tür, indekste `x[-1]`'in E2006
alması gibi. Karar 1'in kuralı tipe bakar ve soneksiz literalin tipi
literaldir; Trit dışı generic const da literal kalır (ADR-0148 Karar 3).
Bu yüzden `x >> -1`, `x << -1`, `x >> (0 - 1)` ve `G<-1>` ile `x >> K`
(`const K : i8`) Karar 1'e takılmıyordu; üretilen SV `x >> -1`'dir ve SV
32 bitlik -1'i işaretsiz okur (2^32 − 1): x : u8 = 151 için `x >> -1` =
0, `x << -1` = 0, işaretli `s >> -1` = -1, `G<-1>` ile `x >> K` = 0, tanı
yok (Doğrulama). Sabit değerlendirmede aynı negatif miktar zaten E2024'tür
(`const C : u8 = 1 << -1`, `consteval.rs` `shift_overflow`).

**Küme.** Tipi literal olan miktar (soneksiz literal, `-1`, `-0x1`,
parantezli ya da literal aritmetiği olan sabit ifade `(0 - 1)`, `(2 -
3)`; Trit dışı generic const ve onunla kurulan ifade, `G<3>` ile `K - 4`;
açılan bir `for` döngüsünün değişkeniyle kurulan ifade, i = 0 için `i -
1`), değeri tip denetiminin zaten kullandığı sabit değerlendirmede
(`try_const_eval`, W2013'ün ve indeksin E2006'sının okuduğu değer;
ADR-0137: yeni bir değerlendirici yok) negatifse E2024'tür. Kaydırma
nerede yazılırsa yazılsın (Sorun'daki yollar), `<<` ve `>>`, sol işlenen
`uN`, `iN` ya da `bits<N>`. Generic modülün gövdesi her argümanla ayrı
denetlenir: aynı `x >> K` `G<3>` ile kabul edilir, `G<-1>` ile E2024'tür.

**Sıra.** `reject_shift_amount`'ta üçüncü kural: sayısal olma kuralı
(§3.3), işaretli tip kuralı (Karar 1), sonra negatif sabit değer kuralı.
İşaretli tipli ve negatif değerli sabit (`const K : i8 = -1`, `-1i8`)
bugünkü gibi E2003 alır, ikinci tanı çıkmaz. `uN` ya da esnek `uN` tipli
miktarın değeri tipi gereği negatif değildir ve bu kurala girmez: sabit
değerlendirme dönüşümü uygulamaz (`K as u8`'i, K = -1 iken, -1 okur;
#422'nin kökü, ADR-0147 Sınırlar) ve kural ona bakarsa Karar 3'ün
yardımının kodu (`x >> (K as u8)`, donanımda 255) yanlış bir E2024 alırdı.
Üst düzey bir `const` bildiriminde negatif miktarı sabit değerlendirme
bildirir (E2024, bugünkü tanısı); tip denetimi orada ikinci tanı vermez
(`in_const_item`, E2022 ve E2023 gibi). Negatif miktar genişlikten büyük
olamaz: reddedilen miktara W2013 çıkmaz.

**Tanı** (ADR-0125, ADR-0099; yeni kod yok, ADR-0100):

- ileti: `invalid shift amount: -1`; sabit değerlendirmedeki negatif
  miktar tanısının biçimi;
- etiket, miktar ifadesinin üstünde: `this amount is -1 at compile time`;
- `reason`: `SystemVerilog reads a shift amount as an unsigned number, so
  a negative amount shifts by a large amount`;
- `help` (ADR-0125 §2 (a), kodla): `write a non-negative amount, or the
  other shift operator for the other direction (x << 1 for x >> -1)`;
  kodda işleç kaydırmanın öteki işleci, miktar değerin mutlak değeridir
  (`x << -3` için `x >> 3`).

Yardım yer tutucu ad kullanır (`x`, Karar 3 gibi). Makine önerisi yoktur:
negatif miktarın niyeti, öteki yön mü, başka bir sabit mi, tasarımcınındır
(İ4). `volt explain E2024`'ün notu iki dilde bir paragraf alır.

**Fark testi.** Ret tablosu iki satır alır: `negative integer constant: x
<< a` ve `... x >> a`, beklenen E2024 (yeni işlenen `Operand::NegLit`:
`-k`, `-(k)` ve `a - b`, a < b); modelin `Unspecified("negative shift
amount")` okuması E2024 olur.

Gerekçe: miktarın değeri derleme zamanında bilinir ve negatiftir; kaydırma
miktarı bir uzaklıktır, SV onu işaretsiz okur ve kaynakta yazılı -1
donanımda 2^32 − 1 olur. Değer bilindiği için tasarımcının niyeti tahmin
edilmeden reddedilebilir (Reddedilenler'deki "değere bakan kural" bir
sinyal miktar içindir; sabit miktarın değeri bellidir). Sabit
değerlendirme aynı miktarı zaten reddediyordu; kural iki yolu aynı koda
getirir.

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
   Karar 6 ile önce kabul edilen bir girdi daha reddedilir: değeri
   derleme zamanında bilinen negatif miktar (`x >> -1`, `x >> (0 - 1)`,
   `G<-1>` ile `x >> K`, açılan döngüde `x >> (i - 1)`). Gerekçe yine
   ADR-0100'ün sessiz yanlış istisnasıdır: önceki çıktı kaynakta yazılı
   -1 yerine 2^32 − 1 kadar tanısız kaydırıyordu (sonuç 0 ya da işaret
   bitleri); değer bilindiği için ret doğru bir programı yakalamaz, çünkü
   negatif uzaklığın dilde anlamı yoktur (Reddedilenler, ilk madde).
   CHANGELOG'da ayrı bir "Davranış değişikliği" maddesi. `uN` tipli
   miktarlar, pozitif sabit miktarlar ve sinyal miktarlar değişmez
   (Doğrulama).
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

Karar 6 (#488), main = 7545c463:

- Bugünkü davranış (kaynak değişmeden, `volt check` ve `volt build
  --single-file`): `x >> -1`, `x << -1`, `x >> (-1)`, `x >> -0x1`, `x >>
  (0 - 1)`, `x >> (2 - 3)`, `s >> -1` (s : i8), fn gövdesinde `x >> -1`,
  `G<-1>` ile `x >> K` (`const K : i8`), `G<3>` ile `x >> (K - 4)` ve
  açılan döngüde `x >> (i - 2)` tanısız; SV `x >> -1`, `x << -1`, `x >>
  (-1)`, `s >>> -1`, döngüde `x >> (-2)`. Soneksiz `const` yoktur (`const K
  = -1` E0001: tip zorunlu). `G<3>` ile `x >> K` `x >> 3`; `G<9>` W2013.
  Generic `const K : u8` ile `G<-1>` E2010 (ayrıştırmada); `const K : i8
  = -1` ile `x >> K` E2003; `const C : u8 = 1 << -1` E2024 (sabit
  değerlendirme). Döngüde `x[i - 2]` E2006 (indeksin karşılığı). Verilator
  5.054 (Docker, `volt test`), x = s = 151: `x >> -1` = 0, `x << -1` = 0,
  `s >> -1` = -1, `G<-1>` ile `x >> K` = 0.
- Depoda kullanım: 971 `volt` dosyası ve kitabın 31 bloğu iki ikiliyle
  karşılaştırıldı (aşağıda); negatif sabit miktar kullanan girdi yok
  (`examples/`, kitap ve `tests/ui/pass` dahil; fark yalnız yeni
  dosyalarda).
- Önce kırmızı (main'in kaynağı, yeni testler eklendi):
  `negative_shift_amount_tests`'in 16 testinin 10'u düşer (negatif sabit
  miktar tanısız kabul edildiği için); geçen 6'sı bugünkü davranışı
  sabitler (const bildiriminde tek E2024, işaretli negatif sabitin tek
  E2003'ü, `u8` generic'in tek E2010'u, negatif olmayan ve sabit olmayan
  miktar, `uN` miktarın yanlış E2024 almaması).
  `a_negative_unsuffixed_literal_amount_is_e2024_not_e2003`,
  `ui_fail_361_369_negative_shift_amount_e2024`, `real_bugs` (#488:
  beklenen E2024, `volt check` PASS),
  `negative_shift_amount_sim_tests` ve `difftest-reject`'in
  `every_row_generates_cases_the_model_rejects_with_the_rows_code`'u
  düşer; dokuz `tests/ui/fail` dosyası (361–369) ve
  `tests/real_bugs/488_negative_shift_amount.volt` main'in `volt
  check`'inde tek tek `0 error(s), 0 warning(s)` verir. Ret kipi (tohum
  458, satır başına 8) main'in ikilisiyle 16 negatif sabit örneğini kabul
  eder (`diffs=16`). Sonra hepsi geçer (döngü testi kuralla birlikte
  eklendi, `negative_shift_amount_tests` 17 test), ret kipi `diffs=0`.
- Yardımın kodu (ADR-0125 §4): `negative_shift_amount_tests` öteki işleci
  ve mutlak değeri miktarın yerine koyar, tanı çıkmaz.
  `negative_shift_amount_sim_tests` yardımı `volt check`'in kendi
  çıktısından alır (`x >> -1` için `x << 1`, `x << -3` için `x >> 3`),
  tasarım tanısız geçer ve Verilator'da elle hesaplanan sonuçları verir
  (x = s = 151: 46, 18, 46; x = s = 1: 2, 0, 2). Docker'da Verilator 5.054
  ile `2 passed`.
- Çıktı karşılaştırması (aynı yöntem): main ile dalın ikilileri depodaki
  971 `volt` dosyasında ve kitabın 31 bloğunda `volt build --single-file
  --emit=sva,sdc` ve `volt check`: 1002 girdinin 992'sinde çıkış kodu,
  üretilen dosyalar (sürüm satırı dışında) ve tanı kodları aynı; 10 fark
  yeni dosyaların (dokuz `tests/ui/fail`, bir `tests/real_bugs`) yeni
  E2024'leridir.
- Değişen mevcut test: `a_negative_unsuffixed_literal_amount_is_unchanged`
  (Karar 1'in Sınırlar'ını, #488'in davranışını sabitliyordu) E2024 bekler;
  `reject_tests`'in kaydırma satırları testi miktarı satırın işlenenine
  göre denetler. Başka bir mevcut test negatif sabit miktarı kabul edilen
  girdi olarak kullanmıyordu (dalın tam test koşusu).
- Gerçek hata derlemi: `tests/real_bugs/488_negative_shift_amount.volt`
  (`//~ E2024`).

## Sınırlar

- **Soneksiz negatif literal miktar** (`x >> -1`) ve negatif argümanlı
  Trit dışı generic const (`module G<const K : i8>`, `G<-1>`, `x >> K`):
  Karar 1'in kuralı tipe bakar ve ikisine de uygulanmaz (literalin tipi
  literaldir, generic const literal kalır, ADR-0148 Karar 3). Üretilen SV
  `x >> -1`'dir: SV 32 bitlik -1'i işaretsiz okur (2^32 − 1), sonuç 0
  (işaretli `>>`'de işaret bitleri) ve tanı çıkmıyordu (#488). **Karar 6
  ile kapandı:** değeri derleme zamanında bilinen negatif miktar E2024'tür.
- **Değeri sabit değerlendirmede negatif çıkan `uN` tipli miktar**
  (Karar 6'nın kümesi dışında): `x >> (K as u8)` (K : i8 = -1, Karar 3'ün
  yardımı; donanımda 255), `x >> ((-1) as u8)` (W2010), `x >> (K - 4)`
  (K : u8 = 3) ve `const D : u8 = K - 4` ile `x >> D` kabul edilir,
  değişmez. Tip gereği değerleri negatif değildir; sabit değerlendirme
  dönüşümü uygulamaz ve işaretsiz çıkarmayı sarmaz (#422; `const D : u8 =
  K - 4`'ün kabulü #214). W2013 bunlarda çıkmaz (miktar 255 ya da 511'dir,
  x : u8 için sonuç yine 0). `x >> (K - 4)`'ün SV'si `x >> (-1)`'dir (miktar 2^32 −
  1), aynı ifade atamada `9'd3 - 9'd4` (511): sol işlenen 511 bitten
  genişse iki okuma ayrılabilir; ölçülmedi, bakımcıya issue metni
  önerildi.
- **Yardımın kodu ve genişlik:** negatif miktarın mutlak değeri sol
  işlenenin genişliğine (N) eşit ya da büyükse yardımın kodu (`x >> -9`
  için `x << 9`, x : u8) W2013 alır (ADR-0120): miktar o zaman bütün
  bitleri dışarı kaydırır ve uyarı bunu söyler.
- **Sabit değerlendirmenin E2024'ü** (`const C : u8 = 1 << -1`) bugünkü
  metnini korur: etiketi `shift must be in the range 0..128`, `reason`'ı
  `the result exceeds the i128 range`; negatif miktar için bu neden doğru
  değildir. Karar 6 o tanıya dokunmaz (tek tanı, tip denetimi orada
  susar); bakımcıya issue metni önerildi.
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
  kendiliğinden uygulanır. Negatif argüman (`G<-1>`) Karar 6 ile E2024'tür.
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
