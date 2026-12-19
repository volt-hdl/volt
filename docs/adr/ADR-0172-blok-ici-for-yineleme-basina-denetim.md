# ADR-0172: Blok İçi `for`'un Gövdesi Her Yineleme Değeri İçin Denetlenir — Değişkenle Kurulan İfade Modül Düzeyi `for`'un Tanılarını Alır

> Statü: Uygulandı — 2026-12-10
> İlgili: ADR-0174 (§6'nın bütçesi kümeye göre bir sınır olur: bütçeyi aşan küme E2027 alır, iç döngü değersiz denetlenmez; Sınırlar'ın "Denetim bütçesi" ve "Literal aritmetiğinin taraması" maddelerini kapatır), ADR-0149 (Karar 6: açılan döngünün değişkeniyle kurulan negatif miktar E2024; bu ADR kuralı blok içi `for`'da çalıştırır), ADR-0147 (indeks kuralı, E2006), ADR-0171 (§5: sabit gölgesinin bilinen boşluğu; tablonun anahtarı değişmez, boşluk sürer), ADR-0041 (blok içi `for`'u üretici açar), ADR-0056 (modül düzeyi `for` ayrıştırıcıda açılır; yineleme notu ve etiketi), ADR-0068 (tanı katlama), ADR-0073 (sürücü tablosu), ADR-0120 (W2013), ADR-0100 (sessiz yanlış düzeltmesi önce kabul edileni reddedebilir), ADR-0125 (tanının üç parçası), ADR-0182 (Sınırlar'ın "Sabit tablosu yineleme başına değer taşımaz" maddesini kapatır: tablo her yinelemenin değerini ifade ve yineleme zinciriyle taşır, düz tablonun anahtarı değişmez)
> Issue: #631; sabit tablosunun yineleme başına değeri (§7, bilinen boşluk) #644
> Tarih: 2026-12-09 (bakımcının kararları 2026-12-09)
> Etkilenen: `crates/volt-hir/src/typeck/block_for.rs` (YENİ), `crates/volt-hir/src/typeck/{mod,stmt,select,type_ref,synth,arith_cut,literal_fold}.rs`, `crates/volt-hir/src/consteval.rs` (`bind_loop_var`, `unbind_loop_var`), `crates/volt-hir/src/lib.rs` (yineleme notu), `crates/volt-hir/src/drivers.rs` (özdeş kayıt bir kez), `crates/volt-diagnostics/src/fold.rs` (`TaggedFolder`), `crates/volt-driver/tests/block_for_iteration_tests.rs` (YENİ), `crates/volt-driver/tests/const_shadow_tests.rs` (bilinen boşluğun gerekçesi ve sınırı), `crates/volt-hir/tests/negative_shift_amount_tests.rs`, `tests/ui/fail/6311`–`6323`, `tests/ui/pass/6311`–`6313`, `tests/real_bugs/631_block_for_loop_variable_checks.volt`, `book/src/limitations.md`, `CHANGELOG.md`; spec const-eval.md §8 ve sv-mapping.md §16 için yama bakımcıda
> DOKUNULMADI: üretilen SV (derlemde derlenen her tasarım için bayt bayt aynı), SVA, SDC, XDC, sürücüler; tanı kodları; E2027'nin 4096 sınırı; `CheckedTypes::const_value`'nun anahtarı

## Sorun

`comb` ve `on` içindeki `for`'u SV üreticisi açar: gövdeyi her yineleme
için yazar, döngü değişkeninin yerine o yinelemenin değerini koyar
(ADR-0041, sv-mapping §16). Modül düzeyi `for`'u ise ayrıştırıcı açar
(ADR-0056); tip denetimi her yinelemenin kopyasını ayrı denetler.

Tip denetimi blok içi `for`'un gövdesini bir kez, değeri olmayan bir
değişkenle denetliyordu. Değişkenle kurulan ifadenin (`i - 1`, `i + 6`)
değeri bilinmediğinden değeri okuyan kurallar çalışmıyordu. Aynı satır
modül düzeyinde tanı alıyor, blokta almıyordu (#631, ölçüm `main`
0d649582):

| Biçim | Blok içi `for` (0.1.15) | Modül düzeyi `for` |
|---|---|---|
| `r[0] <= d; for i in 0..4 { r[i] <= r[i - 1] }` | tanı yok; SV `r[0] <= r[-1];`, `d` saklanmıyor | E2006 "index -1 out of bounds (width 4)" |
| `a = x >> (i - 2)` (comb ve on) | tanı yok; SV `x >> (-2)`, 2^32 − 2 kaydırma | E2024 "invalid shift amount: -2" |
| `a = x >> (i + 6)`, i = 2 | tanı yok | W2013 |
| `a = x[i +: 4]`, i = 5 | tanı yok; SV `x[5 +: 4]` | E2006 "index 8 out of bounds (width 8)" |
| dizi register'ı `m[i + 1] <= m[i]`, dizi teli, giriş dizisi, register dizisinden okuma | tanı yok; SV `m[4]`, `w[32 +: 8]` | E2006 |
| çıkış dizisi `y[i - 1]` | tanı yok; SV `y[8 * (-1) +: 8]` | E2006 |
| iç içe `x >> (i - j - 1)`, `z[i + j + 6]` | tanı yok | E2024 -1, E2024 -2, E2006 |
| generic `G<1>`: `x >> (i - N)`, `r[i - N]` | tanı yok | E2024, E2006 |
| negatif başlangıç `for i in (0 - 2)..1 { a[i] = x >> (i + 1) }` | tanı yok; SV `a[8 * (-2) +: 8]`, `x >> (-1)` | E2006 -2, E2024 -1, E2006 -1 |
| sabit genişlikli aralık `x[i + 3 : i]`, `x[i * 4 + 3 : i * 4]` | E2008 | derlenir |
| `let t : uint<i + 1> = i; ys[i] = x + (t as u8)` | tanı yok; SV tek `logic t;`, `i = 2`'de `t = 3'd2` 0 saklar | derlenir (her yineleme kendi `t`'si) |

İlk dokuz satır sessiz yanlıştır: derlenen donanım, aynı satırın modül
düzeyinde reddedildiği bir değeri okur ya da yazar. ADR-0149 Karar 6
"açılan bir `for` döngüsünün değişkeniyle kurulan ifadenin" değerinin tip
denetiminde bilinmesini ister; kural blok içi döngüde uygulanmıyordu.
Onuncu satır aynı kökün gürültüsüdür: tip denetimi sınırları değersiz
gördüğü için her aralık E2008 alıyordu. Son satır ayrı bir köktür (üretici
blok `let`'ini işlem başına bir yerel olarak bildirir) ve aynı düzeltmeyle
görünür olur.

## Karar

### 1. Gövde her yineleme değeri için denetlenir (bakımcı kararı 1)

Sınırları derleme zamanı tamsayısı olan, boş olmayan ve en çok 4096
yinelemeli blok içi `for`'un gövdesini tip denetimi `[start, end)`
aralığının her değeri için ayrı denetler; generic modülün gövdesinin her
argümanla ayrı denetlenmesi gibi. Her yinelemede değişken o değere
bağlıdır (`ConstEvaluator::bind_loop_var`), değeri okuyan bütün kurallar
modül düzeyi `for`'daki gibi çalışır: E2006 (indeks, `+:`, dizi register'ı,
dizi teli, dizi portu, bellek, çıkış dizisi), E2024, W2013, E2007 (ters
aralık), E2010 ve E2023 (literal aritmetiği). İç içe döngüde her (i, j)
birleşimi denetlenir.

Boş döngü (`0..0`), sınırı sabit olmayan döngü (E2021) ve 4096'dan fazla
yinelemeli döngü (E2027) bugünkü gibi bir kez, değişkeni değersiz
denetlenir: E2021'i ve E2027'yi üretici verir; bu ADR o tanılara ve
4096 sınırına dokunmaz.

Değere bağlı bir sonuç ne sabit değerlendiricinin önbelleğine ne sabit
tablosuna (ADR-0171) yazılır: aynı düğüm başka yinelemede başka değer
alır (§7).

### 2. Negatif sınır kabul edilir (bakımcı kararı 2)

`for i in (0 - 2)..1` kabul edilir: const-eval.md §8 sınırların derleme
zamanı tamsayısı olmasını ister, işaretini sınırlamaz. Denetim her değeri,
negatifleri de kapsar (`a[i]` `i = -2`'de E2006). `loop_bounds` (u32;
sürücü analizinin eleman aralığı, ADR-0073) negatif sınırda bugünkü gibi
kaydedilmez; yineleme başına denetimde sürücü kaydı o yinelemenin
değerinden gelir, `loop_bounds`'a ihtiyaç duymaz. `literal_fold`'un
döngü değişkeni aralığı i128'e genişledi (`loop_var_range`): bağlı
değişken tek değerdir, bağlı olmayanın aralığı `loop_bounds`'tan gelir.

### 3. Değişken her yinelemede soneksiz bir literaldir (bakımcı kararı 3)

Döngü değişkeninin tipi soneksiz literalin tipidir ve her yinelemede
değeri o yinelemenin sayısıdır; üreticinin yazdığıyla aynı (sv-mapping
§16). `i < 3`'ün E2005'i (#635) bu ADR'nin konusu değildir; sayısı
değişmedi (ölçüm: `for i in 0..8 { if i < 3 { … } }` main'de ve dalda
dokuz E2005, ikisinde de üretici verir).

### 4. Yinelemelerin tanıları katlanır; not modül düzeyinin biçimidir

Bir yinelemenin tanıları o yinelemenin (değişken, değer) zinciriyle
etiketlenir. Aynı tanının (kod, önem, ileti, konum, notlar; ADR-0068'in
kimliği) yinelemelerdeki kopyaları bir kez raporlanır. Not ve ikincil
etiket modül düzeyi açılımınkiyle aynıdır, yeni metin yoktur:

- bir yinelemede: "in the unrolled 'for' iteration i = 0" (tr "'for'
  döngüsünün i = 0 yinelemesinde");
- birden çok yinelemede: "reported once; occurs in N unrolled 'for'
  iterations (i = 0..3)" (tr "bir kez raporlandı; N açılmış 'for'
  yinelemesinde geçiyor (i = 0..3)"); iç içe döngüde her değişkenin
  aralığı (`i = 0..1, j = 0..1`);
- döngünün başlığında ikincil etiket "'for' loop unrolled at compile time
  here".

Bir yinelemede iki kez verilen aynı tanı (aynı tipin iki kez çözülmesi)
o yinelemeyi bir kez sayar. Değerden bağımsız tanı (`ys[i] = w`, `w`
geniş) her yinelemede aynıdır: bir kez, bütün yinelemeleri adlandıran
notla raporlanır.

Literal aritmetiğinin tanıları (E2010, E2023) artık her başarısız
yinelemede verilir, modül düzeyindeki gibi; 0.1.15 ilk başarısız
yinelemeyi "in the iteration i = 2" notuyla veriyordu
(`tests/ui/fail/236`, `239`, `240`).

### 5. Bir ifadenin ve bildirimin tipi yinelemeden yinelemeye değişmez (bakımcı kararı, 2026-12-09)

Üretici blok gövdesini bir tip tablosundan yazar ve blok `let`'ini işlem
başına bir yerel olarak bildirir. Tipi yinelemeye göre değişen bir ifade
ya da bildirim doğru yazılamaz:

- **Genişliği değişen aralık ve parça seçimi** (`x[i : 0]`, `x[0 +: i +
  1]`) bugünkü E2008'ini aynı ileti, etiket ve yardımla alır ("range bounds
  must be compile-time constants", "part-select width must be a
  compile-time constant"); not tanının çıktığı yinelemeyi adlandırır.
  Genişliği her yinelemede aynı olan aralık (`x[i + 3 : i]`) derlenir.
- **Genişliği ya da uzunluğu döngü değişkenini okuyan tip** (`uint<i +
  1>`, `bits<i + 1>`, `sint<i + 2>`, `[u8; i + 1]`, `[x; i + 1]`, `x as
  uint<i + 8>`) var olan E2021'i alır: ileti "expected a constant
  expression" (tr "sabit ifade bekleniyor"); etiket değişkenin altında
  "the loop variable 'i' of a 'for' in a block changes from one iteration
  to the next" (tr "blok içindeki 'for'un 'i' değişkeni yinelemeden
  yinelemeye değişir"); yardım "use a width that does not depend on 'i',
  or write the 'for' at module level, where each iteration declares its
  own signal" (tr "'i'ye bağlı olmayan bir genişlik yazın ya da 'for'u
  modül düzeyine alın; orada her yineleme kendi sinyalini bildirir");
  gerekçe notu "a type in the body of a 'for' inside 'comb' or 'on' has
  one width for every iteration" (tr "'comb' ya da 'on' içindeki
  'for'un gövdesindeki bir tipin her yinelemede tek genişliği vardır").
  Yardım bir makine önerisi taşımaz: doğru genişlik tasarıma bağlıdır.
  Modül düzeyi `for`'da aynı tip derlenir.

0.1.15 `uint<i + 1>`'i tanısız derliyor ve tek bir 1 bitlik `t`
bildiriyordu (`i = 2`'de `t = 3'd2` 0 saklar, `ys[2]` `x + 2` yerine
`x`). Bu sessiz yanlış ayrı bir köktendir (üreticinin tek yereli); bu
ADR onu reddederek kapatır.

