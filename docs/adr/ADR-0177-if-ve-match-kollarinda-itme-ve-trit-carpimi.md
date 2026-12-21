# ADR-0177: `if` ve `match` İfadesinin Kolları — Sıradan Aritmetik Hedefe İtilir, Trit Çarpımı Kendi iN'inde Sarar

> Statü: Uygulandı — 2026-12-13
> İlgili: ADR-0041 (check kipinde itme: kola itilen sıradan aritmetik hedefin genişliğinde hesaplanır), ADR-0145 (Karar 8: Trit çarpımı seçilen kol olarak kendi iN'inde sarar; bu ADR "seçim"in `if` ve `match` ifadesinin kolu olduğunu söyler), ADR-0106 (§6'nın yalıtma yolu kolun Trit çarpımını yalıtır), ADR-0083 (match ifadesi çok kollu `if`'tir; kök konumda `case`, Karar 10.1), ADR-0187 (v0.2.0'da K2: kolun Trit çarpımı da hedefe itilir; bakımcı kararı 2026-12-20, geçiş uyarısı v0.1.24, #746), ADR-0192 (W2017: Karar 2'nin Trit çarpımı kolu v0.2.0'da değişecek; geçiş uyarısı)
> Issue: #662, #658, #667
> Tarih: 2026-12-12 (bakımcının kararı 2026-12-12: K1)
> Etkilenen: `crates/volt-sv-emit/src/expr.rs` (`emit_arm`; `emit_cast`'te literal aritmetiği kaynağı, #658), `crates/volt-sv-emit/src/match_expr.rs` (`emit_match_case` kolu `emit_arm` ile yazar), `tests/real_bugs/662_trit_product_match_arm.volt` (YENİ), `tests/ui/pass/658_literal_arith_cast.volt` (YENİ), `tests/ui/fail/658_literal_arith_cast_cut.volt` (YENİ), `tests/fixtures/parity/p04_cast_width_unknown.volt`, `crates/volt-driver/tests/literal_arith_cast_tests.rs` (YENİ), `crates/volt-sv-emit/tests/literal_arith_cast_emit_tests.rs` (YENİ), ui/pass sayımı (`ui_pass_build_tests`, `ui_semantic_tests`, `parser_tests`), `book/src/limitations.md`, `CHANGELOG.md`; #667 (ikinci PR): `crates/volt-sv-emit/src/expr.rs` (`emit_assigned` hedefe yazılan `if`/`match` ifadesinin kollarını `emit_arm` ile yazar; `if`'in kolu), `crates/volt-sv-emit/src/match_expr.rs` (iç match'in kolu), `crates/volt-sv-emit/src/lib.rs` (`push_arms_of`), `tests/real_bugs/667_if_arm_push.volt` (YENİ), `tests/ui/pass/667_if_arm_push_forms.volt` (YENİ), `crates/volt-driver/tests/if_arm_push_tests.rs` (YENİ), `crates/volt-sv-emit/tests/if_arm_push_emit_tests.rs` (YENİ), `crates/volt-driver/tests/metamorphic/known_failures.json` (#667 girdisi kalktı), `crates/volt-driver/tests/const_shadow_tests.rs` (B2 sınırı 136), ui/pass sayımı, `CHANGELOG.md`
> DOKUNULMADI: tip denetimi; tanı kodları ve iletileri; kök konumdaki çıplak Trit çarpımının itmesi (ADR-0145 Karar 8). Spec bakımcının PR'ı ile güncellendi (type-inference.md §3.3, §4).

## Sorun

Geniş bir hedefe yazılan `if` ya da `match` ifadesinin kolunda iki kural
karşılaşır:

- type-inference.md §4'ün check kipi beklenen tipi `if`'in iki dalına
  iter; §5 ve ADR-0041'e göre itilen aritmetik hedefin genişliğinde
  hesaplanır. §3.9: match ifadesi çok kollu `if` ifadesidir, genişlik
  davranışı ayrışmaz.
- ADR-0145 Karar 8: `Trit × iN` çarpımı iN'dir; bir işlemin işleneni
  olarak (`as`, `+`/`-`, bit işlemi, karşılaştırma, seçim) kendi iN'inde
  sarar. En üstte geniş hedefe yazılan çarpım itilir.

Spec ikisinin kolda nasıl birleştiğini açıkça yazmıyor. SV üreticisi
iki ifade biçiminde iki ayrı yol izliyordu (main 7cddd509, Verilator
5.054, elle hesaplanan değerlerle):

| Biçim (hedef i12 / u12) | Elle | `if` kolu | `match` kolu |
|---|---|---|---|
| `t * w` (t = -1, w = -128) | 3968 | 3968 | 128 (#662) |
| `a - b` (a = 0, b = 1) | 4095 | 511 (#667) | 4095 |

`match` ifadesinin kök biçimi bir `case`'tir (ADR-0083 Karar 10.1); kolu
atama konumu gibi yazılıyordu (`emit_assigned`): Trit çarpımı da hedefe
itiliyordu. `if` ifadesi ise bütünüyle doğal genişliğinde yalıtılıyordu
(`isolate_if_dependent`): sıradan aritmetik de itilmiyordu. Metamorfik
testin `if-to-match` yeniden yazımı (#215) iki biçimi aynı tasarım sayar;
iki fark da bu ilişkiyi bozar.

## Karar

Bakımcının kararı (2026-12-12): K1, spec'in bugün yazdığı kural. Geniş
bir hedefe yazılan `if` ya da `match` ifadesinin kolunda:

1. **Sıradan aritmetik hedefe itilir** ve hedefin genişliğinde
   hesaplanır (type-inference.md §4 check kipi, §5, ADR-0041):
   `y = if sel { a - b } else { 0 }` (a, b : u8, y : u12) a = 0, b = 1
   için 4095'tir.
2. **Trit çarpımı kolda kendi iN'inde sarar** (ADR-0145 Karar 8,
   "seçim"): `y = if sel { t * w } else { 0 }` (t : Trit, w : i8,
   y : i12) t = -1, w = -128 için -128'dir (3968).
3. **`match` ifadesinin kolu `if` ifadesinin koluyla aynı kuralı izler**
   (§3.9'un "genişlik davranışı ayrışmaz" cümlesi; spec bunu kollar için
   açıkça yazmıyor).

Kök konumdaki çıplak Trit çarpımı (`y = t * w`) değişmez: hedefe itilir
(ADR-0145 Karar 8, ADR-0041). Kolun içindeki işlemin işleneni olan Trit
çarpımı (`t * w + 1`) zaten Karar 8'in "işlenen" kuralıyla sarar.

### Uygulama iki PR'dadır

- **#662 + #658 (bu ADR'nin PR'ı):** `match` ifadesinin kök biçimindeki
  `case` kolu `emit_arm` ile yazılır: kol bir Trit çarpımıysa
  (`trit_product_int_side`) ADR-0106 §6'nın yolu onu doğal genişliğinde
  hesaplar ve `W'($signed(...))` ile yalıtır; öteki kol bugünkü gibi
  `emit_assigned` ile hedefe itilir. İç konumdaki `match` (üçlü zincir,
  Karar 10.2) zaten kolu işlenen olarak yalıtıyordu; değişmez.
- **#667 (ikinci PR, bu PR merge edildikten sonra):** `if` ifadesinin
  kolundaki sıradan aritmetik hedefe itilir (madde 1); Trit çarpımı kolu
  madde 2 ile yalıtılmış kalır. Bu PR'da `if` kolunun SV'si değişmez.

#658 aynı PR'dadır, bu ADR'nin kararı değildir: type-inference.md §3.6
literal aritmetiğini `as`'ın kaynağı sayar (değeri i128'de tam
hesaplanır); üretici `(3 + 4) as u8`'i `7 as u8` gibi hedef genişlikte
literal olarak yazar (bakımcı kararı 2026-12-12; #652'nin döngü literali
yolunun döngüsüz biçimi). Sığmayan değer W2010 ile alt bitlerini tutar
(ADR-0115). `tests/fixtures/parity/p04` artık genişliği gerçekten
bilinmeyen bir kaynakla (veri taşıyan enum'un varyantı) E2005'i sınar.

## Seçenekler

- **K1 (seçilen):** yukarıdaki üç madde. Spec'in §4 ve §5'i ile ADR-0145
  Karar 8 birlikte uygulanır; tip denetimi değişmez; bugün doğru olan
  `match` kolundaki sıradan aritmetik ve `if` kolundaki Trit çarpımı
  değişmez.
- **K2 (v0.2.0 için ayrı karar issue'su):** her kol itilir, Trit çarpımı
  dahil. Kolun Trit çarpımı kök konumdaki çarpım gibi hedefin
  genişliğinde hesaplanır; ADR-0145 Karar 8'in "seçim" maddesi değişir ve
  bugün doğru olan `if` biçiminin değeri değişir. Bu PR'ların konusu
  değildir.
- **K3 (reddedildi):** hiçbir kol itilmez, kol doğal genişliğinde
  yalıtılır. Spec §4 ve tip denetimi değişirdi (check kipi dallara
  itmeyi bırakırdı) ve bugün doğru olan `match` biçimi
  (`a - b` → 4095) değişirdi.

## Gerekçe

- §4 (check kipi `if`'in dallarına iter) ve Karar 8 (Trit çarpımı seçimde
  sarar) birlikte uygulanınca ortak kural K1'dir; ikisinden birini
  değiştirmek gerekmez.
- Metamorfik testin `if-to-match` ilişkisi (#215, §3.9) iki biçimin aynı
  donanımı vermesini ister; K1 kolun kuralını biçimden bağımsız yapar.
- Tip denetimi bugün K1'i yazıyor: `check_inner` beklenen tipi `if`'in
  iki dalına ve `match`'in her koluna iter; sıradan aritmetik
  `check_arith` ile hedefin tipini alır.

## Spec yaması

`docs/spec/` bu PR'da değişmez (AGENTS.md). Bakımcıya ayrı verilen yama:
type-inference.md §4'ün sözde koduna `Match` ifadesinin kollarını `If`
ile aynı itme kuralıyla ekleyen satırlar ve §3'teki Karar 8 paragrafına
"seçim: `if` ya da `match` ifadesinin kolu" açıklaması.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni bir yazım istenmez.
2. **Çıkarım (İ2):** değişmez; tip denetimi zaten K1'i yazıyor.
3. **Anlam değişikliği (İ3):** dilin anlamı değişmez; üretilen donanım
   spec'in değerini hesaplar. Sessiz yanlış düzeltmesidir (ADR-0100):
   `match` ifadesinin kolunda Trit çarpımı taşıyan tasarımların değeri
   iN::MIN köşesinde değişir (CHANGELOG'da Davranış değişikliği,
   ADR-0122(c)). Önce reddedilen ve şimdi kabul edilen girdi: literal
   aritmetiğinin `as`'ı (#658). Önce kabul edilen ve şimdi reddedilen
   girdi yoktur.
4. **Niyet tahmini (İ4):** uygulanmaz.

## Doğrulama

- `tests/real_bugs/662_trit_product_match_arm.volt`: `match` kolunun
  Trit çarpımı her kök biçimde (atama, generic Trit sabiti, enum ve
  tamsayı sınanan, `comb`, `comb` içi ve modül düzeyi tipli `let`,
  register, `-v * w`) 3968; sıradan `a - b` kolu 4095. Main'de ilk test
  düştü (`m_w`: 128), dalda üç test geçer (Verilator 5.054).
- `tests/ui/pass/658_literal_arith_cast.volt`: on iki `as` biçiminin elle
  hesaplanan değerleri Verilator'da; main'de 24 E2005.
- Depodaki derlemde (`volt check --format json`, `volt build
  --single-file --emit=sva,sdc,xdc,rust,c,regmap`) main ve dalın
  çıktıları karşılaştırıldı; değişen dosyalar PR açıklamasında.

## Sınırlar

- `if` ifadesinin kolu (#667) bu ADR'nin ikinci PR'ını bekler; o PR'a
  kadar `if sel { a - b } else { 0 }` u12'de 511 verir.
- K2 v0.2.0 için ayrı bir karar issue'sudur.
