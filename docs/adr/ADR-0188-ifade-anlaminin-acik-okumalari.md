# ADR-0188: İfade Anlamının Açık Okumaları (#122) — v0.2.0 İçin Esnek İşlenen, İşaretsiz Çıkarma, Dönüşüm, Sıralama ve Bölme Kuralları

> Statü: Kabul edildi — 2026-12-20 (bakımcı kararı)
> İlgili: ADR-0108 ("Spesifikasyon belirsizlikleri" tablosunun açık satırları burada karara bağlanır; A8 satırının "Kabul eder" gözlemi bugün geçerli değil, K4 A8'i kabul olarak karara bağlar), ADR-0025 (esnek aralık: K1 işlenenin kesişime kesilmesini kaldırır), ADR-0112 (W2015: K1 ile v0.2.0'da kalkar), ADR-0116 (W2016: K1 ile v0.2.0'da kalkar), ADR-0187 (aynı karar oturumu: `if`/`match` kolunun Trit çarpımı), ADR-0197 (literal ağacının değeri ve sığmayan ağaçta E2010, #793), ADR-0198 (K1'in ilkesi `if` ve `match` ifadesinin değerine de uygulanır, v0.2.0), ADR-0199 (K1'in kuralı `& | ^`'nin işlenenine de uygulanır, v0.2.0), ADR-0200 (K1'in geçiş uyarısının eksik yarısı: büyüyen toplam, #824)
> Düzeltme: "Uygulama" 1'deki "yeni bir uyarı gerekmez" cümlesi eksikti: W2015 ve W2016, sonucu geniş işlenenden büyüyecek `+ - *`'yı (`a + b + c + d`, #824) göstermiyordu; ADR-0200 W2016'nın kapsamına ekler (2026-12-31, karar metni değişmedi)
> Issue: #122 (ifade satırları); bağlı: #150, #266 (K1), #464 (K4b)
> Tarih: 2026-12-20 (karar oturumu); bakımcının kararı 2026-12-20: bütün öneriler (K1 (a) ve K1b-i, K2 (a), K3 (a), K4 (a) ve K4b (a), K5 (b), K6 (b), K7 (a), K8 (a) + (b), K9 (a), K10 (b))
> Etkilenen: `crates/volt-hir/src/typeck/` (esnek aralık, `arith_cut.rs` ve W2015/W2016'nın kaldırılması, `cast.rs`, karşılaştırma ve sıralama kuralları, sabit sıfır bölen), `crates/volt-sv-emit/src/expr.rs` (esnek işlenenin genişliği), `crates/volt-difftest/src/{model,gen,reject,regress}.rs`, `crates/volt-diagnostics` (E2023'ün açıklaması), `tests/ui/{pass,fail}`, `tests/real_bugs/`, `book/src/limitations.md`, `CHANGELOG.md`, ADR-0025, ADR-0112 ve ADR-0116'nın Statü satırları (K1'i uygulayan PR'da); spec yaması bakımcıya ayrı verilir

## Özet

Fark testinin referans modeli (ADR-0108) ifade anlamını spec'ten
yazarken spec'in sessiz ya da belirsiz kaldığı yerlerde bir okuma seçti;
#122 bu okumaları bakımcının kararına topladı. Bu ADR her açık madde
için bugünkü davranışı ölçer, seçenekleri ve etkilerini yazar. Bakımcı
2026-12-20'de her maddede aşağıda "Karar" diye işaretli seçeneği seçti;
seçilmeyen seçenekler maddelerin "Seçenekler" kısmında kalır. Kural
v0.2.0'da uygulanır ("Uygulama"). Kod ve spec bu ADR'nin PR'ında
değişmez.

Sorular (her biri bir karar; ayrıntı ve karar aşağıda):

1. **K1 (A1, #150, #266):** Esnek bir işlenen işlemden önce kesişime mi
   kesilsin (bugün), doğal genişliğinde mi kalsın (2026-11-12'de
   seçilen yön)? Bölümün tipi ne olsun?
2. **K2 (A3):** `u8 - u8` negatif sonuçta doğal genişlikte (9 bit) sarar
   diye mi yazılsın, yoksa bir tanı mı alsın?
3. **K3 (A7):** `iN as iM` (M < N) W2010 ile geçerli mi (bugün), E2009
   mi?
4. **K4 (A8, #464):** `iN as bits<N>` geçerli mi (bugün E2009)? Özdeş
   dönüşümler (`t as Trit`, `b as bool`, `x as bits<N>`) yazılsın mı?
5. **K5:** İşaretleri farklı iki yanın karşılaştırması E2003 mü (bugün),
   E2002 mi?
6. **K6:** `bool` ve `bits<N>` üzerinde `<`, `<=`, `>`, `>=` geçerli mi
   (bugün), E2003 mü?
7. **K7 (A16):** Trit'in sıralaması değer sırası mı (bugün, -1 < 0 < +1),
   E2003 mü?
8. **K8:** Çalışma zamanında sıfıra bölmenin değeri nedir; sabit 0 bölen
   hata mı?
9. **K9 (A13):** İşaretli `/` sıfıra doğru, `%` bölünenin işaretinde mi
   (bugün)?
10. **K10:** `iN::MIN / -1` N bitte sarar, geniş hedefe itilince sarmaz
    diye mi yazılsın (bugün)?

## Kapanmış maddeler

#122'nin ifade satırlarından şunlar sonraki bir ADR ya da spec
değişikliğiyle kapandı; burada karara sunulmaz:

- A12 (W2013, işaretli `>>`): ADR-0120; type-inference.md §3.3 "Genişlik kadar ya da daha fazla kaydırma".
- `MAX_WIDTH` tanımı: const-eval.md §7 (`MAX_WIDTH = 65_535`; #418, #425).
- Kaydırma miktarının tipi (işaretli, `bits<N>`, `bool`, Trit): ADR-0149; type-inference.md §3.3 "Kaydırma miktarı işaretsiz olmalı".
- İşaretli indeks ve parça seçimi başlangıcı: ADR-0147; type-inference.md §3.5 (bool, enum, `bits<N>` ve dizi indeksi #481'de ayrı karar).
- Soneksiz literalin dönüşümü (A14 dahil): ADR-0115; type-inference.md §3.6 (`IntLit` kolu, `check_literal_cast`).
- Generic parametrenin kök öğeyi gölgelemesi: ADR-0081 eki (#142, W1002); name-resolution.md §5, §6.
- A15 (Trit × iN'nin taşması): ADR-0145 Karar 8, ADR-0177; type-inference.md §3.3 "Trit × iN'nin değeri". `t * x`'in tipinin i(N+1) olup olmaması ADR-0187'nin K4 seçeneğidir.

#122'nin ifade dışı satırları (ad çözümü, CDC kodları, kaçış kuralları,
tipli SV ara temsili, `delay<K>`) bu ADR'nin konusu değildir; durumları
"İfade dışı satırlar" bölümündedir.

## Ölçüm yöntemi

- İkili: main 5b7df3c (`volt 0.1.22 (5b7df3c)`), debug.
- En küçük örnekler: her madde için ayrı bir `.volt` dosyası; `volt
  check` ve `volt build --single-file` çıktısı aşağıda alıntılanır.
- Verilator 5.054 (Docker, `volt test`, tek koşu): K1 dışındaki değer
  sorularının (K2, K7, K8, K9, K10) değerleri.
- Derlem: examples (44), templates (8), kitabın Volt blokları (33),
  tests/ui (689), tests/real_bugs (102), tests/fixtures (256),
  tests/suggestions (60), tests/quickfix (8), demo (2): 1202 dosyada
  `volt check --format json` ve `volt build --single-file`; tanı kodları
  sayıldı. Tip bilgisi gereken sayımlar (sıralama, işaretsiz çıkarma)
  kaynak taramasıyla yapıldı ve öyle işaretlendi.

## Kararlar

### K1 — Esnek işlenen (A1; #150, #266)

**Soru.** ADR-0025'e göre `+ - * / %` iki işlenenin genişlik
aralıklarının kesişiminde buluşur. Doğal genişliği (aralığın üst ucu)
kesişimden geniş olan esnek işlenen bugün işlemden önce kesilir.

**Bugün (ölçüm).**

```volt
// a, b, c, d : u8; o : u9
o = a * b / c + d
// W2015: this operand of '/' is cut to 8 bits before the division (its natural width is 16)
// SV: assign o = 9'(a) * 9'(b) / 9'(c) + 9'(d);
// a, b : i32
p = a * b - a == -1048576
// W2016: this operand of '-' is cut to 33 bits before the operation (its natural width is 64)
// SV: assign p = 33'(a) * 33'(b) - 33'(a) == -33'sd1048576;
```

İkincisinde a = b = 2^20 için doğru değer `false`, Verilator `true`
verir (#266, 5.052). Birincisinde SV çarpımı ve bölmeyi 9 bitte yapar;
iki ADR-0025 okuması da 0 der, SV 256 verir (#150).

**Yön kararı var.** Bakımcı 2026-11-12'de (#266 "Plan") v0.2.0 için
doğal genişliği seçti; W2015 (v0.1.1, ADR-0112) ve W2016 (v0.1.2,
ADR-0116) değeri değişecek yerleri gösteren geçiş uyarılarıdır (ADR-0119
İ3 geriye dönük). Bu karar kuralın metnini ister.

**Seçenekler.**

- **(a) Doğal genişlik (yön kararı).** Esnek işlenen işleme doğal
  genişliğinde girer; dar işlenen ADR-0041'in aynı işaretli
  genişletmesiyle o genişliğe çıkar. Sonuç aralığının alt ucu bugünkü
  gibi kesişimden, üst ucu işlenenlerin doğal genişliğinden gelir:
  `+ -` için `[k + 1, W + 1]`, `*` için `[2k, 2W]`, `/ %` için `[k, W]`
  (k kesişimin üst ucu, W iki doğal genişliğin büyüğü). Somut hedefe
  yazılan sonuç ADR-0041 ile itilir ya da hedefin genişliğinde okunur.
  `+ - *`'da sonucun alt k biti işlenenlerin alt k bitinden gelir: dar
  hedefe yazılan değer değişmez; değişen, sonucun tamamını okuyan
  bağlamdır (karşılaştırma, bölme, sağa kaydırma, geniş hedef).
- **(b) Kesişim kalır, uyarılar kalıcı olur.** W2015 ve W2016 geçici
  olmaktan çıkar. Kesme kuralın parçası olur.
- **(c) Bölmede esnek işlenen hata** (#150 (c)): `(a * b) as u16 / c`
  gibi açık genişlik istenir. `+ - *` (a) ya da (b) ile ayrıca karara
  bağlanır.

**Alt soru K1b — bölümün tipi.** #150'nin (b) seçeneği "bölüm sonra
tipine iner" der; bu cümle iki okumaya açık:

- **(K1b-i) Bölüm de esnektir** (`[k, W]`, yukarıdaki kural): örnekte
  `a * b / c` u8..u16, `+ d` u9..u17; u9'a yazılınca a = b = 16, c = 1,
  d = 0 için 256. Kesin aritmetik: sonuç yalnız hedefe yazılırken
  kesilir. Sabit değerlendirmenin bugünkü anlamıyla aynıdır (ADR-0167,
  "kesin aritmetik").
- **(K1b-ii) Bölüm kesişimin tipindedir** (u8): örnekte bölüm 256 → 0,
  sonuç 0. #150'nin tablosundaki iki okumanın değeri.

**Etkilenen girdiler (ölçüm).** Derlemde W2015 bir yerde
(`tests/ui/fail/245_division_operand_cut.volt:14`), W2016 bir yerde
(`tests/ui/fail/274_arith_operand_cut.volt:13`) çıkar; ikisi de bu
uyarıları sınayan test dosyasıdır. examples, templates, kitap,
tests/ui/pass ve real_bugs'ta hiçbiri yoktur: bugün derlenen
kullanıcıya dönük tasarımların hiçbirinin değeri K1(a) ile değişmez
(uyarıların kapsamına dayanarak; ADR-0116 "Sağlamlık"). Tipin üst
ucu değiştiği için tipsiz `let`'in teli genişleyebilir ve iki yanı farklı
doğal genişlikte kalan karşılaştırma E2031 alabilir; bunların derlemde
kaç yerde olduğu tip denetimini değiştirmeden ölçülemez (tahmin: az;
uygulama PR'ının derlem karşılaştırması, main ve dalın `volt check
--format json` ve `--emit=sva` çıktısı, çözer). W2016'nın tipsiz `let`
üzerinden sonradan bütünüyle okunan değeri (`let s = a * b - a; o = s >>
1`) yakalayıp yakalamadığı ölçülmedi (tahmin); aynı karşılaştırma bunu
da gösterir.

**Karar: (a), K1b-i** (bölüm de esnek). Yön kararını uygular; kural tek cümledir ("bir
değer hedefine yazılana dek kesilmez") ve sabit değerlendirmeyle aynı
değeri verir. K1b-ii bölmede yine bir ara kesme bırakır; #150'nin
konusu olan "işlenen bölmeden önce kesiliyor" sorununu bölümün
çıkışına taşır.

### K2 — İşaretsiz çıkarma (A3)

**Soru.** `u8 - u8` u9'dur (§3.3). Negatif sonucun anlamı yazılı değil.

**Bugün (ölçüm, Verilator 5.054, a = 0, b = 1).** `d : u9 = a - b` 511;
`e : u12 = a - b` 4095 (ADR-0041 itmesi, 12 bitte); `a - b == 511`
`true`. SV `9'(a) - 9'(b)`. Tanı yok.

**Seçenekler.**

- **(a) Yaz:** işaretsiz çıkarma doğal genişliğinde 2^(N+1) modüler
  sarar; geniş hedefe itilince hedefin genişliğinde. Değer değişmez.
- **(b) Tanı:** her işaretsiz çıkarmaya ya da sonucu negatif olabilecek
  olana bir W- ya da E-kodu. examples ve templates'te çıkarma içeren 35
  satır, 20 dosya var (kaynak taraması; işaretli ve sabit çıkarma
  dahil, tahmin: çoğu sayaç ve indeks); `cnt - 1` gibi sayaç deseni
  gürültü alır. Yeni bir kod 0.2.0 ister.

**Karar: (a).** Değer bugünkü ve SV'nin değeridir; sarma ADR-0025'in
"taşma bitinin atılması ... kullanıcının seçtiği hedef genişliğe bağlıdır"
ilkesinin aynısıdır.

### K3 — İşaretli daraltma (A7)

**Soru.** §3.6 `check_cast_legal` yalnız işaretsiz daraltmayı sayar;
harfiyen `iN as iM` (M < N) E2009'dur.

**Bugün (ölçüm).** `x : i16; y : i8 = x as i8` → W2010 ("16-bit → 8-bit
narrowing, upper bits are truncated"), SV `$signed(x[7:0])`. Derleyici
işaretli ve işaretsiz daraltmayı aynı kolda kabul eder
(`crates/volt-hir/src/typeck/cast.rs:101-111`).

**Etkilenen girdiler (ölçüm).** Derlemdeki 22 W2010'un hepsi işaretsiz
daraltma ya da literal kesmesidir; işaretli daraltma 0 dosyada.

**Seçenekler.** (a) §3.6'ya işaretli kolu yaz (W2010, alt M biti tutar);
(b) E2009 (bugün kabul edilen girdiyi reddeder; derlemde 0 dosya).

**Karar: (a).** İki işaret aynı kuralı izler; uN'deki gibi niyet
`as` ile açıktır ve W2010 kesmeyi gösterir.

### K4 — `iN as bits<N>` (A8) ve özdeş dönüşümler (#464)

**Soru.** §3.6 `bits<N> ↔ sayısal, aynı genişlikte` yorumunun altında
üç kol listeler: `bits → uN`, `uN → bits`, `bits → iN`. `iN → bits<N>`
yoktur.

**Bugün (ölçüm).** `x : i8; y : bits<8> = x as bits<8>` → **E2009**
("cast 'i8' → 'bits<8>' is invalid"); esnek `(a + b) as bits<9>` de
E2009. ADR-0108 tablosunun A8 satırındaki "Kabul eder" gözlemi bugün
geçerli değil. Fark testinin modeli bu dönüşümü geçerli sayar (A8
etiketi), ama üreteç `bits<N>`'e yalnız işaretsizi çevirir
(`crates/volt-difftest/src/gen.rs:539`): iki taraf hiç
karşılaşmaz. Derlemde bu dönüşümü yazan dosya yok (E2009'ların hiçbiri
bu biçim değil).

**Seçenekler.** (a) §3.6'ya `(SInt { a }, Bits { b }) if a == b` kolunu
yaz ve derleyici kabul etsin (bit deseni, ikiye tümleyen; yeni kabul
edilen girdi, 0.2.0); (b) E2009 kalsın, spec bugün de bunu söyler;
modelin A8 okuması E2009'a döner.

**K4b — özdeş dönüşümler (#464).** `t as Trit`, `b as bool`, `x as
bits<8>` bugün tanısız kabul edilir (derleyici `src == dst`'de erken
döner, `cast.rs:88`); §3.6'da kol yoktur, `(_, Trit) => false` `t as
Trit`'i harfiyen reddeder. Seçenekler: (a) özdeş kolu yaz (derleyici
doğru); (b) E2009 (kabul edileni reddeder).

**Karar: K4 (a), K4b (a).** §3.6'nın kendi yorumu `↔` der: eksik kol
bir yazım boşluğudur. Değer bit desenidir, belirsizlik yoktur; `(x as
u8) as bits<8>` dolambacı kalkar. Özdeş dönüşüm değeri değiştirmez.

### K5 — Karşılaştırmada işaret farkının kodu

**Soru.** Aritmetikte işaret farkı E2002'dir; karşılaştırmada spec kod
adlandırmaz (`unify_for_comparison`: "aynı tip olmalı").

**Bugün (ölçüm).** `a : u8, b : i8`: `a < b` ve `a == b` → E2003
("comparison operands must have the same type: 'u8' and 'i8'"); `a & b`
ve `a + b` → E2002 ("cannot mix signed and unsigned"). #122'nin
yazıldığı gün bit işlemi de E2003 alıyordu; bugün E2002 alır, yalnız
karşılaştırma ayrı kalır. Derlemde işaretleri farklı karşılaştırma 0
yerde (ölçüm). Fark testinin modeli bu durumda kod beklemez
(`model.rs:631`, `Reject::Invalid("?")`).

**Seçenekler.** (a) E2003'ü yaz; (b) işaret dışında aynı olan iki
tamsayı yanın karşılaştırması E2002 (aynı bulgu, aynı kod, aynı yardım
"as ile açık dönüşüm"); başka tip farkı E2003 kalır.

**Karar: (b), E2002.** Bir bulgu tek kod alır (ADR-0075); kullanıcı aynı
düzeltmeyi aynı kodla görür. Tanı kodunun değişmesi reddedilen girdiyi
değiştirmez; derlemde etkilenen test yok.

### K6 — `bool` ve `bits<N>` sıralaması

**Soru.** §3.3 karşılaştırmada yalnız "aynı tip" ister.

**Bugün (ölçüm).** `a, b : bool; a < b` ve `x, y : bits<8>; x <= y`
tanısız kabul edilir; SV `a < b`, `x <= y` (işaretsiz). `bits<8>` ile
literalin karşılaştırması ise E2003'tür ("'bits<8>' and 'integer
literal'"). Enum ve struct sıralaması E2003'tür ("enum 'State' values
cannot be ordered with '<'").

**Etkilenen girdiler (kaynak taraması, tahmin).** `bool`, `bits<N>` ya da
Trit bildirilen adların sıralama karşılaştırması derlemde `bool` ve
`bits<N>` için 0 yerde. Tarama parça seçiminin sonucunu (`x[7:4] <
y[7:4]`, `bits<4>`) ve bileşik ifadeyi görmez; tip denetiminde sayan bir
ölçüm uygulama PR'ında yapılır.

**Seçenekler.** (a) İzin ver ve yaz: `bool` false < true, `bits<N>`
işaretsiz desen sırası; (b) E2003: sıralama yalnız sayısal tiplerde
(uN, iN, Trit); yardım `as uN` ile karşılaştırmayı gösterir (`bool as u1`,
`bits<N> as uN`, §3.6'da var).

**Karar: (b).** `bits<N>` sayı değildir: aritmetiği E2004'tür, literalle
karşılaştırması bugün de E2003'tür; sıralama bir sayı okumasıdır ve enum
sıralaması gibi açık dönüşüm ister. Bugün kabul edilen girdiyi reddeder
(0.2.0, ADR-0100); görünür bir hatadır, değer sessizce değişmez.

### K7 — Trit sıralaması (A16)

**Bugün (ölçüm, Verilator 5.054).** `t, u : Trit; t < u` tanısız; t = -1,
u = +1 için `true`. SV `t < u`, Trit işaretli iki bittir (ADR-0062):
değer sırası.

**Etkilenen girdiler.** Kaynak taramasında iki dosya Trit'i sıralar:
`tests/ui/pass/165_prev_helper_types.volt:122` ve
`tests/real_bugs/413_prev_width_and_sign.volt:61` (ikisi de `prev(t) <
t`).

**Seçenekler.** (a) Değer sırası (-1 < 0 < +1) yaz; (b) E2003 (iki test
dosyası değişir).

**Karar: (a).** Trit'in değer kümesi sıralıdır (ADR-0003); bit deseninin
SV'deki işaretli karşılaştırması değer sırasını verir. K6'dan farkı:
Trit bir sayıdır.

### K8 — Çalışma zamanında sıfıra bölme

**Bugün (ölçüm).** `q = a / b`, `r = a % b` (b = 0) ve `z = a / 0`,
`m = a % (2 - 2)` (a sinyal) tanısız kabul edilir; SV `a / b`, `a /
8'd0`, `a % 8'd0`. IEEE 1800-2017 §11.4.2'ye göre değer x'tir;
Verilator 5.054 üçünde de 0 verdi (a = 200). Literal aritmetiğinde
sıfıra bölme E2023'tür (const-eval.md §4, §12). Derlemde sinyalin sabit
0'a bölümü 0 yerde (tek `/ 0` `tests/ui/fail/237`'de, literal, E2023).

**Seçenekler.**

- **(a) Yaz:** çalışma zamanında 0'a bölmenin ve 0'a göre kalanın değeri
  tanımsızdır (SV'de x); `volt test` (Verilator) 0 gösterir. Değer
  değişmez.
- **(b) Sabit 0 bölen hata:** değeri derleme zamanında 0 olan bölen
  (literal, sabit, literal aritmetiği; bölünen sinyal olsa da) E2023
  alır. Kabul edilen girdiyi reddeder (0.2.0); derlemde 0 dosya. E2023'ün
  açıklaması "sabit ifade" yerine "değeri bilinen bölen" der.
- **(c) Tanımlı değer:** örneğin bölüm hepsi 1, kalan bölünen
  (RISC-V'nin seçimi) ve SV'ye öyle indirilir. Her bölmeye bir seçici
  eklenir (donanım maliyeti); `volt test`'in değeri değişir (0 → hepsi
  1): ADR-0119 İ3 ve geçiş uyarısı gerekir.

**Karar: (a) ve (b).** Sinyalin sabit 0'a bölümü her zaman bir
yanlıştır ve derleyici onu görür; değişken bölende değer SV'nin x'idir
ve bunu söylemek kuralı SV'ye yakın tutar (ADR-0119, "SystemVerilog'daki
karşılığından ancak bir gerekçeyle uzaklaşır"). (c) ayrı bir karar
olarak kalır: `volt test` ile `volt verify`'ın 0'a bölmede aynı değeri
verip vermediği ölçülmedi (tahmin: biçimsel araç SMT-LIB'in tanımlı
değerini kullanır ve Verilator'un 0'ından ayrılabilir); bir `volt
verify` koşusu bunu çözer. Ayrılıyorsa (c) yeniden düşünülmelidir.

### K9 — İşaretli `/` ve `%`'nin yönü (A13)

**Bugün (ölçüm, Verilator 5.054).** `sa = -7, sb = 2`: `sa / sb` = -3,
`sa % sb` = -1. SV `a / b`, işaretli. const-eval.md §4 derleme anında
`checked_div`/`checked_rem` ile aynı değeri verir.

**Seçenekler.** (a) Yaz: bölüm sıfıra doğru kesilir, kalan bölünenin
işaretini alır (SV ve sabit değerlendirme); (b) başka bir kural (taban
yönü): her işaretli bölmeye düzeltme devresi, değer değişir, İ3.

**Karar: (a).** Üç kaynak (SV, sabit değerlendirme, derleyici) aynı
değeri verir; değişen bir şey yok.

### K10 — `iN::MIN / -1`

**Bugün (ölçüm, Verilator 5.054, sa = -128, sb = -1).** `sq8 : i8 = sa /
sb` -128 (desen 0x80); `sq12 : i12 = sa / sb` +128 (SV `12'(a) /
12'(b)`, ADR-0041 itmesi). `sa % sb` 0.

Spec bunun yarısını zaten söyler: §5'in itme notu `+ - * / %`'yi sayar,
geniş hedefe yazılan bölme hedefin genişliğinde hesaplanır (+128). N
bitte taşan bölümün değeri yazılı değildir.

**Seçenekler.** (a) Her yerde N bitte sarar (iN::MIN): geniş hedefe
yazılan bölme itilmez, yalıtılır; geniş hedefteki değer değişir (+128 →
-128), İ3; (b) yaz: işlenen konumunda ve N bitlik hedefte iN::MIN'e
sarar, en üstte geniş hedefe itilince hedefin genişliğinde hesaplanır ve
sarmaz (ADR-0145 Karar 8'in Trit çarpımı için yazdığı yapının aynısı);
(c) bir W-kodu (değer bilinmez; her işaretli bölmede çıkar: gürültü).

**Karar: (b).** Değer değişmez; kural Trit çarpımının kuralıyla aynı
biçimdedir (taşma yalnız işlenen konumunda); matematiksel değeri isteyen
`(a as i(N+1)) / b` yazar.

## Karar

Bakımcının kararı, 2026-12-20: her maddede aşağıdaki seçenek. v0.2.0
yayımlanana dek yürürlükteki kural spec ve ADR-0025, ADR-0112,
ADR-0116'dır.

| Karar | Seçilen | Değer değişir mi | Reddedilen girdi | İ3 geçiş uyarısı |
|---|---|---|---|---|
| K1 | (a) doğal genişlik, K1b-i esnek bölüm | evet, W2015/W2016 yerlerinde | olabilir (E2031) | var: W2015, W2016 (0.1.1, 0.1.2) |
| K2 | (a) yaz | hayır | yok | gerekmez |
| K3 | (a) yaz | hayır | yok | gerekmez |
| K4, K4b | (a) kabul et, (a) yaz | hayır | yok (yeni kabul) | gerekmez |
| K5 | (b) E2002 | hayır | aynı girdi, başka kod | gerekmez |
| K6 | (b) E2003 | hayır | evet (derlemde 0, tahmin) | gerekmez (görünür hata) |
| K7 | (a) değer sırası | hayır | yok | gerekmez |
| K8 | (a) + (b) | hayır | evet (sabit 0 bölen; derlemde 0) | gerekmez |
| K9 | (a) yaz | hayır | yok | gerekmez |
| K10 | (b) yaz | hayır | yok | gerekmez |

Seçilen kararlarla tek değer değişikliği K1'dir ve geçiş uyarıları
v0.1.1/v0.1.2'den beri yayımlanmaktadır. Spec'in bugün yazdığı bir
değeri değiştiren başka karar yoktur. K1 ADR-0025'in kesişim kuralını
değiştirir. ADR-0025, ADR-0112 ve ADR-0116'nın Statü satırları bu PR'da
değişmez; K1'i uygulayan PR değiştirir ("Uygulama", 1. PR).

Bugün derlenen kodu reddeden ya da tanı kodunu değiştiren kararlar
(K5, K6, K8 (b)) ve değeri değiştiren K1, uygulandıkları PR'da
CHANGELOG'a "**Davranış değişikliği.**" maddesi ve sürüm notunun
"Behavior changes" bölümüne birer satır ister (ADR-0100). K4 (a) önce
reddedilen bir girdiyi kabul eder; CHANGELOG'da yeni özellik olarak
yazılır.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz.
2. **Çıkarım (İ2):** K1 esnek tipin üst ucunu değiştirir; çıkarım yine tek
   cevaplıdır. K6 bir tip kuralı ekler (sıralama yalnız sayısalda).
3. **Anlam değişikliği (İ3):** K1, ADR-0025'in anlamını değiştirir. Dört
   koşul: (1) yanlış okuma #150, #266 ve fark testinin kör noktasıyla
   (ADR-0116 "Fark testi bunu neden görmedi") gösterildi; (2) güvenli
   yön: kesme kalkar; (3) maliyet: işlem doğal genişlikte yapılır, devre
   genişleyebilir (`a * b - a` i32'de 33 yerine 65 bit); uygulama PR'ı
   bunu CHANGELOG'da ve W2016'nın son metninde söyler; (4) geçiş
   uyarıları yayımlandı. Öteki seçilen seçenekler var olan bir anlamı
   değiştirmez.
4. **Niyet tahmini (İ4):** uygulanmaz.

## Uygulama

Hepsi v0.2.0'da. Spec önce: bakımcı yamayı uygular (`docs/spec/`
bakımcının). Bu ADR'nin ve ADR-0187'nin kararları tek bir yamadadır,
notlar klasöründe: `v020/karar/patches/v020-ifade-kararlari.patch`.
Bu ADR'nin payı:

- type-inference.md §3.3: esnek aralık ve işlenenin doğal genişliği
  (K1, K1b-i); işaretsiz çıkarmanın sarması (K2), işaretli bölmenin
  yönü (K9), `iN::MIN / -1` (K10); çalışma zamanında sıfıra bölme ve
  sabit 0 bölen E2023 (K8); karşılaştırmada işaret farkı E2002 (K5),
  sıralamanın tipleri (K6), Trit sırası (K7),
- type-inference.md §3.6: işaretli daraltma kolu (K3), `iN → bits<N>`
  kolu (K4), özdeş dönüşüm (K4b),
- const-eval.md §12: sabit 0 bölenli çalışma zamanı bölmesinin test
  vektörü (K8).

Kod, üç PR. Sıra: spec yaması, sonra 1; 2 ve 3 birbirinden ve 1'den
bağımsızdır, herhangi bir sırada gelebilir.

1. **K1 (v0.2.0, değer değiştirir).** Tip denetiminde esnek aralığın üst
   ucu, üreticide işlenenin genişliği; W2015 ve W2016 ve `arith_cut.rs`
   kalkar (ADR-0112, ADR-0116 "geçici"). K1'in İ3 geçiş uyarıları
   yayındadır: W2015 v0.1.1'den, W2016 v0.1.2'den beri; yeni bir uyarı
   gerekmez. `tests/ui/fail/245_*` ve `274_*` uyarı kalkınca beklenen
   kodlarını kaybeder: test silinmez (AGENTS.md), yeni kurala göre
   düzeltilir ve nedeni commit gövdesine yazılır; yanlarına elle
   hesaplanmış değerli Verilator testleri gelir (#150: 256, #266:
   `false`). #150 ve #266 sessiz yanlış ise (`silent-wrong?` sınıflaması
   bakımcının) en küçük biçimleri `tests/real_bugs/`'a girer (ADR-0117).
   Fark testi: model A1'i yeni kurala göre yazar (bugün `n = c + 1`'e
   keser, ADR-0116), `VOLT_DIFFTEST_DIV_OPERANDS` varsayılan açılır
   (ADR-0108 "Ek: `/` ve `%`"), `DIV_CUT` işareti kalkar, doğal genişliği
   64'ü aşan ara değer (`MAX_INT`) üretilir ya da bunun sınırı yazılır.
   Derlem karşılaştırması (main ve dal, `volt check --format json`,
   `--emit=sva`) değişen her dosyayı PR'da listeler. CHANGELOG'da
   "**Davranış değişikliği.**" (W2015/W2016'nın gösterdiği yerlerde değer
   değişir; tipsiz `let`'in teli genişleyebilir). Bu PR, ADR-0025'in
   Statü'sünü "Kısmen yerini aldı: ADR-0188" yapar (kesişim kuralı);
   ADR-0112 ve ADR-0116'nın Statü'sünü, uyarılarını kaldırdığı için
   "Kısmen yerini aldı: ADR-0188" ya da ADR'nin bütünü yalnız uyarıysa
   "Yerini aldı: ADR-0188" yapar; bu ADR'ye `> Önceki karar:`
   satırlarını ekler (kontrol 11).
2. **K5, K6, K8 (b), K4 (a) (v0.2.0, bugün derlenen kodu reddeder ya da
   tanı kodunu değiştirir).** Tip denetiminin kuralları ve tanı kodları;
   fark testinin ret tablosuna satırlar (`reject.rs`: `bool` ve `bits<N>`
   sıralaması E2003, işaret farklı karşılaştırma E2002, sabit 0 bölen
   E2023); `tests/ui/fail/` her biri için, `tests/ui/pass/` K4 için;
   yardım satırlarının makine önerileri gidiş-dönüşlü (ADR-0099).
   E2023'ün `volt explain` metni (en/tr). Seeded-bug derlemi: K6 ve
   K8 (b) bir güvenlik özelliğini korumaz, mutasyon türü gerekmez
   (ADR-0113 bunu yalnız güvenlik denetimleri için ister). CHANGELOG'da
   üç "**Davranış değişikliği.**" maddesi: K5 (işaretleri farklı
   karşılaştırma E2003 yerine E2002), K6 (`bool`/`bits<N>` sıralaması
   E2003; düzeltme `as uN`), K8 (b) (değeri bilinen 0 bölen E2023;
   düzeltme bölenin denetimi). K4 (a) yeni kabul edilen bir dönüşümdür.
3. **K2, K3, K4b, K7, K9, K10 (v0.2.0; kural yazılır, davranış aynı).**
   Fark testinin modeli: A3, A7, A13, A16 etiketleri A12 ve A15 gibi
   kural olur ve raporda kalır (açıklamaları kuralı söyler); A8 etiketi
   K4'e göre güncellenir; `t as Trit` (#458) ve `bool`/`bits<N>` özdeş
   dönüşümleri üretilebilir olur. ADR-0108'in metni değişmez; başlığının
   İlgili satırı bu ADR'yi anar (bu PR'da).

#150, #266 ve #464 kendi PR'larıyla kapanır; #122 bu ADR'nin ve
ADR-0187'nin kabulüyle (2026-12-20) ifade satırlarını kapatır, ifade dışı
satırları ayrı issue'lara taşınmalıdır (aşağıda).

## İfade dışı satırlar

#122'nin yorumlarına eklenen ve ifade anlamı olmayan satırlar bu ADR'ye
girmez. 2026-12-20 durumları:

- Ayrıştırıcının açtığı sabit konumunda tanımsız ad (E2021/E2008 ya da
  E1001): açık; ADR-0042 eki (#139).
- Kullanıcının `struct port Handshake`'i yerleşiği birim genelinde
  kapatır: açık; #141.
- Birim başına tek kök kapsam (iki dosyada aynı ad E1003): açık, ADR-0042
  §4 "Bilinen sınır".
- İki saat alanından yazılan register (spec E3011, derleyici E4001):
  açık; #341, #351, #225.
- `on` bloğunda yabancı alanın okunması (E3001/E3012): koşul ve muhafız
  E3012 olarak spec'te (domain-inference.md K7 sonrası paragraf); örnek ve
  `volt explain E3012` çelişkili, #225.
- Kaçış kuralları (#293): kurallar ADR-0118'de; işaretin sözdizimi ve
  uygulaması açık (#293'ün kilometre taşı v0.3.0).
- Tipli SV ara temsili (#337): kapandı; ADR-0136, ADR-0171 Karar 1,
  ADR-0186.
- `delay<K>`'nın anlamı: açık; ADR-0127 "v0.2.0 için açık soru".

## Sınırlar

- K6'nın ve K2'nin derlem sayımları kaynak taramasıdır, tip bilgisi
  kullanmaz (tahmin olarak işaretli).
- K1'in tip değişikliğinin (tipsiz `let` teli, E2031) derlem etkisi
  ölçülmedi; uygulama PR'ının ilk işi budur.
- K8'de `volt verify`'ın değeri ölçülmedi (tahmin).
- Kullanıcı tasarımlarının (derlem dışı) etkisi bilinmiyor; K1 için
  W2015/W2016 bunu kullanıcının kendi derlemesinde gösterir.
