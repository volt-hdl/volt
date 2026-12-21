# ADR-0192: Trit Çarpımı Kolu v0.2.0'da Hedefe İtilecek — Geçiş Uyarısı W2017 (#746)

> Statü: Önerildi — geçici: ADR-0187 K2'yi uygulayan PR'da (v0.2.0) kalkar
> İlgili: ADR-0187 ("Uygulama" 1. adımı: K2'nin geçiş uyarısı), ADR-0119 (İ3: anlamı değişecek yerleri gösteren geçiş uyarısı son hanede çıkabilir; W2015, W2016'dan sonra üçüncüsü), ADR-0177 (bugünkü kural K1: Karar 2, koldaki Trit çarpımı kendi iN'inde sarar)
> Issue: #746 (v0.1.24); kural #668
> Tarih: 2026-12-21
> Etkilenen: `crates/volt-hir/src/typeck/trit_arm.rs` (YENİ: `warn_trit_arm`), `crates/volt-hir/src/typeck/{check,mod}.rs`, `crates/volt-diagnostics/src/{code.rs,messages/en.rs,messages/tr.rs,explain/en.rs,explain/tr.rs}` (W2017), `crates/volt-diagnostics/tests/explain_tests.rs` (kod sayısı), `crates/volt-driver/tests/trit_arm_warning_tests.rs` (YENİ), `crates/volt-hir/tests/ui_semantic_tests.rs`, `tests/suggestions/w2017_trit_arm.volt` (YENİ), `tests/ui/fail/746_trit_arm_push_warning.volt` (YENİ), `tests/ui/pass/746_trit_arm_explicit_width.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`

## Özet

ADR-0187 (K2) v0.2.0'dan başlayarak geniş bir hedefe yazılan `if` ya da
`match` ifadesinin kolu olan Trit çarpımını hedefe iter. Bugün (ADR-0177
Karar 2, ADR-0145 Karar 8) o çarpım kendi iN'inde sarar. İki kural tek bir
köşede ayrılır: Trit -1 ve öteki işlenen iN::MIN. ADR-0119 İ3'e göre
anlam, değeri değişecek her yeri gösteren bir uyarı önceki bir 0.1.x
sürümünde çıktıktan sonra değişir. Bu ADR o uyarıyı tanımlar: **W2017**,
v0.1.24. Kural, girdi ve üretilen SystemVerilog değişmez.

## Karar

### 1. Kural

Tip denetimi `check` kipinde (beklenen tip bir hedeften gelir) bir `if`
ya da `match` ifadesinin kolunu denetledikten sonra, kol şu dört şartın
dördünü birden sağlıyorsa kolun konumunda W2017 verir:

1. Beklenen tip işaretli somut bir iM'dir.
2. Kol en üstte bir `Trit × iN` çarpımıdır: `*`'nın bir işleneni Trit,
   öteki Trit değildir; çarpımın tipi işaretli tam sayıdır
   (type-inference.md §3.3; `t * u` Trit'tir, kol değildir).
3. Çarpımın genişliği hedeften dardır: N < M. Hedef genişliğinde
   tiplenen çarpım (`t * x`, x : i12, hedef i12) bugün de itilir.
4. Köşe derleme zamanında bilinen bir değerle dışlanmaz: Trit işlenenin
   değeri biliniyorsa -1'dir, öteki işlenenin değeri biliniyorsa
   -2^(N-1)'dir. Bilinen değer, sabit değerlendiricinin verdiği değerdir
   (`const`, generic parametre (tip denetimi her monomorfu ayrı denetler),
   blok ya da modül düzeyi `for`'un yineleme değeri, literal).

Bu, ADR-0187'nin "değeri değişen" yerinin karşılığıdır: K2'nin PR'ı
`emit_arm_prec`'in Trit çarpımı dalını kaldırır; o dal tam bu kollarda
çarpımı yalıtır (`trit_product_int_side`, `isolate_if_dependent`: doğal
genişlik hedeften dar, aynı işaret). Dördüncü şart, dalın değiştireceği
SV'nin değerinin hiçbir girdide değişmediği kolları ayırır.

`check` kipinde denetlenen her `if`/`match` ifadesi bir hedefe yazılır:
atama, tipli `let`, register (`<=`), port ve fn argümanı bağlama, fn
gövdesinin son ifadesi, struct alanı ve dizi elemanı. Üretici bu
ifadelerin kollarını `emit_arm` ile yazar (ölçüm, aşağıda). Sentez
kipinin birleştirmesi (iki kolun ortak tipi, karşılaştırmanın iki yanı)
yalnız literal tipli ifadeyi `check` eder; Trit çarpımı orada kol olarak
denetlenmez. İşlenen, `as`'ın kaynağı ya da tipsiz `let` olan `if`
ifadesi hedefe yazılmaz: K2 onu değiştirmez, uyarı almaz.

`const` öğesi (`const C : i12 = if B { T * W } else { 0 }`) uyarı almaz:
sabit değerlendirici çarpımı tam değerle hesaplar, sarmaz; bugünkü değer
v0.2.0'ınkiyle aynıdır (ölçüm: `C` = 128).

### 2. İleti (ADR-0125: ne oldu, neden, ne yapabilirsin)

İngilizce, `t * w` (w : i8) bir i12 hedefe yazılan kolda:

```
warning[W2017]: this Trit product arm is computed in i8 and gives -128 when the Trit is -1 and the other operand is -128; from v0.2.0 it is computed at the 12 bits of the target and gives +128
  │     if sel { t * w } else { 0 }
  │              ^^^^^ an i8 product written to an i12 target
  = reason: an arm of an 'if' or 'match' expression is computed at the width of the target it is written to; today a Trit product arm is the one exception and keeps its own width, and v0.2.0 removes the exception (#668)
  = help: to keep today's value, convert the product: '(t * w) as i12'; to get the v0.2.0 value now, convert the other operand: 't * (w as i12)'
  = for more: volt explain W2017
```

- **Ne oldu** (ileti): bugünkü değer (-2^(N-1)) ve v0.2.0'ın değeri
  (+2^(N-1)), köşenin iki işlenen değeriyle.
- **Neden** (`reason:` satırı): kolun kuralı ve istisnanın v0.2.0'da
  kalktığı; kuralın issue'su #668. ADR numarası ve spec yolu yok
  (ADR-0099 §3).
- **Ne yapabilirsin** (help, ADR-0125 §2 (a)): iki yol, değeri koruyan
  önce. `(t * w) as i12`: `as`'ın işleneni olan çarpım kendi iN'inde
  sarar (ADR-0145 Karar 8) ve K2 bunu değiştirmez; bugünkü değer v0.2.0'da
  da aynıdır. `t * (w as i12)`: çarpım i12'dir, v0.2.0'ın değerini bugün
  verir. İkisinde de kol artık hedeften dar bir Trit çarpımı değildir;
  uyarı gider. İşlenen bir ad yolu ya da onun eksisi değilse help onu
  `…` ile yazar.
- **Makine önerisi:** birinci yol (`suffix_fix`: kol `(…) as iM` olur).
  Gidiş-dönüş fikstürü `tests/suggestions/w2017_trit_arm.volt`
  (ADR-0099); Verilator testi önerinin uygulanmış biçiminin köşede bugünkü
  değeri verdiğini gösterir.

Kısa açıklama: "Trit product arm will be computed at the target width" /
"Trit çarpımı kolu hedef genişliğinde hesaplanacak". `volt explain W2017`
iki dilde: köşe, ifade ile deyim biçiminin bugünkü farkı, iki yol ve
uyarı almayan kollar.

### 3. Kod

**W2017**, W2 ailesinin (tip ve genişlik uyarıları) sıradaki boş
numarası: W2016'dan sonra; `crates/volt-diagnostics`'te, `docs/spec/`'te,
`docs/adr/`'de ve açık PR'larda 2026-12-21'de kullanılmıyordu. Spec bu
kodu tanımlamaz (W2015 ve W2016 gibi); tanım kaynağı bu ADR'dir
(tutarlılık denetimi kodları `docs/spec/` ve `docs/adr/`'den okur).

### 4. Son hane (ADR-0100, ADR-0119 İ3)

Uyarı v0.1.24'te, son hanede çıkar: ADR-0119'un geçiş uyarısı istisnası
(W2015 v0.1.1, W2016 v0.1.2 emsal). Hiçbir kuralı değiştirmez, hiçbir
girdiyi reddetmez; `volt build` aynı SV'yi yazar. Uyarıları hata sayan
derlemeler (CI betikleri) düşebilir: CHANGELOG bunu "**Davranış
değişikliği.**" maddesinde söyler (W2016'nın maddesi gibi).

### 5. Kalkış

ADR-0187 "Uygulama" 2. adımı (v0.2.0) K2'yi uygularken bu uyarıyı
kaldırır: kol hedefe itilince uyarının gösterdiği fark kalmaz. O PR
`warn_trit_arm`'ı ve bu ADR'nin testlerindeki W2017 beklentilerini
kaldırır, bu ADR'nin Statü'sünü "Yerini aldı" ya da açıklamalı
"Uygulandı — v0.2.0'da kalktı" yapar (bakımcının seçimi). Kodun
kendisinin (`W2017`) tablodan çıkıp çıkmayacağı ya da başka bir anlama
verilip verilemeyeceği o PR'ın kararıdır; bu ADR yeni anlam önermez.
Uyarı 0.2 sınırından önceki bir 0.1.x sürümünde yayımlanmazsa K2
v0.3.0'a kayar (ADR-0187, "Sıra şartı").

## Ölçüm

main 5dbf7ee (`volt 0.1.23`) üzerinde bu PR'ın ikilisi, 2026-12-21.

**Derlem.** `examples`, `templates`, `demo`, `tests` (ui/pass, ui/fail,
real_bugs, fixtures, suggestions, quickfix, fuzz_regressions),
`crates` altındaki 1220 `.volt` dosyası ve kitabın 27 `volt` bloğu
(33 bloktan `should_fail` olmayanlar): W2017 13 yerde çıkar, hepsi
ADR-0187'nin ölçtüğü üç dosyada:

| Dosya | Satır | Çıkış |
|---|---|---|
| `tests/real_bugs/463_trit_product_width.volt` | 53 | o6 |
| `tests/real_bugs/662_trit_product_match_arm.volt` | 22 | `Scale<-1>` (m_gen) |
| | 54, 55, 56, 59, 60 | if_w, m_w, m_z, m_enum, m_int |
| | 62, 65, 68, 72, 75 | m_comb, m_cl, m_let, m_on, m_negw |
| `tests/ui/pass/667_if_arm_push_forms.volt` | 53 | trit |

Başka hiçbir dosyada ve kitap bloğunda çıkmaz. Bu PR'ın eklediği üç
dosyadan ikisi uyarıyı göstermek için yazıldı ve uyarı alır
(`tests/suggestions/w2017_trit_arm.volt` 13:18,
`tests/ui/fail/746_trit_arm_push_warning.volt` 15:18); ui/pass 746 almaz.
`trit_arm_warning_tests` iki kümeyi ayrı ayrı kilitler (1223 dosya).

Üç dosyanın beklentisi uyarıya göre yazılır (ADR-0187, "`//~` satırları
ya da uyarı kabulü"): iki real_bugs dosyası `//~ PASS` yerine
`//~ W2017`; ui/pass 667'nin denetim testi tek tanı olarak W2017 bekler.
Metamorfik testin `match-expr-to-stmt` ve `match-stmt-to-expr`
yeniden yazımları, `arm-to-typed-let` gibi, kolu `*` taşıyan `match`'e
dokunmaz: iki biçim bugün Trit çarpımında farklı değer verir (ADR-0177
Karar 2) ve W2017 yalnız ifade biçiminde çıkar; 0.1.23'te bu yeniden
yazım 662'de iki biçimin kodlarını eşit buluyordu, çünkü ikisi de
tanısızdı.

**Üreticiyle karşılaştırma.** Aşağıdaki biçimler bugünkü ikiliyle
derlendi, SV okundu (`12'($signed(...))`, kolun çarpımı i8'de
yalıtılmış): uyarının çıktığı her biçimde üretici çarpımı yalıtır, K2 bu
satırı değiştirir; uyarı çıkmayan biçimlerde ya yalıtmaz ya da yalıtılan
değer hiçbir girdide değişmez.

| Biçim | Üretici | W2017 |
|---|---|---|
| `y = if sel { t * w } else { 0 }`, y : i12 | yalıtır | var |
| aynısı `match`, iç içe `if`/`match`, `comb`, `on` (`<=`), tipli `let` | yalıtır | var |
| port bağlama, fn argümanı, fn gövdesinin sonu, struct alanı, dizi elemanı, `[…; 2]` | yalıtır | var |
| `w * t`, `-u * w` | yalıtır | var |
| `t * KM`, `const KM : i8 = -128` | yalıtır | var |
| `t * K5`, `const K5 : i8 = 5` | yalıtır, değer değişmez | yok |
| `Gen<1>`, `Gen<0>` (`G * w`); `Gen<-1>` | yalıtır | yok; `Gen<-1>`'de var |
| `for` içinde `t * WS[i]`, `WS = [1, -128, 3, -128]` | yalıtır | i = 1, 3 |
| y : i8 (hedef çarpım genişliğinde) | yalıtmaz | yok |
| `t * (w as i12)`, `t * w12` | yalıtmaz | yok |
| `(t * w) as i12` kolu | Trit çarpımı kol değil | yok |
| `(if sel { t * w } else { 0 }) + 0` | kol yolu değil (işlenen) | yok |
| `const C : i12 = if B { TM * WM } else { 0 }` | tam değer, 128 | yok |

## Doğrulama

- `crates/volt-driver/tests/trit_arm_warning_tests.rs`: uyarının çıktığı
  ve çıkmadığı biçimler (`volt check` ve `volt build` aynı uyarıyı verir,
  ikisi de çıkış 0), iletinin ve help'in metni, derlemin 13 yeri, ve
  Verilator davranış testi: t = -1, w = -128'de uyarılı kol 3968
  (bugünkü değer), önerinin uygulanmış biçimi 3968, `t * (w as i12)` ve
  deyim biçimi 128. Beklenen değerler elle, type-inference.md §3.3'ten ve
  ADR-0145 Karar 8'den.
- `tests/suggestions/w2017_trit_arm.volt`: öneri uygulanınca W2017 gider,
  yeni tanı çıkmaz, dosya derlenir.
- `tests/ui/fail/746_trit_arm_push_warning.volt` (`//~ W2017`) ve
  `tests/ui/pass/746_trit_arm_explicit_width.volt` (iki yol, W2017 yok).

## Sınırlar

- Bilinen değer sabit değerlendiricinindir: değeri sabit olan bir `let`
  (`let one : Trit = 1`) sabit değildir (const-eval.md), onun kolu uyarı
  alır, oysa değeri hiçbir girdide değişmez. Güvenli yön: uyarı fazla,
  eksik değil. Ölçülen derlemde böyle bir kol yok.
- İşlenenin değer aralığı (ör. `x : i8` hep `x >> 1` ile kurulmuş)
  izlenmez; W2016'nın aralık analizi bu uyarıya uygulanmadı.
- Metin işlenen yazımını yalnız ad yolu ve onun eksisi için gösterir;
  başka biçimde `…` yazar (tip denetimi kaynak metnine erişmez).

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz.
2. **Çıkarım (İ2):** uygulanmaz; tip denetimi değişmez.
3. **Anlam değişikliği (İ3):** bu ADR anlamı değiştirmez; ADR-0187'nin
   dördüncü koşulunu (önce geçiş uyarısı) karşılar.
4. **Niyet tahmini (İ4):** uyarı kodun bugünkü anlamını ve v0.2.0'daki
   anlamını söyler; kodu değiştirmez. Makine önerisi gidiş-dönüş testiyle
   sınanır.
5. **Metamorfik yeniden yazım:** uygulanmaz (ADR-0187 "Uygulama" 3. adım,
   v0.2.0).
