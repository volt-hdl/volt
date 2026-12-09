# ADR-0167: Sabit Değerlendirmenin Anlamı — Kesin Aritmetik, Türe Sığma, `as` ve `~` Genişliği, Negatif Sabit Miktar

> Statü: Uygulandı — 2026-12-06
> İlgili: ADR-0149 (Karar 5, Karar 6'nın "literal tipli miktar" koşulunu kaldırır), ADR-0115 (Karar 2, `as`'ın satır içi değerini sabit değerlendirmeye taşır), ADR-0151 (reset değeri bir çalışma zamanı değeri okumaz; bu ADR reset değerini değerlendirmez), ADR-0160 (Karar 7: üretici katlayamadığı enum değerinde hataya kapalı), ADR-0083 (katlanamayan sabite E0003; metin nedeni söyler), ADR-0136 ve ADR-0137 (iki sabit değerlendirici; üreticinin değeri tip denetiminden okuması IR'ye kalır), ADR-0025 (esnek tipin genişliği; Karar 3'ün bileşik işleneni), ADR-0142 (`~` Trit'te E2003, değişmez), ADR-0125 (tanının üç parçası), ADR-0117 (gerçek hata derlemi), ADR-0100 (son hane: yanlış tanı ve sessiz yanlış düzeltmesi, yeni kod yok), ADR-0171 (TD'nin `ConstEvaluator`'ı tek değerlendirici; değerleri `CheckedTypes`'ta; Karar 2 RTL IR'nin §10.5 sorusunun cevabı)
> Issue: #422 (Karar 2, 3, 4 ve üreticinin metni), #498 (Karar 7), #214 (Karar 1), #490 (Karar 5), #500 (Karar 6), #542 (E2024'ün metni)
> Tarih: 2026-12-06 (bakımcının kararları 2026-12-04, v0.1.14)
> Etkilenen (#422'nin PR'ı): `crates/volt-hir/src/consteval.rs` (`eval_cast`, `eval_bit_not`, `<<` taşması; YENİ: `IntType`, `NotIn`, `wrap_to_width`, `note_bit_not_operand`, `forget`), `crates/volt-hir/src/typeck/mod.rs` (`publish_bit_not_operand_types`, `const_eval_keeping_overflow`), `crates/volt-hir/src/typeck/binop.rs` (`reject_shift_amount`), `crates/volt-hir/src/resolve/prelude.rs` (`widened_int_width`), `crates/volt-hir/src/typeck/type_ref.rs`, `crates/volt-sv-emit/src/unfoldable.rs` (YENİ), `crates/volt-sv-emit/src/{lib,expr}.rs` (E2005 ve E0003 metni), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E2005), `crates/volt-hir/tests/const_cast_bitnot_shl_tests.rs` (YENİ), `crates/volt-driver/tests/unfoldable_const_text_tests.rs` (YENİ), `crates/volt-hir/tests/negative_shift_amount_tests.rs`, `crates/volt-driver/tests/divergence_triage_tests.rs`, `tests/ui/pass/395_const_cast_cut_value.volt`, `tests/ui/fail/396_shift_amount_loses_a_bit.volt`, `tests/real_bugs/422_const_cast_bitnot_shl.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec `const-eval.md` §2 ve §4 için yama bakımcıda
> Etkilenen (#542'nin PR'ı): `crates/volt-hir/src/consteval.rs` (`shift_overflow`: E2024'ün metni; YENİ: `withdraw_shift_amount_error`, `rejected_shift`, `bit_not_without_operand_type`), `crates/volt-hir/src/typeck/binop.rs` (`reject_shift_amount`, `synth_shift`), `crates/volt-hir/src/typeck/enums.rs` (enum varyantı değerinde tipi bilinmeyen `~`'nin E2021 metni), `crates/volt-driver/tests/const_shift_diagnostic_tests.rs` (YENİ), `tests/ui/fail/542_const_shift_amount_diagnostics.volt` (YENİ), `tests/real_bugs/542_const_shift_diagnostics.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`
> Etkilenen (#500'ün PR'ı): `crates/volt-hir/src/consteval.rs` (YENİ: `eval_index`, `eval_const_select`, `is_constant_base`, `select_bits`; `const_eval` ve `eval_const_def` indeksin değerlendirmesinde önbelleği ve seçimi ayırır), `crates/volt-hir/src/typeck/select.rs` (YENİ: `const_index`; `index_result` ve `part_select_result` onu çağırır), `crates/volt-driver/tests/const_select_index_tests.rs` (YENİ), `crates/volt-driver/tests/ui_pass_build_tests.rs`, `crates/volt-hir/tests/ui_semantic_tests.rs`, `tests/ui/pass/500_const_select_index_in_bounds.volt` (YENİ), `tests/ui/fail/500_const_select_index_out_of_bounds.volt` (YENİ), `tests/real_bugs/500_const_select_index.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec `const-eval.md` §2 için yama bakımcıda
> Etkilenen (#214'ün PR'ı): `crates/volt-hir/src/typeck/const_fit.rs` (YENİ: `check_const_item`, `check_const_fits`, `fits_in`, `leaf_fits`, `declared_field_type`, `Range`), `crates/volt-hir/src/typeck/mod.rs` (const döngüsü), `crates/volt-hir/src/consteval.rs` (YENİ: `withhold`, `reads_withheld`, `on_withheld_value`, `WITHHELD_VALUE_CODES`), `crates/volt-hir/src/typeck/select.rs` (E2008), `crates/volt-driver/tests/const_fits_type_tests.rs` (YENİ), `tests/ui/fail/399_const_does_not_fit_its_type.volt` (YENİ), `tests/ui/pass/214_computed_const_fits_its_type.volt` (YENİ), `tests/real_bugs/214_const_does_not_fit_its_type.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec `const-eval.md` §4 ve `sv-mapping.md` §10 için yama bakımcıda
> Etkilenen (#490'ın PR'ı, Karar 5): `crates/volt-hir/src/typeck/binop.rs` (`reject_shift_amount`: değer kuralı tipe bakmaz; tipli miktarın taşması bildirilmez), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E2024), `crates/volt-hir/tests/negative_shift_amount_tests.rs`, `crates/volt-diagnostics/tests/explain_tests.rs`, `crates/volt-driver/tests/{const_shift_diagnostic_tests,negative_shift_amount_sim_tests}.rs`, `tests/ui/fail/490_negative_const_shift_amount.volt`, `tests/ui/pass/490_const_shift_amount_type_rule.volt`, `tests/real_bugs/490_negative_const_shift_amount.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec type-inference.md §3.2 ("Sabit adlarıyla kurulan ifade") ve §3.3 için yama bakımcıda; üretici değişmez (kaydırma miktarına negatif değer ulaşmaz)
> DOKUNULMADI: üretilen SV, ortak değerlendirici (`volt_ast::const_eval`), kabul edilen girdi kümesinin üretici tarafı (E2005 ve E0003 alan sabitler yine reddedilir), `docs/spec/`
> Etkilenen (#595'in PR'ı): `crates/volt-sv-emit/src/expr.rs` (`emit_cast`: literale katlanan ad basit sinyal sayılmaz, dönüşümü boyut dönüşümüyle yazılır), `crates/volt-driver/tests/const_cast_select_sim_tests.rs` (YENİ), `tests/ui/pass/395_const_cast_cut_value.volt`, `tests/ui/pass/595_const_cast_select.volt` (YENİ), `tests/real_bugs/595_const_cast_index.volt` (YENİ), `CHANGELOG.md`; ortak değerlendirici ve `docs/spec/` dokunulmadı
> Etkilenen (#600'ün PR'ı, Karar 1'i üreticide toplu sabite uygular): `crates/volt-sv-emit/src/const_leaf.rs` (YENİ: struct ve dizi sabitinin skaler yaprakları), `crates/volt-sv-emit/src/expr.rs` (`write_const_value`: skaler sabit ve yaprak aynı yoldan; `eval_const`, `own_width`, `width_dependent`, `tree_width_dependent`), `crates/volt-sv-emit/src/let_width.rs` (`int_range`), `crates/volt-sv-emit/src/match_expr.rs` (`as_match`: match değerli yaprak `case`'e açılmaz), `crates/volt-sv-emit/src/lib.rs`, `crates/volt-sv-emit/src/structs/{mod,value}.rs` (kopyalanan yaprak), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E0003), `crates/volt-driver/tests/aggregate_const_leaf_tests.rs` (YENİ), `tests/ui/pass/600_aggregate_const_leaf_values.volt` (YENİ), `tests/ui/fail/600_aggregate_const_leaf_cannot_fold.volt` (YENİ), `tests/real_bugs/600_struct_const_computed_field.volt` (YENİ), `crates/volt-syntax/tests/parser_tests.rs`, `crates/volt-hir/tests/ui_semantic_tests.rs`, `crates/volt-driver/tests/ui_pass_build_tests.rs` (ui/pass sayımı), `CHANGELOG.md`

## Bağlam

Tip denetiminin sabit değerlendiricisi sabitleri kesin i128'de
hesaplıyor, ama sonucu bildirilen türle karşılaştırmıyordu (#214),
`as`'ı ve `~`'yi türün genişliğinde uygulamıyordu (#422), sabitten
seçimi değerlendirmiyordu (#500). SV üreticisi aynı sabiti ayrı bir
değerlendiriciyle hesaplayıp bağlamın genişliğinde yazıyor; kaydırma
miktarında i128 değerini çıplak yazıyordu (#490); katlayamadığı enum
değerinde çıkış 0 ile geçersiz SV üretiyordu (#498). 2026-12-04 ölçümünde
(main 13847f84) 68 biçimin 17'sinde derleme zamanı ile donanım tanısız
ayrıştı; 5 biçimde tanı yanlış değeri söylüyordu.

#422'nin biçimleri (0.1.13):

| Biçim | 0.1.13 | Doğrusu |
|---|---|---|
| `x << (9 as u3)` | W2010 ve W2013 "shift amount 9 exceeds" | W2010; miktar 9 mod 8 = 1 (üretici zaten 1 yazıyordu) |
| `const K : u32 = 5 as u2`, `x[K]` (`bits<4>`) | W2010 ve E2006 "index 5" | W2010; değer 1, tip denetimi kabul eder (üretici katlayamaz: E0003) |
| `x[K as u3]`, `K : i8 = -1` | E2006 "index -1" | indeks 7, geçerli |
| `x[~K]`, `K : u8 = 5`, `x : bits<300>` | E2006 "index -6" | indeks 250, geçerli |
| `x >> (1 << 127)` | E2024 "invalid shift amount: -2^127" | 2^127 değerlendiricinin aralığına sığmaz: taşma, E2022 |
| `const W : u32 = clog2(16)`, `bits<W>` | E2005 "cannot be determined at compile time" | E2005, ama nedeni söyleyen metinle (aşağıda "Üreticinin metni") |

## Karar

1. Sabit aritmetiği kesindir (bugün i128); ara değerler kesilmez ve
   sarılmaz. Bir `const` öğesinin değeri bildirilen tipe sığmalıdır;
   sığmazsa E2010 (const-eval §4'ün kuralı; skaler, dizi elemanı, struct
   alanı kendi tipine). İletinin biçimi (#214): `the value 256 of 'B' does
   not fit in u8 (maximum 255)`, help `use a value from 0 to 255, or
   declare B with a wider type`; Türkçesi aynı yapıda: `'B' sabitinin 256
   değeri u8'e sığmıyor (en çok 255)`, help `0 ile 255 arasında bir değer
   kullanın ya da B'yi daha geniş bir tiple bildirin`. Ara değerler kesin
   olduğu için A = 255 iken `const C : u8 = (A + 1) / 2` 128'dir, `const
   B : u8 = A + 1` E2010'dur. **Bilinçli sınır:** bir `const` öğesinin
   değeri kesin hesaplanır, tasarımın içindeki sabit ifade ise sinyal
   ifadesinin tip kurallarıyla (esnek genişlik): K : u8 = 3 iken `const G
   : bool = (K - 4) > 100` yanlıştır, aynı ifade satır içinde doğrudur
   (`K - 4` 9 bitte 511). Bu fark spec'e yazılır (type-inference, "Sabit
   adlarıyla kurulan ifade"); hangi kuralın her yerde geçeceği v0.2.0'da,
   IR'nin tipli değerlendiricisiyle karara bağlanır.
2. `as` sabit değerlendirmede de dönüşümdür: `as uN`, `as bits<N>`, `as
   uint<N>` değeri 2^N modunda keser; `as iN`, `as sint<N>` ikiye
   tümleyende sarar; genişletme değeri korur; işaretli değerin işaretsiz
   hedefi bit örüntüsünü okur (`(-1 as i8) as u16` = 65535). Takma adlar
   açılır; 64 bitten geniş `uN`/`iN` (`u70`) tip denetimindeki gibi
   okunur. Her denetim (W2013, E2006, E2024, E2010) kesilmiş değeri görür;
   W2010 kesmeyi bildirmeye devam eder. Negatif bir değerin 128 bit ve
   üstü işaretsiz hedefi değerlendiricinin aralığına sığmaz: E2022.
3. `~x`, x'in tipinin genişliğindedir: `uN`, `bits<N>`, `uint<N>` için
   2^N − 1 − x; işaretli tipte (`iN`, `sint<N>`) ve soneksiz literalde
   −x − 1 (`~0 & 15` = 15). İşlenenin tipi kaynaktan okunur: literal,
   sonekli literal, `const` adı (bildirilen tipi), `as` (hedefi), iç `~`,
   tekli `-` (işaretli). Bileşik işlenenin (`~(K + 1)`) tipini tip
   denetimi değerlendiriciye verir; esnek tipte üst genişlik kullanılır
   (`u8 + u8` için 9 bit: K = 5 iken `~(K + 1)` = 2^9 − 1 − 6 = 505),
   çünkü üretilen SV de işleneni o genişlikte yazar (`~(9'd5 + 9'd1)`).
   **Tipi bilinmeyen bileşik işlenende değer verilmez** ve o değeri okuyan
   denetim atlanır. Bugün bu, değeri tip denetiminden önce hesaplanan iki
   yerde olur; ikisinde de girdi reddedilir, sonuç sessiz değildir:
   - **Enum varyantının değeri** (`enum E : u16 { A = ~(K + 1), B = 9
     }`): enum düzeni değeri tip denetiminden önce hesaplar, işlenenin
     tipi yoktur. E2021 alır ("the value of variant 'E::A' is not a
     compile-time constant"); 0.1.13'te yanlış değerle E2010 alıyordu
     ("-7 is negative"). İleti nedeni söylemez; düzeltmesi bu ADR'nin
     kapsamında değildir.
   - **Değeri böyle bir `~` olan `const`, adıyla kullanıldığında**
     (`const J : u32 = ~(K + 1)`, `x[J]`): sabitin değeri tip
     denetiminden önce hesaplanır; indeks denetimi atlanır. SV üreticisi
     `~`'yi katlayamadığı için E0003 verir; 0.1.13'te yanlış değerle E2006
     alıyordu ("index -7"). Sabit öğesinin kendi
     ifadesinde (`const N : bool = M[~(K + 1)]`) ve tasarımın içinde
     (`x[~(K + 1)]`, `x >> ~(K + 1)`) tip denetimi tipi verir, değer
     bilinir (E2006 "index 505", W2013).

   Kapanması IR'nin tipli değerlendiricisinin işidir.
4. `<<` değer biti kaybederse taşmadır (E2022): sonuç geri kaydırılınca
   işlenen çıkmıyorsa. Kaydırma miktarındaki taşma da bildirilir: `x >>
   (1 << 127)` E2022'dir, negatif miktarın E2024'ü değil.
5. Değeri derleme zamanında bilinen ve negatif olan kaydırma miktarı,
   tipi ne olursa olsun E2024'tür (ADR-0149 Karar 6'nın "literal tipli"
   koşulu kalkar; gerekçesi olan `as`'ın kesilmemesi Karar 2 ile gider).
6. Sabitten bit, aralık ve parça seçimi indeks ve parça seçimi
   başlangıcının sınır denetiminde değerlendirilir (E2006); başka sabit
   konumunda değerlendirilmez (E2021, bugünkü gibi).
7. SV üreticisi bir enum'un kodlama tablosunu katlayamazsa E0003 verir;
   sessizce geçmez (ADR-0160). **#593 ile uygulandı** (v0.1.14, #498):
   değerin üstünde, enum başına bir E0003; ileti, reason notu, help.
8. Yeni tanı kodu, seçenek ya da yazım yoktur. Kararlar 1, 5, 6 önce kabul
   edilen ve yanlış değer veren girdiyi reddeder (sessiz yanlış
   düzeltmesi); 2, 3, 4 yanlış tanıları kaldırır; 7 çıkış 0 veren girdiyi
   reddeder. Hepsi son hanede (0.1.14) çıkar ve "Behavior changes"te
   yazılır.

Kararlar 1–8 v0.1.14'ün sabitler ailesinin hepsini kapsar: #214, #490,
#500, #498 ve #542'nin pull request'leri bu ADR'yi uygular, yeni ADR
yazmaz. Uygulandıkça bu ADR'nin başlık satırları güncellenir; karar metni
değişmez.

### Üreticinin metni (#422)

SV üreticisi sabitleri kendi değerlendiricisiyle (`volt_ast::const_eval`)
katlar; o `as`, `~` ve çağrıyı (`clog2`) bilmez. Bu sabitler v0.1.14'te de
reddedilir (kabul edilen girdi değişmez; ortak değerlendiriciye bu
işlemler eklenmez, ADR-0137). Tanı nedenini söyler (#498'in enum
E0003'ünün kalıbı, ADR-0125: ileti, reason notu, help):

```text
error[E2005]: the SystemVerilog emitter cannot fold the width of bits<N> yet
  = reason: the type checker computes this value, but the SystemVerilog emitter folds constants on its own and cannot fold a call to 'clog2' yet; without the value it cannot write the width into the SystemVerilog
  = help: write the value of 'W' as an integer literal in its declaration (see volt explain E2005)

error[E0003]: not supported yet: constant 'K' whose value the SystemVerilog emitter cannot fold
  = reason: the type checker computes this value, but the SystemVerilog emitter folds constants on its own and cannot fold 'as' yet; without the value it cannot write 'K' into the SystemVerilog
  = help: write the value of 'K' as an integer literal in its declaration (see volt explain E0003)
```

- Konumlar: `bits<N>`, `uint<N>`, `sint<N>` genişliği ve `[T; N]`
  uzunluğu (E2005, "the length of [T; N]"), skaler `const`'un kullanımı
  (E0003; ileti aynı kalır, reason ve help değişir).
- Yapı, sabit adları izlenerek önce-kök sırasıyla aranır; ortak
  değerlendiricinin derinlik sınırı (`MAX_CONST_DEPTH`) kadar. Help,
  yapıyı içeren en içteki sabiti adlandırır (`const J : u32 = ~K & 7`,
  `const L : u32 = J + 1`, `x[L]`: reason `L`'yi, help `J`'yi söyler);
  yapı genişliğin ya da uzunluğun kendisindeyse (`bits<8 as u32>`) help
  "write the width N of bits<N> as an integer literal" der.
- Türkçesi: "SystemVerilog üreticisi bits<N> genişliğini henüz
  katlayamıyor"; reason "tip denetimi bu değeri hesaplıyor, ama
  SystemVerilog üreticisi sabitleri kendisi katlar ve 'clog2' çağrısı
  içeren bir sabiti henüz katlayamaz; değer olmadan genişliği
  SystemVerilog'a yazamaz"; help "'W' sabitinin değerini bildiriminde
  tamsayı literali olarak yazın".
- Başka bir nedenle katlanamayan sabit (ör. derinlik sınırını aşan
  zincir) eski metnini alır. `volt explain E2005` bu durumu anlatır.

## Sonuçlar

- #214, #490, #500 (sessiz yanlış), #498 ve #422'nin sabit bulguları
  kapanır. 2026-12-04 ölçümünde korpusta reddedilen dosya yoktu (8
  hesaplanmış const öğesi tiplerine sığar).
- #422'nin dördüncü bulgusu (`DomainInfo.reset`) sabitlerle ilgili
  değildir; ayrı bir issue'ya kalır. #422'nin üçüncü satırı (üreticinin
  `clog2` ve `~` içeren genişlik sabitini reddetmesi) açık kalır; yalnız
  metni değişir.
- #422 yanlış E2006'yı kaldırınca işaretli sabitin `as`'lı indeksi
  (`x[K as u3]`, `K : i8 = -1`) üreticinin geçersiz bit seçimine (#595,
  `x[(-8'sd1)[2:0]]`) ulaşıyor; #595 aynı sürümde kapanır.
- Sabit öğesi ile satır içi ifade farklı kurallarla hesaplanmaya devam
  eder (Karar 1): bu fark spec'e yazılır, tam kararı v0.2.0'a kalır.
- Üreticinin sabitleri tip denetiminden okuması, değer gösterimi (i128 mi,
  keyfi genişlik mi; #207'nin kalanı) ve `as`/`clog2`/`~`'li sabitlerin
  kabulü IR'nin 1. aşamasına kalır.

## Seçenekler (reddedilenler)

- Bildirilen türde aritmetik, ara taşma hata (Rust gibi): `(A + 1) / 2`
  gibi doğru sonuçlu sabitleri reddeder.
- Bildirilen türde sarma (SystemVerilog tipli parametresi gibi): spec §4'e
  ve #207'nin ilkesine aykırı; kabul edilen sabitlerin derleme zamanı
  değerini değiştirir.
- Sığmayan sonuca uyarı ve kesme: W2010'un anlamını `as` dışına taşır;
  derleme zamanı değeri sessizce değişir.
- `as`'lı sabitte değerin korunup sığmanın istenmesi: ADR-0115'in satır
  içi kuralıyla çelişir (`9 as u3` satır içinde W2010, sabitte hata
  olurdu).
- `~`'nin i128'de kalıp işaretsiz konumda negatif çıkan değerin denetimden
  atlanması: W2013 ve E2006 o biçimlerde sessizce düşerdi.
- Esnek tipli bileşik işlenende `~`'nin alt genişlikte (`u8 + u8` için 8
  bit) hesaplanması: üretilen SV'nin genişliğinden (9 bit) başka bir değer
  verirdi.
- Satır içi sabit ifadenin her yerde kesin hesaplanması: sinyalle aynı
  ifadeyi farklı hesaplar, tip kuralına göre doğru değer veren girdiyi
  reddeder; v0.2.0'da yeniden değerlendirilir.
- Ortak değerlendiriciye `as`/`clog2`/`~` eklemek: ikinci kopyayı büyütür
  (ADR-0137); IR notu §8.

## Doğrulama (#422'nin PR'ı)

- **Önce düşen, sonra geçen** (main 593f0257 ile):
  - `const_cast_bitnot_shl_tests` (volt-hir, 26 test, beklenenler
    spec'ten elle): main'de 20'si düşer; 6'sı iki yanda geçer (genişletme,
    sığan değer, bit kaybetmeyen `<<`, 128 ve üstü miktarın E2024'ü,
    işaretli tipte ve literalde `~`, tekli `-`'nin `~`'si).
  - `unfoldable_const_text_tests` (volt-driver, 11 test): üretici
    değişikliği olmadan 9'u düşer, `volt explain E2005`'in yeni cümlesi
    main'de yoktur; help'in uygulanması (değer tamsayı literali) iki yanda
    temiz derlenir.
  - `tests/real_bugs/422_const_cast_bitnot_shl.volt` (`//~ W2010`,
    `//~ E2022`): main E2006 "index -6", E2024, W2010 ve W2013 verir.
  - `tests/ui/pass/395_const_cast_cut_value.volt`,
    `tests/ui/fail/396_shift_amount_loses_a_bit.volt` (`//~ E2022`).
- **Davranışı değişen mevcut testler:** `divergence_triage_tests`'in iki
  satır 2 testi (ADR-0137 ayıklaması; "ayrışma giderilince güncellenir")
  yanlış tanıyı sabitliyordu: `["W2010","W2013"]` → `["W2010"]`,
  `["E2006","W2010"]` → `["E0003","W2010"]`; adları `_cut_value` oldu.
  `negative_shift_amount_tests`: `x >> (K as u8)` (K : i8 = −1) artık 255
  okunur ve W2013 alır (donanımda da 255 bit kaydırma, sonuç 0).
  `tests/ui/pass` sayımları 162 → 163.
- **Çıktı karşılaştırması** (ADR-0147'nin yöntemi; main 593f0257 ve dalın
  ikilileri, aynı girdiler): 572 girdi (örnekler 44, şablonlar 8,
  `tests/ui/pass` 163, `tests/fixtures` 256, `tests/real_bugs` 68,
  kitabın 33 `volt` bloğu). `volt build --single-file --emit=sva,sdc`'nin
  çıkış kodu ve yazdığı dosyalar (SV, SVA, SDC; sürüm damgası dışında)
  572'sinin hepsinde aynı. `volt check --format json` (kod, satır, ileti,
  help, notlar) 570'inde aynı; iki fark bu PR'ın yeni dosyalarıdır:
  `ui/pass/395` (main'de `9 as u3` için yanlış W2013 "shift amount 9",
  dalda `x >> (K as u8)` için W2013 "shift amount 255") ve
  `real_bugs/422` (yukarıda). Reset değeri fikstürleri
  (`tests/ui/pass/170_*`, `171_*`) aynı.
- **Mutasyon kapısı** (run 47560944175): kaçan 8 mutant B'dir (ADR-0109
  §4), öldüren testler `const_cast_bitnot_shl_tests`'te: işlenen tipi
  bildirimi ve önbellek silme (`bit_not_in_a_constant_is_checked_in_its_operand_type_width`),
  tekli `-` (`bit_not_of_a_negation_is_signed`; koşul kalktı, `-x` hep
  işaretli), 64 bitten geniş `uN`/`iN` hedefi
  (`a_cast_to_an_integer_type_wider_than_64_bits_cuts_and_wraps`; koşul
  kalktı, bu adlar ayrıştırıcıdan argümansız gelir).
