# ADR-0171: RTL IR'nin Kararları ve Aşama 1'in İlk Adımı — Tip Denetiminin Sabit Değerleri `CheckedTypes`'ta, Sabit Gölgesi

> Statü: Kabul edildi — 2026-12-19 (bakımcı kararı)
> İlgili: ADR-0136 (Aşama 1'in gölge biçimi; bu ADR aynı biçimi sabit değere uygular ve RTL IR'nin yerini seçer), ADR-0010 (`volt-lower` CIRCT için yer tutucu olarak kalır; ADR-0010 değişmez), ADR-0141 (tablonun kanalı `CheckedTypes`; Karar 5'in "varsayılan yok" kuralı ikinci PR'da sabit değere uygulanır), ADR-0167 (sabit değerlendirmenin anlamı; tasarım notunun §10.5 sorusunun cevabı ve tek değerlendiricinin kuralları), ADR-0172 (§5'in bilinen boşluğu: blok içi `for` her değerle denetlenir, tablonun anahtarı değişmez, yineleme başına değer tabloya girmez), ADR-0182 (§5'in bilinen boşluğu kapanır: tablo blok içi `for`'un her yinelemesindeki değeri ifade ve yineleme zinciriyle taşır, #644), ADR-0183 (§6'nın adım adım geçişi: okuma yeri başına, sırası ve ortak değerlendiricinin izin listesi), ADR-0186 (Aşama 2'nin ilk adımı: `volt-ir` crate'i, bildirimler, doğrulayıcı ve IR gölgesi), ADR-0194 (sabit gölgesi fuzz'da kâhin olarak önerilir), ADR-0197 (literal ağacının değeri ve sığmayan ağaçta E2010, #793)
> Issue: #422 (sabit kısmı; bu PR "Refs #422", kapatmaz); gölgenin bilinen boşluğu #631, (b1) #632
> Tarih: 2026-12-09 (bakımcının §10 kararları 2026-12-08)
> Etkilenen: `crates/volt-ast/src/checked.rs` (YENİ: `CheckedConst`, `CheckedTypes::insert_const`, `const_value`, `insert_enum_codes`, `enum_codes`), `crates/volt-hir/src/consteval.rs` (YENİ: `index_values`, `values`, `def_value`), `crates/volt-hir/src/typeck/mod.rs` (`TypeckResult::consts`, `enum_codes`), `crates/volt-hir/src/typeck/checked.rs` (`checked_const`), `crates/volt-hir/src/typeck/enums.rs`, `crates/volt-hir/src/typeck/literal_fold.rs` (`note_literal_values`), `crates/volt-hir/src/typeck/instance.rs`, `crates/volt-sv-emit/src/const_shadow.rs` (YENİ, yalnız `const-shadow` özelliğinde), `crates/volt-sv-emit/src/{expr,lib,const_array,enums,builtin_data}.rs` ve `structs/{mod,value}.rs` (okuma yerlerinin kaydı, özellik kapalıyken boş), `crates/volt-sv-emit/Cargo.toml` ve `crates/volt-driver/Cargo.toml` (özellik ve dev-dependency), `crates/volt-driver/tests/const_shadow_tests.rs` (YENİ), `docs/design/rtl-ir-taslagi.md` (§10'a karar satırları)
> DOKUNULMADI: üretilen SV, SVA, SDC, XDC ve sürücüler; tanılar ve metinleri; `docs/spec/`; kitap

## Sorun

SV üreticisi bir sabitin değerini kendi değerlendiricisiyle (ORTAK
`volt_ast::const_eval`, `literal_value`, `shift_amount`'un kendi kesmesi)
bulur ve donanıma o değeri yazar. Volt'taki anlamı ise tip denetiminin
(TD) `ConstEvaluator`'ının değeridir (ADR-0167). İki değerlendirici
ayrışınca sonuç ya sessiz bir yanlış (#490, #500) ya da TD'nin kabul
ettiği girdinin üreticide E0003/E2005 ile durmasıdır (#422, #498).
`docs/design/rtl-ir-taslagi.md` §8 Aşama 1, ayrışmayı değerlendiricilerden
birini kaldırarak kapatmayı önerir; önce ne kadar ayrıştıklarını ölçmek
gerekir. ADR-0136 Aşama 1 genişlik için bunu "gölge" ile yaptı; sabit
değer için gölge yoktu. TD'nin hesapladığı değerler de arka uçlara
ulaşmıyordu: `CheckedTypes` genişlik ve işareti taşıyordu, sabit değeri
taşımıyordu.

## Karar

### 1. RTL IR'nin açık soruları (tasarım notu §10)

Bakımcının 2026-12-08'deki kararları; tasarım notunun §10'unda her
sorunun altında bu ADR'ye bağlanır.

1. **IR'nin yeri (§10.1).** IR'nin tipleri ve kurucusu yeni bir crate'te
   durur (adı uygulayan PR'da kesinleşir, ör. `volt-ir`). `volt-lower`
   CIRCT için yer tutucu olarak kalır; ADR-0010 değişmez. §10.2'nin
   (`volt-lower`'ın geleceği, #98) cevabı da budur: kurucu olmaz,
   kaldırılmaz.
2. **Sabit değer gösterimi (§10.3).** i128 kalır. Keyfi genişlikte
   tamsayı ve (genişlik, bit deseni) çifti şimdilik yoktur; #207'nin
   sınırı (128 bit üstü sabit) bugünkü tanısıyla kalır.
3. **Tek değerlendirici (§10.4).** TD'nin `ConstEvaluator`'ıdır. Yeni bir
   ortak modül ya da IR kurucusunda ikinci bir değerlendirici yazılmaz;
   arka uçlar onun sonucunu tablodan okur.
4. **`as`'ın sabitteki anlamı (§10.5).** ADR-0167 Karar 2 cevaplar: `as
   uN` sabit değerlendirmede de 2^N modunda keser ve her denetim kesilmiş
   değeri görür. Bu ADR yeni bir kural koymaz.
5. **Gölgenin bulduğu yeni ayrışma (§10.15).** Her yeni (a) ayrışması bir
   issue alır; sessiz yanlışsa ADR-0100'ün sessiz yanlış istisnası ve
   üç günlük düzeltme penceresi uygulanır. Gölge testi ilerler: ayrışma
   bilinen listeye issue numarasıyla (issue henüz yoksa "issue bekliyor"
   notuyla) girer, geçiş bütünüyle durmaz. Yalnız o bilgi (o okuma yerinin
   değeri) issue kapanana kadar IR'ye taşınmaz.

Öteki §10 soruları (6–14) açık kalır.

### 2. Tablo: tip denetiminin sabit değerleri `CheckedTypes`'ta

`CheckedTypes` (ADR-0141'in kanalı) sabit değeri de taşır:

```rust
pub enum CheckedConst { Int(i128), Bool(bool), Variant(i128) }
CheckedTypes::const_value(expr: Idx<Expr>, span: Span) -> Option<CheckedConst>
CheckedTypes::enum_codes(name: Span) -> Option<&[i128]>
```

- **Anahtar** kök AST'nin ifade indeksi ve aralığıdır; aralık tutmazsa
  cevap yoktur (genişlik tablosu gibi: fn açılımının ve struct
  indirgemesinin kopya AST'sindeki aynı indeksli başka düğüm yanlış değer
  almaz). Kopya düğüm tabloyu kökü üzerinden okur: aynı indeks ve aralık
  (kopya kökün düğümüyse), `InlineNotes::origins` (fn açılımının kendi
  kurduğu düğüm) ve `StructNotes::const_leaves` (toplu sabit yaprağı,
  #600). Bu PR'da kökleri gölge testi çözer; ikinci PR'da üretici.
- **Değer tipi** i128'dir (§1.2). `ConstValue`'nun türleri en az biçimde
  taşınır: `Int` değeri, `Bool` (sabit `bool` ve karşılaştırma sonucu),
  `Variant` enum varyantının kodu (`ConstValue::EnumVariant`'ın
  `discriminant`'ı). Dizi, demet ve struct değeri tabloya girmez: üretici
  onları elemanlarıyla okur ve her elemanın ifadesinin kendi değeri
  vardır. `CheckedConst::as_int` üreticinin okuduğu tamsayıyı verir
  (`Bool` 0/1, `Variant` kodu).
- **Enum kodlaması** enum'un adının aralığıyla tutulur: TD'nin geçerli
  bulduğu her düzenin kodları (`typeck/enums.rs`, ORTAK
  `enum_layout::layout`'un TD'nin değerlendiricisiyle sonucu).
- **Kim yazar.** `volt-hir` değerlendirdiği her sonucu yazar; tablo
  hesap yapmaz. Kaynaklar:
  - `ConstEvaluator`'ın ifade önbelleği (`const_eval`, `try_const_eval`
    aynı önbelleğe yazar);
  - sabitten seçimin indeks kipindeki değerleri (ADR-0167 Karar 6; önbelleğe
    girmez, `index_values`'ta tutulur);
  - literal aritmetiği (`literal_fold`, #144): değişkensiz literal ifadenin
    her alt düğümü;
  - yerleşik primitiflerin sabit argümanı (`builtin_const_arg`);
  - `const` adının her kullanımı, tanımın değeri (const-eval.md §3, `Path`
    kolu).
  `ConstValue::Error` yazılmaz.

### 3. Sabit gölgesi (ADR-0136 §4'ün biçimi)

- `volt-sv-emit`'in `const-shadow` cargo özelliği yalnız `volt-driver`'ın
  dev-dependency'sinde açılır (resolver 2: `volt` ikilisinde kapalı).
  Özellik kapalıyken kayıt kodu derlenmez.
- Kayıt iş parçacığına yereldir ve yalnız `const_shadow::record`
  içinde etkindir. Her okuma; AST'nin adresini, ifade indeksini, aralığı,
  türü, fn açılımının kökenini, okuma yerini
  (`#[track_caller]` ile çağıranın dosyası ve satırı ya da açık bir ad) ve
  üreticinin değerini yazar. Enum kodlamasının okunması ayrıca yazılır.
- Okuma yerleri: `eval_const` ve bütün çağıranları, `fold_literal_arith`
  (`literal_value`'yu kapsar), `shift_amount`'un `as` yolu,
  `fold_const_path`'in döngü kolu, `const_array_element(s)`,
  `structs::const_int` (üst düzey kapsam; `structs/value.rs` aynı
  fonksiyonu çağırır), `sig_of_typeref`'in ORTAK `const_eval::width`'i,
  `enum_layout` ve `builtin_data`'nın enum kodları.
- **Test** (`crates/volt-driver/tests/const_shadow_tests.rs`):
  `shadow_corpus`'un yükleyicisiyle derlemin her birimi (`tests/ui`,
  `tests/fixtures`, `tests/real_bugs`, `examples`, `templates`, `demo`,
  kitap blokları) üç SVA kipinde (`None`, `Separate`, `Immediate`; `prev(x,
  N)`'in N'i kontratta okunur) kayıtlı ve kayıtsız üretilir; SV ve SVA
  metni aynı olmalıdır. Her okuma tablonun değeriyle karşılaştırılır:
  - **uyuşan**, **iki taraf da değersiz** (sinyal, çalışma anı değeri);
  - **(a)** iki taraf değer verir, farklı;
  - **(b1)** üretici değer verir, tablo vermez;
  - **(b2)** tablo değer verir, üretici vermez: üretici E0003/E2005 ile
    reddeder ya da ifadeyi SV'ye yazar (SystemVerilog hesaplar);
  - **bilinen boşluk**: tablonun, issue'su açık bir eksiği (blok içi
    `for` değişkeni, #631);
  - **(c)** dilin tanımladığı fark, kuralıyla (`C_RULES`);
  - **kökü yok**: kopya düğüm köke eşlenemedi.
  Tablo `--nocapture` ile yazılır (sınıf, okuma yeri başına sayılar,
  her (a)/(b)/(c)/boşluk bulgusu yeri ve iki değeriyle).
- **Karar** (`verdict`): bilinen listede (`KNOWN_A`, her girdi bir issue)
  olmayan (a) testi düşürür; listede olmayan (c) gerekçesi düşürür; bir
  (b), bilinen boşluk ya da "kökü yok" sayısı bu PR'ın ölçümünü (`LIMITS`,
  nedenleri ve issue'larıyla) geçerse düşer. Hata metni ADR-0125'in biçimindedir: ne oldu, neden, ne
  yapılabilir. Sayılar sonraki PR'larda yalnız düşer.
- İkinci test (`the_refused_constant_forms_of_issue_422_have_a_table_value`)
  #422'nin derlemde bulunmayan reddedilen biçimlerini (§6) satır içi
  kaynaklarla sınar: üretici okur ve reddeder, tablo spec'in değerini verir.

### 4. Okuma yerlerinin envanteri

Tasarım notunun §2.3 ve §2.4 tablolarıyla karşılaştırma; sayılar
derlemde üç kipte, tekrarı ayıklanmış karşılaştırmadır (uyuşan /
değersiz / (a) / (b1) / (b2) / (c) ya da bilinen boşluk / kökü yok,
yalnız sıfır olmayanlar). O sütunda `is_selectable_base`'in 2'si (c)'dir
(fn parametresi), ötekiler bilinen boşluktur (blok içi `for` değişkeni,
#631). "TD" sütunu tablonun o değeri hangi hesaptan aldığıdır.

| Okuma yeri | Notta | TD (tablonun kaynağı) | Derlemde |
|---|---|---|---|
| `eval_const` (`expr.rs`), aşağıdaki çağıranların ortak yolu | §2.3 | `ConstEvaluator` önbelleği (`const_eval`, `try_const_eval`), indeks kipi, `const` adı | çağıranlarda |
| `fold_literal_arith` (`literal_value`, `literal_op` içinde) | §2.3 | `literal_fold::eval_literal` (check kipi) | 12 / 668 / – / 1 / 82 / 1 / 9 |
| `shift_amount` (`eval_const` yolu) | §2.3 | önbellek | 22 / 8 |
| `shift_amount`'un `as` yolu (kendi kesmesi) | §2.3 | önbellek (`eval_cast`, ADR-0167 Karar 2 keser) | derlemde görülmedi |
| `fold_const_path` → `write_const_value` | §2.3 | `const` adı | 157 / – / – / 2 |
| `fold_const_path`'in döngü kolu | (yok) | yok (bilinen boşluk, #631) | boşluk 2 |
| `match_arm_label` (`lib.rs`) | §2.3 | önbellek | 7 / – / – / – / 1 |
| `for_bounds` (`generate.rs`) | §2.3 | önbellek | 65 / 1 |
| `prev_depth` (`past.rs`) | §2.3 | `prev(x, N)`'in literali (`synth_call`) | 20 |
| `const_array_element(s)` | §2.3 | önbellek | 17, 14 |
| `try_emit_const_array_index` (`eval_const`) | (yok) | önbellek | 14 / 6 / – / – / – / 16 |
| `structs::const_int`, `structs/value.rs` | §2.3 | önbellek | 9 |
| `builtin_data.rs` (enum kodu) | §2.3 | `enum_codes` | kodlarda |
| `enum_layout` (`enums.rs`), kodlama tablosu | §2.4 | `enum_codes` (TD'nin `enum_layout::layout`'u) | kodlar 43 / 2 / – / – / 1; değerler 10 / – / – / – / 1 |
| `arm_cover` (`enums.rs`) | §2.4 | önbellek | 7 |
| `refuse_unfoldable_enum` (`enums.rs`) | (yok) | önbellek | 9 / – / – / – / 1 |
| `sig_of_typeref`'in ORTAK `const_eval::width`'i (`lib.rs`) | (yok) | önbellek (tip konumu) | 233 / – / – / – / – / – / 35 |
| `builtin_inst_info` (`builtin_prim.rs`) | (yok) | `builtin_const_arg`'ın literali | 70 |
| `array_reg_sig`, `lvalue_sig` (`lib.rs`) | (yok) | önbellek | 210, 16 |
| `comparison_ctx` (`let_width.rs`) | (yok) | önbellek | 33 / 1 |
| `emit_plain_text` (`expr.rs`) | (yok) | önbellek, `const` adı | 1451 / 23 / – / – / 31 / 32 |
| `index_width_mismatch` (`expr.rs`) | (yok) | önbellek, indeks kipi | 363 / 25 / – / – / 20 / 46 / 15 |
| `is_selectable_base` (`expr.rs`) | (yok) | önbellek | 53 / 1845 / – / – / – / 2 / 104 |
| `own_width` (`expr.rs`) | (yok) | önbellek | 376 / – / – / 2 / – / – / 224 |
| `select_from_value`, `part_select_from_value` (`expr.rs`) | (yok) | indeks kipi | 106 / – / – / 2; 9 / 1 |
| `sized_index` (`expr.rs`) | (yok) | indeks kipi | 37 / 16 / – / – / – / 46 / 6 |
| `width_dependent` (`expr.rs`) | (yok) | önbellek | 2 / 78 / – / – / 1 |
| `packed_view` (`expr.rs`) | (yok) | – | kökü yok 25 |

**Notta olup bu tabloda sabit okuması olmayan satırlar** (fazla satır):
`enum_sig`, `enum_variant_sig`, `enum_of_expr` (§2.4) tip ve genişlik
okur, sabit değer okumaz; `dead_arms`, `enum_match_plan` `arm_cover`'ın
sonucunu kullanır; `refuse_unresolved_enum_const` adı çözer. §2.3'ün
"Kaydırma miktarı" satırının "TD Cast kolu (kesmez)" sütunu ADR-0167
Karar 2'den beri eskidir: TD de keser.

**Notta olmayan satırlar** (eksik satır): yukarıda "(yok)" yazanlar.
Çoğu `eval_const`'ın, notun §2.3'ünde tek satırda sayılan çağıranlarıdır;
ayrı sayılmaları ikinci PR'ın her yerin değerini hangi kararda (katlama,
genişlik, indeks, seçim) kullandığını görmesi içindir. ORTAK
`const_eval::width` (`sig_of_typeref`) ve `builtin_inst_info`'nun
literal okuması `eval_const`'tan geçmez. Gölgede olmayan, bilerek dışarıda
kalanlar: `unfoldable.rs` (yalnız tanının nedenini yazar, değeri
kullanılmaz), `sim.rs`/`sim_width.rs`'in genişlik okuması (genişlik
gölgesinin port testi sınar), ORTAK `struct_signals` (üretici dışı, §10.6).

### 5. Bu PR'ın sonuçları

Ölçüm `main` 0890e78e üstünde, 2026-12-09.

| Sınıf | Gerekçe | Sayı |
|---|---|---|
| uyuşan | aynı değer / aynı enum kodları | 3356 / 43 |
| iki taraf da değersiz | | 2672 / 2 |
| (a) | iki değer farklı | **0** |
| (b1) | tablo değer vermiyor (#632) | 7 |
| (b2) | üretici değeri SV ifadesi olarak yazıyor | 135 |
| (b2) | üretici reddediyor (E0003/E2005) | 2 |
| (b2) | üretici enum'u kodlamıyor | 1 |
| bilinen boşluk | blok içi `for` değişkeni, #631 | 143 |
| (c) | fn parametresi (ADR-0081) | 2 |
| kökü yok | kopya düğüm | 418 |

Derlem: 582 dosya ve 27 kitap bloğu; 443 birim karşılaştırıldı (üreticinin
hata verdiği 63 birim dahil: bugünkü E0003/E2005'ler (b2) olarak
sayılır); tip denetiminin hata verdiği 136, ayrışmayan 27, import'u
çözülmeyen 1 ve okunamayan 2 dosya atlandı. Üç kipte 26 565 okuma, tekrarı
ayıklanınca 6 735 karşılaştırma; kopya düğümlerden 1 468'i aynı indeks ve
aralıkla, 80'i fn açılımının kökeniyle köke eşlendi; 46 enum kodlaması.
Sayılar koşudan koşuya aynıdır (kopya AST'nin adresi anahtarda yoktur).

**(a) listesi boştur.** Derlemde üreticinin katladığı her değer TD'nin
değeriyle aynıdır.

**(b1)**, hepsi literal; üreticinin değeri spec'in değeridir, donanım
yanlış değil, tablo eksik (issue #632):

- `tests/ui/pass/604_narrowing_cast_width_dependent.volt:63`, `~K[7:6]`'nın
  sınırları `7` ve `6` (`own_width`, `select_from_value`; 4 okuma): TD
  `~`'nin işlenenini değerlendirir, sonra `publish_bit_not_operand_types`
  `forget` ile önbellekten siler. Donanım: `x >> (~K[7:6] as u2)` = `x >>
  1` ve `b[~K[7:6]]` = `b[1]`; `narrowing_cast_yosys_tests.rs` CI'da
  Verilator'da ve sby'da sınar; bu PR'da Docker'da Verilator 5.054 ile
  `volt test` (dal ve 0.1.15 aynı: 45, true).
- `tests/ui/pass/600_aggregate_const_leaf_values.volt:56` ve `:61`,
  değerlendirilmeyen `if`/`match` kolundaki `P { a: 0 }`'ın `0`'ı
  (`write_const_value`; 2 okuma): TD alınmayan kolu değerlendirmez;
  üretici iki kolu da SV'ye yazar (`(9'd255 + 9'd1 > 9'd255) ? 8'd64 :
  8'd0`), SystemVerilog alınan kolu seçer. Donanım 64
  (`aggregate_const_leaf_tests.rs` CI'da; bu PR'da Docker'da dal ve
  0.1.15 aynı).
- `tests/fixtures/parity/p04_cast_width_unknown.volt:5`, `(1 + 2) as u8`'in
  `1 + 2`'si (`fold_literal_arith`; 1 okuma): `literal_fold` yalnız check
  kipinde değerlendirir, `as`'ın işleneni synth kipindedir. Üretici aynı
  birimde E2005 verir; donanım yoktur.

**(c) kuralı.**
- *fn parametresi.* ADR-0081: fn açılımı parametreyi çağrının argümanıyla
  değiştirir; değer çağrı yerine bağlıdır, fn gövdesinin kök düğümüne
  değil.

**Bilinen boşluk: blok içi `for` değişkeni (#631).** Bu satır dilin
tanımladığı bir fark değildir. Üretici `on`/`comb` içindeki `for`'u açar
ve değişkenin her yinelemedeki değerini yazar (ADR-0041); tip denetimi
döngüyü açmaz, gövdeyi değersiz değişkenle bir kez denetler. ADR-0149
Karar 6 ise açılan döngünün değişkeniyle kurulan ifadenin değerinin tip
denetiminde bilinmesini ve denetlenmesini ister (`i = 0` için `i - 1`
E2024). Bu eksik sessiz yanlış #631'in köküdür: `x >> (i - 2)` E2024,
`r[i - 1]` E2006 almıyor. #631'in düzeltmesi tip denetimine yineleme
başına değer verdiğinde bu satır düşer. Tablonun anahtarı (ifade indeksi)
bir düğüme bir değer taşır; o düzeltmenin değeri nasıl yazacağı (ör.
yineleme başına anahtar) ikinci PR'da ya da #631'in PR'ında karara
bağlanır.

**(b2), SV ifadesi.** Üretici `K as u3`, `K[7:6]`, `~B`, `K - 1` gibi
sabit ifadeleri katlamaz, SV'ye ifade olarak yazar; SystemVerilog aynı
değeri hesaplar. Enum tipli sabit adı (`match` etiketinde) ADR-0074'e göre
varyant adıyla yazılır. Bunlar ret değildir; ikinci PR bu yerleri
tablodan okursa SV metni değişir (değer aynı kalır, ADR-0122'nin değer
korumalı düzeltmesi).

### 6. İkinci PR'ın tanımı (Aşama 1'in geçişi)

**Ne değişir.** `eval_const` tablodan okur (kopya düğüm kökü üzerinden,
§2); tablo cevap vermezse ORTAK değerlendiriciye düşmez, bugünkü tanısını
verir (ADR-0141 Karar 5). `fold_literal_arith`/`literal_value` ve
`shift_amount`'un kendi kesmesi kalkar; `const_array_element(s)`,
`structs::const_int` ve enum kodlaması (`enum_layout`, `builtin_data`)
tablodan okur. Bugün ifadeyi SV'ye yazan yerler (§5 (b2) SV ifadesi)
yazmaya devam eder: ikinci PR yalnız bugün katlanan ya da reddedilen
okumaları tabloya bağlar.

**Katı ölçüt** (geçişten önce, gölgede):
- (a) = 0 ve `KNOWN_A` boş;
- (b1) = 0: TD her değeri yazar (§5'teki üç boşluk kapanır: `~`
  işleneninin `forget`'i değeri tablodan silmez, değerlendirilmeyen `if`
  kolundaki toplu sabit yaprağı, `as` işlenenindeki literal aritmetiği);
- "kökü yok" = 0: struct indirgemesinin kurduğu düğümler ve kökeni
  yazılmamış fn açılımı kopyaları köke eşlenir;
- bilinen boşluk = 0: blok içi `for` değişkeninin değeri tablodadır (#631
  kapanmış ve tablo yineleme başına değeri taşıyor); kapanmadıysa geçiş o
  okumalarda (döngü değişkeniyle kurulan ifadeler) bekler (§1.5);
- (b2) "reddediyor" = 0 ve §3'ün ikinci testi ters döner (üretici
  reddetmez, tablonun değerini yazar);
- derlemde çıktı bayt bayt aynıdır; fark yalnız bugün E0003/E2005 alan
  girdilerdedir.

**Kalkan E0003/E2005 biçimleri** (TD kabul ediyor, tablo değeri biliyor;
değerler spec'ten):

| Biçim | Bugün | Tablonun değeri |
|---|---|---|
| tip genişliğinde `clog2(N)`, `~K`, `K as u8` (`bits<clog2(N)>`) | E2005 | 4, 5, 4 |
| dizi uzunluğunda `clog2(N)` (`[u8; clog2(N)]`) | E2005 | 4 |
| `const` öğesinde `clog2(16)`, `300 as u8`, `~K` | E0003 | 4, 44, 250 |
| enum varyant değerinde `5 as u8` (ADR-0167 Karar 7'nin E0003'ü, #498) | E0003 | 5 |
| struct sabitinin alanında `clog2(16)` (#600'ün E0003'ü) | E0003 | 4 |
| indekste ve kaydırma miktarında `clog2(16)` | E0003 | 4 |

Kalkmayan: değer konumundaki fonksiyon çağrısı (`a + clog2(16)`, E0003
"function calls inside expressions"): TD onu sabit olarak değerlendirmez,
üretici sabit okumaz; ayrı bir konudur.

**ADR-0100 sınıfı.** Önceden reddedilen girdiyi kabul eder; önceden
derlenen tasarımın çıktısı değişmez, yeni tanı kodu yoktur. "Behavior
changes"te "accepted input that was rejected" olarak yazılır. Son hane mi
orta hane mi olduğu (açık hatanın düzeltmesi mi, yeni destek mi)
bakımcının kararıdır.

## İlke denetimi

- **Tek kaynak (ADR-0136, ADR-0137).** Tablo `volt-hir`'in değerlendirdiği
  sonucu taşır, kendi hesabını yapmaz; ikinci PR ORTAK değerlendiriciyi
  üreticiden çeker.
- **Çıktı değişmez.** Kayıt metni değiştirmez (her birim üç kipte kayıtlı
  ve kayıtsız üretilir); main ve dalın ikilileri derlemde bayt bayt aynı
  çıktı verir.
- **Kullanıcıya açık değişiklik yok:** tanı, seçenek, yazım, `Volt.toml`
  anahtarı eklenmez.

## Doğrulama

- `cargo test -p volt-driver --test const_shadow_tests -- --nocapture`:
  sınıf tablosu, okuma yeri başına sayılar ve bulgular.
- `verdict`'in birim testleri: yeni (a) ADR-0125'in üç parçasıyla düşer;
  listede olmayan (c) düşer, listedekiler düşmez; sınırı aşan ve sınırı
  yazılmamış (b) ya da bilinen boşluk düşer.
- Tablonun birim testleri: `volt-ast` (`const_value`'nun aralık şartı,
  `as_int`, `enum_codes`) ve `volt-hir` (önbellek, indeks kipi, literal
  aritmetiği, yerleşik argüman, `const` adı, `bool`, enum sabiti, enum
  kodları, çalışma anı değeri yok).
- Çıktı karşılaştırması: main ve dalın ikilileri `tests/ui`,
  `tests/fixtures`, `tests/real_bugs`, `examples`, `templates`, `demo` ve
  kitap blokları üzerinde `volt check --format json` ve `volt build
  --single-file --emit=sva,sdc,xdc,rust,c,regmap`.

## Sınırlar

- Gölge yalnız derlemi görür; derlemde olmayan biçimin ayrışması
  görünmez. #422'nin reddedilen biçimleri bu yüzden ikinci testte satır
  içi sınanır.
- Okuma yeri `#[track_caller]`'ın satırından fonksiyon adına test
  tarafında çevrilir (üreticinin kaynağı okunur); satır taşınırsa ad
  değişmez, fonksiyon yeniden adlandırılırsa tablo yeni adı yazar ve
  `SITES` listesi testi düşürür.
- Kopya düğümlerin bir kısmı köke eşlenmez ("kökü yok"); bunlar
  karşılaştırılmaz, sayılır.
- ORTAK `const_eval`'ın üretici dışındaki çağıranları (`bit_width`,
  `struct_signals`, test dili, LSP) bu ADR'nin kapsamında değildir
  (§10.6, açık).

## Reddedilenler

- **Tabloda `ConstValue`'nun kendisi.** `volt-ast`, `volt-hir`'e bağlı
  değildir (ADR-0005); dizi ve struct değerini taşımak üreticinin bugünkü
  okumalarına bir şey katmaz.
- **Tablonun eksik değeri kendisinin hesaplaması.** Tek değerlendirici
  kuralını bozar (§1.3).
- **Gölgeyi `eval_const`'ın içine koymak.** Aynı ifadeyi farklı amaçla
  okuyan yerler (genişlik kararı, indeks, katlama) ayrılmaz; ikinci PR'da
  hangi yerin tablodan okuyacağı okuma yeri başına sayılarla seçilir.