### 6. İç içe döngülerin denetim bütçesi

Gövde, iç içe döngülerin yineleme sayılarının çarpımı kadar denetlenir.
Çarpım en çok 65 535'tir: modül düzeyi açılımın derleme birimi başına
yineleme bütçesi (u16 `Span.ctx`, ADR-0056'nın açılımı). Üretici blok
içi döngülerin çarpımını sınırlamaz; bu yüzden bütçeyi aşacak iç döngü
reddedilmez, 0.1.15'teki gibi bir kez, değişkeni değersiz denetlenir
(dış döngülerin değerleri bağlı kalır). 4096 × 16 = 65 536 bütçeyi aşar,
255 × 256 = 65 280 aşmaz (`block_for_iteration_tests.rs` sınırı sınar).

### 7. Sabit tablosu (ADR-0171 §5)

ADR-0171 §5 sabit gölgesinin bilinen boşluğunu bu sorunun köküne bağlar
ve değerin tabloya nasıl yazılacağını ikinci PR'a ya da #631'in PR'ına
bırakır. Karar: tablonun anahtarı (ifade indeksi) değişmez; yinelemeden
yinelemeye değişen değer tabloya yazılmaz. Tip denetimi artık her değeri
bilir ve denetler; tablo bir düğüme tek değer taşıdığı için gölgenin
bilinen boşluğu sürer, gerekçesi "tablo yineleme başına değer taşımıyor"
olur. Yineleme başına değerin tabloya girişi ADR-0171 §6'nın ikinci
PR'ında karara bağlanır; eksik bir issue ile izlenir (açılması
bekleniyor). Var olan derlemde boşluğun sayısı 143'te kaldı; bu ADR'nin
eklediği üç `tests/ui/pass` dosyası 34 okuma ekledi (6311: 22, 6312: 6,
6313: 6), sınır 177.

### 8. Sürücü tablosu özdeş kaydı bir kez tutar

Yineleme başına denetimde değere bağlı olmayan bir hedef (`y = …`) her
yinelemede aynı sürücü kaydını üretir. Çift sürücü denetimi kayıtları
çiftler halinde karşılaştırır; 68 921 özdeş kayıt (41³'lük iç içe döngü)
denetimi 2 saniyeye çıkarıyordu. Özdeş kayıt (aynı konum, grup, tür, bit
aralığı, alan) sonucu değiştirmez: çakışma simetriktir ve ilk çakışan çift
önceki kopyayla bulunur. Kayıt bir kez tutulur. Bir `let`'in başlangıç
sürücüsü ilk yinelemede kaydedilir; değere bağlı hedef (`ys[i]`) her
yinelemede kendi elemanını kaydeder, kapsam (E4012) eleman eleman kesindir.

## Ölçüm

Ölçüm Windows'ta, release ikilileri, `main` 0d649582 ve bu dal; medyan.

| Girdi | main | dal | oran |
|---|---|---|---|
| 4096 yinelemeli blok içi `for` (`volt check`) | 23 ms | 34 ms | 1,46 |
| iç içe 64 × 64 (`volt check`) | 18 ms | 35 ms | 1,93 |
| `tests/real_bugs/152` (41³, bütçeyi aşar) | 50 ms | 60 ms | 1,2 |
| derlem: `examples`, `templates`, `tests/ui/pass` (226 dosya, `volt build`) | 3,21 s | 3,21 s | 1,00 |

Derlemde en çok yavaşlayan dosya 1,27 kat (12 → 15 ms). Çıktı
karşılaştırması (`volt check --format json`, `volt build --single-file
--emit=sva,sdc,xdc,rust,c,regmap`; `examples`, `templates`, `demo`,
`tests/ui`, `tests/fixtures`, `tests/real_bugs` ve kitabın 33 `volt`
bloğu, 999 girdi): üretilen dosyalar yalnızca derleme sonucu değişen
girdilerde farklıdır (yeni tanı alan ve artık derlenen dosyalar); iki
tarafta da derlenen her girdinin bütün çıktıları bayt bayt aynıdır. Tanı
farkları: §1'in yeni tanıları, `tests/ui/pass/6311`'in E2008'lerinin
kalkması, `tests/ui/fail/236`, `239`, `240`'ın notu ve 240'ın ikinci
E2010'u, `tests/real_bugs/152`'nin E2010 sayısı (1 → 122; bütçe §6).

## İlke denetimi

- **Kural tek yerde (ADR-0137).** Değeri okuyan kurallar değişmedi;
  değişen, değerin tip denetiminde bilinmesidir. Modül düzeyi ve blok
  içi `for` aynı kuralı aynı metinle alır.
- **Yeni kod, sözdizimi, seçenek yok (ADR-0100).** E2021'in var olan
  kodu ve biçimi kullanılır; E2008 bugünkü metniyle kalır.
- **Kullanıcı metninde ADR numarası ve spec yolu yok (ADR-0099).**
- **Sessiz yanlış düzeltmesi önce kabul edileni reddeder (ADR-0100):**
  son hane.

## Doğrulama

- `crates/volt-driver/tests/block_for_iteration_tests.rs`: `tests/ui/fail/6311`–`6323`'ün
  işaretli satırları; blok ve modül düzeyi `for`'un aynı kod ve iletiyi
  vermesi; not, etiket ve katlama (en, tr); `let` sürücüsü; eleman
  kapsamı; boş ve sınırı aşan döngü; denetim bütçesinin sınırı; E2008 ve
  E2021'in metni; `tests/ui/pass/6311`–`6313`'ün Verilator'da elle
  hesaplanmış değerleri (kaydırma yazmacında `d` dört kenar sonra `q`'da).
- `crates/volt-hir/tests/negative_shift_amount_tests.rs`: blok içi
  biçimin E2024'ü.
- `tests/real_bugs/631_block_for_loop_variable_checks.volt`.
- Sabit gölgesi (`const_shadow_tests.rs`): (a) 0.

## Sınırlar

- **Genişliği değişen seçim ve tip.** Genişliği yinelemeye göre değişen
  aralık ve parça seçimi E2008, döngü değişkenini okuyan tip E2021 alır
  (§5); modül düzeyi `for`'da derlenirler. Üreticinin yineleme başına
  yerel bildirmesi bu sınırı kaldırır; bu ADR'nin kapsamı değildir.
- **Denetim bütçesi.** İç içe döngülerin çarpımı 65 535'i aşınca iç döngü
  değersiz denetlenir (§6): o döngünün değişkeniyle kurulan ifade
  0.1.15'teki gibi tanı almaz. `tests/real_bugs/152`'de iç döngünün
  literal aritmetiği bugünkü taramayla denetlenir; not iki biçimi birlikte
  taşır ("in the iteration k = 40" ve dış döngülerin katlanmış notu).
- **Sabit tablosu** yineleme başına değer taşımaz (§7).
- **Literal aritmetiğinin taraması.** Değersiz denetlenen iç içe
  döngülerde literal aritmetiğinin taraması değişkenlerin her
  birleşimini dener; üç iç içe 4096'lık döngü `x >> (i - j - k)` ile
  main'de de dalda da dakikalarca sürer. Bu ADR'nin değişikliği değildir.

## Reddedilenler

- **Blok içi `for`'u ayrıştırıcıda açmak (modül düzeyi gibi).** Her
  yineleme kopyası kendi `Span.ctx`'ini ve tip tablosu girdisini alırdı;
  ama üretici blok gövdesini tek tip tablosundan ve tek yerel kümesiyle
  yazar: açılmış kopyaların tipleri üreticiye taşınamaz. Değişiklik
  üreticiye ve LSP'ye uzanırdı.
- **Değişkene aralık tipi vermek (`[s, e)` aralığından genişlik).** Bir
  değerin tanısını vermez: `i - 1`'in negatif olduğu yineleme aralıktan
  çıkar, ama hangi tanının hangi değerde olduğu ve E2006'nın sınırı değere
  bağlıdır.
- **Tablonun anahtarına yinelemeyi eklemek.** ADR-0171'in ikinci PR'ının
  konusudur; tablonun okuyucusu (üretici) yinelemeyi henüz bilmez.
- **Bütçeyi aşan iç içe döngüyü reddetmek (E2027).** Üretici bu döngüleri
  bugün açar; ret, derlenen tasarımları kırardı ve yeni bir sınır olurdu.
