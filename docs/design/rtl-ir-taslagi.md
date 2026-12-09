# RTL Ara Temsili (IR) — Tasarım Notu

> Statü: Tasarım notu — bağlayıcı değil. ADR-0136 §3'teki ara temsil kararına girdidir; o kararı vermez. Kod, ADR ve spec değişikliği getirmez.
> İlgili: ADR-0136 (§3: ara temsilin yeri; #407'nin aşamaları), ADR-0137 (anlamsal bilginin tek kaynağı), ADR-0139 (değer kümesi, kodlama ve zaman modeli ayrı taşınır), ADR-0141 (`CheckedTypes`: "bu IR değildir"), ADR-0150 (saat kimliği tablosu), ADR-0151 (reset değeri; iki sabit değerlendiricinin ayrışması), ADR-0010 (`volt-lower` yer tutucusu, CIRCT ertelendi), ADR-0005 (crate sınırları)
> Issue: #98, #407
> Tarih: 2026-11-30, `main` 40980640 (Volt 0.1.8) üzerinde. Satır numaraları o günün kodundandır; her satır fonksiyonun `fn` satırını gösterir.

## 1. Amaç ve statü

Bu not, Volt'un SV üreticisinin bugün AST'den yazmasının yerine bir RTL ara
temsilinden (IR) yazmasının ne kazandıracağını, ne kadara mal olacağını ve
hangi sırayla yapılabileceğini ölçerek yazar. Bağlayıcı değildir.

**Beslediği karar.** ADR-0136 §3: ara temsilin yeri (A `volt-lower`, B yeni
crate, C `volt-hir` içinde modül) bakımcının kararıdır ve Aşama 3'ten önce
verilmelidir. ADR-0139 §3 o karara bir gereksinim ekledi: değer kümesi,
kodlama ve zaman modeli ayrı taşınır. Bu not o kararın ADR'sine şunları
verir: bugünkü durumun ölçümü (§2), sessiz yanlışların kök nedeni (§3),
gereksinim listesi (§4), seçenekler ve bir öneri (§5), bir veri yapısı
taslağı (§6), doğrulayıcının kuralları (§7), göç aşamaları (§8), ölçütler
(§9) ve bakımcının cevaplaması gereken sorular (§10).

**Vermediği kararlar.**

- IR'nin crate'i, adı ve `volt-lower`'ın geleceği (#98). Not bir öneri
  yazar; karar ADR'nin.
- Dilin anlamı. Hiçbir aşama dili ya da tanıları değiştirmez; her aşama
  üretilen çıktının bayt bayt aynı kalmasıyla kabul edilir (ADR-0136 §1).
  Bir aşamanın bulduğu sessiz yanlış kendi issue'su ve ADR-0100'ün koşuluyla
  düzeltilir.
- Sabitlerin değer gösterimi (i128 mi, keyfi genişlik mi), `as`'ın sabitteki
  anlamı gibi sabitler ailesinin anlam soruları (#422, #490, #491, #498,
  #500). Not onların IR'ye göre sırasını önerir (§8).
- CIRCT (ADR-0010). IR, CIRCT'e bir gün indirilebilecek bir katman olabilir;
  bu not ona bağlanmaz.

## 2. Bugünkü durum, ölçülerek

Kaynak: `docs/design/tek-yerde-bilgi-envanteri.md` (2026-11-24, `main`
2bff047d; aşağıda "TY-env") ve `docs/design/ikili-varsayimlar-envanteri.md`
(2026-11-25, `main` 2503284d; "İV-env"). Aşağıdaki satırlar o iki envanterin
SV üretimi satırları bugünkü koda yeniden bağlanarak (satırlar açılıp
okunarak) ve envanterlerin kaçırdıkları eklenerek kuruldu. Bir satır bir
envanter satırının tekrarıysa not sütunu ona gönderme yapar ve kısalır.

Kısaltmalar envanterlerle aynıdır: **TD** tip denetimi ve alan çıkarımı
(`volt-hir`), **ORTAK** `volt-ast`'teki yardımcılar. Yollar aksi
yazılmadıkça `crates/volt-sv-emit/src/` (üretici) ve `crates/volt-hir/src/`
(TD) altındadır. **Okuma** sütunu: **T** üretici TD'nin cevabını tablodan
(`CheckedTypes`) okur; **K** kendisi hesaplar (ORTAK bir yardımcıyla
hesaplasa da); **Kr** karma.

### 2.0 Özet sayılar

| Ölçü | Bugün | Nasıl sayıldı |
|---|---|---|
| Üreticinin kendisi hesapladığı bilgi satırı (§2.1–2.8) | 83 satır: K 76 (9'u ORTAK yardımcıyla), Kr 3, T 4 | aşağıdaki tabloların satırları |
| `CheckedTypes`'ı okuyan üretici fonksiyonu | 6: `let_width.rs:361` `checked_trit_range`, `:386` `checked_trit`, `:404` `checked_trit_sig`, `:417` `checked_value`; `past.rs:80` `prev_sig`, `:102` `prev_arg_value` | grep |
| TD'nin `DomainResult`, `DefTypes` ya da `port_class`'ını okuyan üretici satırı | 0 | grep |
| Üreticinin kendi verdiği tanı kodları | 18 kod, test dışında 49 yer; E2005 ve W5001 yalnız üreticide | grep, test modülleri hariç |
| Sabit değerlendirici (derleyicide) | 8 (§2.9) | İV-env "Dağınık bilgiler" 2, bugün yeniden sayıldı |
| `volt-sv-emit/src` | 37 dosya, 18 502 satır; `[dependencies]` `volt-ast`, `volt-span`, `volt-diagnostics` | `wc -l`; `crates/volt-sv-emit/Cargo.toml` |
| `struct Emitter` | 41 alan (`lib.rs:882`–`986`); `emit_module` başında 14 `.clear()` (`lib.rs:1086`–`1100`) | okuma |
| `unreachable!` (üretici) | 10 çağrı; 6'sı "flop_audit reddeder" sözleşmesi (`lib.rs:177`, `227`, `231`, `839`, `1993`, `2074`) | grep |
| Genişlik gölgesi (ADR-0136 Aşama 1) | katı: (a) = 0, (b) = 0, (c) dört kuralla sınırlı (`width_shadow_tests.rs`) | test |
| AST kopyasından gelen, kökle eşleşmeyen ifade | 699 (ADR-0136 §5, 2026-11-24 koşusu) | ADR'den; bugün yeniden koşturulmadı |

### 2.1 Sembol tablosu, kapsam, ad çözümü

| Bilgi | Üretici | TD karşılığı | Okuma | Ayrışma, issue |
|---|---|---|---|---|
| Modül sembol tablosu (`symbols: HashMap<String, Sig>`) | `lib.rs:1084` `emit_module` (alan `lib.rs:888`) | `typeck/mod.rs:270` `compute_def_type`; `typeck/stmt.rs:85` `handle_reg`, `:116` `handle_let` | K | adla anahtarlı; TD `DefId` ile |
| Dizi register'ı `symbols`'ta **eleman** imzasıyla, uzunluğu ayrı (`array_dims`) | `lib.rs:1164`–`1166` (`emit_module` içinde); `expr.rs:291` `own_width` | `ty.rs:352` `bit_width` (eleman × uzunluk) | K | **#443** (açık): `r <= arr`, `all = r` Verilator'da red |
| Paketli dizi tablosu | `lib.rs:2444` `signal_sig` | `ty.rs:352` | K | ADR-0056 |
| Esnek `let`'in alt ucu (`flex_lets`) | `lib.rs:1454` `emit_body`; `match_expr.rs:45` `ProcLocal` | `typeck/width.rs:73` `flex` | K | |
| Trit sinyal kümesi | `trit.rs:22` `is_trit_typeref`, `:41` `note_trit` | `Ty::Trit` | K | İV-env b.E |
| Enum sinyal tablosu | `enums.rs:66` `note_enum_signal` | `Ty::Enum` | K | |
| Ad çözümü (kök yollar, döngü değişkenleri, const'lar) | `scope.rs:52` `resolve`, `:77` `resolve_block`, `:132` `root_scoped_paths`; `lib.rs:808` `collect_consts` | `resolve/mod.rs:126` `resolve_unit` | K | #128 |
| `prev`'i adından tanıma | `past.rs:42` `is_prev_call` | `typeck/synth.rs:187` `synth_call` (`DefKind::Builtin(Prev)`) | K | envanterlerde yok |
| `sync`/`sync3`'ü adından tanıma, aşama sayısı | `lib.rs:237` `is_sync_call`; `lib.rs:1818` `try_emit_sync_bridge` | `typeck/synth.rs:187` | K | envanterlerde yok |

### 2.2 Genişlik ve işaret

TY-env §1'in "SV üretimi" tablosunun satırları bugün de kendi hesabıdır;
değişenler #413, #463 ve #468'in tablodan okuduklarıdır.

| Bilgi | Üretici | TD karşılığı | Okuma | Ayrışma, issue |
|---|---|---|---|---|
| Kaba genişlik | `expr.rs:284` `width_of` → `:291` `own_width` | `typeck/synth.rs:21` `synth` | Kr (Trit literali ve `prev()` tablodan) | TY-env §1; #407 gölgesi |
| Literal soneki | `expr.rs:1984` `suffix_sig` | `typeck/synth.rs:649` `suffix_ty` | K | TY-env §1 (kopya) |
| Yerleşik primitif portu | `expr.rs:439` `builtin_field_sig` | `typeck/instance.rs:129` `builtin_port_type` | K | TY-env §1 (kopya) |
| Kullanıcı örneğinin portu | `instance.rs:136` `user_field_sig` | `typeck/select.rs:351` `field_result` | K | envanterlerde yok |
| Literalin bağlam genişliği, yazımı | `expr.rs:98` `widen_sig`; `:1882` `fmt_int` | — | K | E2005 yalnız burada |
| İşlenen bağlamı (ADR-0041) | `expr.rs:1179` `emit_binary`, `:1495` `arith_ctx`, `:643` `emit_assigned` | `typeck/check.rs:200` `widen_operands` (hedef tipi tabloya yazar, üretici okumaz) | K | gölgenin (c) "bağlam" kuralı |
| Seçim ve indeks genişliği | `expr.rs:1263`, `:1301`, `:1371` `address_width`, `:1383`, `:1403`, `:1433`, `:1475` | `typeck/select.rs:146` `index_result`, `:195` `range_result`, `:275` `part_select_result` | K | kendi clog2'leri (İV-env 3) |
| `if`/`match` kolları, sınanan | `expr.rs:62` `value_arms`; `match_expr.rs:79` `scrutinee_sig` | `typeck/synth.rs:508` `synth_if`, `:557` `synth_match` | K | #215 (kapandı) |
| Esnek aralık, `+ − * / %` | `let_width.rs:190` `int_range`, `:264` `binary_range`, `:431` `operand_meet`, `:143` `natural_sig`, `:152` `operation_sig`, `:170` `comparison_ctx`, `:76` `untyped_let_sig` | `ty.rs:213` `int_range`; `typeck/binop.rs:53` `arith_of`, `:150` `arith_result`; `typeck/width.rs:28` | Kr (`int_range`'in Trit kolu tablodan) | TY-env §1 (ADR-0025'in kopyası) |
| Trit aritmetiğinin genişliği | `let_width.rs:361` `checked_trit_range`, `:417` `checked_value` | `typeck/checked.rs:20` `checked_types` | **T** | #463, ADR-0145 |
| Trit tipli literal | `let_width.rs:386` `checked_trit`, `:404` `checked_trit_sig` | aynı | **T** | #468, ADR-0148 |
| Bir ifadenin Trit olduğu | `trit.rs:50` `is_trit`, `:114`; `let_width.rs:316` `is_trit_arith` | `typeck/binop.rs:187` `trit_arith_result` | Kr | #467 (şüphe, açık) |
| `Trit ± Trit` = i3 | `trit.rs:134` `trit_sum_sig` | `typeck/binop.rs:187` | K | yalnız `own_width` okur |
| TypeRef → genişlik | `lib.rs:2541` `sig_of_typeref` | `typeck/type_ref.rs:30`; `ty.rs:352` | K | TY-env §1 |
| Port, tel, yaprak, dizi register'ı | `lib.rs:2444` `signal_sig`, `:2470` `port_sig`, `:2643` `leaf_sig`, `:2490` `array_reg_sig` | `ty.rs:352` | K | #443 |
| Sol değer | `lib.rs:2403` `lvalue_sig` | `typeck/stmt.rs:346` `lvalue_type` | K | ters aralıkta 0 ya da sarmış genişlik; yalnız kapısız `emit()`'te ulaşılır (§11, iddia 16) |
| `sync` kaynağı, blok `let`'i | `lib.rs:1770` `emit_let_sync`, `:1803` `sync_source_sig`; `match_expr.rs:484` `emit_block_let` | `typeck/stmt.rs:116` | K | |
| 64 bitten geniş `uN` | `lib.rs:1002` `wide_int_type` (E0003) | `typeck/type_ref.rs:117` `widened_int` (kabul) | K | |
| DEPTH ve adres | `builtin_prim.rs:49` `addr_width`, `:83` `builtin_inst_info` | `typeck/instance.rs:129`, `:315` `builtin_const_arg` | K | TY-env ayrışma 4 |
| Sabit dizi | `const_array.rs:33`, `:158` `case_function` | — | K | kendi clog2 |
| `prev()` genişliği, işareti, yardımcı register'ı | `past.rs:80` `prev_sig`, `:121` `past_reg_block` | `typeck/checked.rs:20` | **T** | #413, ADR-0141 |
| Dalga genişliği | `waves.rs:254` `wave_signal_of`, `:315` | `ty.rs:288` `enum_width` | K | İV-env 14 |
| Testbench portu, struct elemanlı primitif | `sim.rs:63`; `builtin_data.rs:20` | `ty.rs:352` | K (ORTAK) | |

### 2.3 Sabit değer (üreticinin tarafı)

| Bilgi | Üretici | TD karşılığı | Okuma | Ayrışma, issue |
|---|---|---|---|---|
| Bütün sabitler | `expr.rs:213` `eval_const` (ORTAK `eval`'i sarar) | `consteval.rs:295` `const_eval`; `typeck/mod.rs:314` `try_const_eval` | K (ORTAK) | §2.9; #422, #498 |
| Literal aritmetiği | `expr.rs:227` `fold_literal_arith`, `:250` `literal_value`, `:167` `literal_op` | `typeck/literal_fold.rs:107`, `:141`, `:451` | K | TY-env §2 (kopya), #144 |
| Kaydırma miktarı | `expr.rs:1277` `shift_amount` (`as uN` mod 2^N keser) | `consteval.rs:400` Cast kolu (kesmez) | K | TY-env ayrışma 2; #422, **#490** |
| Const yolunu literale katlama | `expr.rs:1530` `fold_const_path` (katlanamazsa E0003) | `consteval.rs:295` | K | #498 |
| `match` desen etiketi | `lib.rs:2276` `match_arm_label` | `typeck/matching.rs:253` `value_dead_arms` | K | |
| Blok `for` sınırları | `generate.rs:23` `for_bounds` (E2021, E2028, E2027) | `typeck/stmt.rs:184` `check_for` (tanısız) | K | bu üç tanıyı blok `for`'da yalnız üretici verir |
| `prev(x, N)`'in N'i | `past.rs:111` `prev_depth` (`unwrap_or(1)`) | `resolve/expr.rs:253` (E5017) | K | kapısız `emit()`'te sessizce 1 |
| Dizi sabiti elemanı | `const_array.rs:59`, `:65`, `:72` | `consteval.rs:304` (Index, E2029) | K (ORTAK) | |
| Düzen sabitleri (üst düzey kapsam) | `structs/mod.rs:31` `const_int`; `structs/value.rs:358`; `builtin_data.rs:31` | `typeck/structs.rs:161` | K (ORTAK) | |

### 2.4 Enum ve `match`

| Bilgi | Üretici | TD karşılığı | Okuma | Ayrışma, issue |
|---|---|---|---|---|
| Kodlama tablosu | `enums.rs:23` `enum_layout` (ORTAK `valid_layout` + `eval_const`) | `typeck/enums.rs:23` `check_enum_decls`; varyant değeri `consteval.rs:628` `variant_value` (kendi hesabı, `enum_layout`'u çağırmaz) | K (ORTAK) | **#498** |
| Sinyal ve varyant imzası | `enums.rs:28` `enum_sig`, `:107` `enum_variant_sig` | `ty.rs:288` | K | |
| İfadenin enum tipi | `enums.rs:118` `enum_of_expr` | synth | K | |
| Ölü kollar | `enums.rs:287` `arm_cover`, `:317` `dead_arms` | `typeck/matching.rs:253` `value_dead_arms` | K | kural ORTAK `match_cover.rs:94`'te tek; yaprak değerlerini üç değerlendirici hesaplar (SV `eval_const`, TD `ConstEvaluator`, ayrıştırıcının `parser/dead_arm.rs:57`'si); #216, #328, #331 |
| `default` kolu planı | `enums.rs:372` `enum_match_plan` | `typeck/matching.rs:445` `enum_not_exhaustive` | K | #331 |
| Çözülemeyen enum const deseni | `enums.rs:338` `refuse_unresolved_enum_const` (E0003) | TD çözer | K | envanterlerde yok |

### 2.5 Saat alanı ve reset

TY-env §4'ün üç motoru (TD `domain/**`, üreticinin kendi türetmesi, kısıt
modeli `constraints/walk.rs`) bugün de üçtür. ADR-0150'nin (#208, #79)
eklediği `DomainResult::instance_clocks` (`domain/mod.rs:127`) ve
`rdc/facts.rs:273` `reset_samplers`'ın üreticide karşılığı yoktur.

| Bilgi | Üretici | TD karşılığı | Okuma | Ayrışma, issue |
|---|---|---|---|---|
| `domain` bildirimi ve varsayılanı | `lib.rs:859` `collect_domains` (ORTAK `domain_fields`); `lib.rs:111` `ResetCfg::DEFAULT` | `domain/tables.rs:13` `collect_domain_decls` (yazılmamış reset `none`) | K (ORTAK) | #420 kapandı; varsayılan farkı #422'de |
| Saat portunun alanı | `flop_audit.rs:48` `port_domain` | `domain/module.rs:55` `scan_clock_ports` | K | TY-env §4 (kopya) |
| Saat portu testi | `flop_audit.rs:74` `is_clock_type`; `lib.rs:820` `clock_ports_of` | `port_class.rs:66` `is_clock_port` | K | İV-env 29 (üçüncü yol) |
| `on` bloğunun alanı | `lib.rs:224` `domain_of_trigger` | `domain/tables.rs:213` `def_domain` | K | |
| Flop denetimi (E3002, E3016, E0020) | `flop_audit.rs:98` `audit_module`, `:232` `audit_edge`, `:253` | `domain/edgeless.rs:50`; `typeck/output_register.rs:66` | K | TD kurallarının aynası; `unreachable!` sözleşmeleri buna dayanır |
| `sync` yakalama saati | `lib.rs:1818` `try_emit_sync_bridge`; `flop_audit.rs:176` `audit_sync` | `domain/sync.rs:55` `check_sync_capture` | K | üç kopya (TY-env iki sayıyordu); #421 |
| Ham reset, besleyen ham port | `reset_sync.rs:37` `is_raw_reset`, `:47` `feeding_raw` | `port_class.rs:72`; `domain/rdc/facts.rs:336` `raw_facts`; SDC `constraints/walk.rs:1217` | K | TY-env §4 (kopya) |
| Reset'siz saat | `reset_sync.rs:87` `reset_free_clock` (yorumu "`ClockFact::used` ile aynı kural" der) | `domain/rdc/facts.rs:137` `clock_facts`; #496 sonrası `:273` `reset_samplers` | K | ADR-0150 TD'de "kullanılan port"u "flop süren port ve alan" yaptı; üreticinin yorumu eskidi |
| Çocuğun reset bağlaması, otomatik `rst` portları | `instance.rs:404` `parent_synced_reset`; `lib.rs:206` `reset_port_set` | — | K | |
| Kontrat saati = ilk saat | `sva.rs:148`, `:225`, `:358`; `sim_contract.rs:112` | `domain/module.rs:12` `infer_module` | K | aynı kural, ayrı kod |
| Zincir tüketimi | `lib.rs:1069` `chain_consumed` | ORTAK `reset_chain` | K (ORTAK) | |

### 2.6 Struct yaprakları, fn açılımı, yardımcı adlar

| Bilgi | Üretici | Karşılığı | Okuma | Ayrışma, issue |
|---|---|---|---|---|
| Yaprak adı | `structs/mod.rs:170` `leaf_name` | ORTAK `struct_layout.rs:63` `Leaf::suffix` | K | TY-env ayrışma 10 |
| Primitif veri çıkışları | `structs/prim.rs:29` `pack_struct_prims` | ORTAK `struct_signals.rs:181` `prim_data_outs` | K | kopya |
| fn açılımının tip gösterimi | `inline/types.rs:38` `canon_depth`, `:71` `widened`, `:87` `DeclTypes`, `:205` `struct_field` | `typeck/type_ref.rs:117`; `typeck/func.rs:214` | K | ADR-0081: açılım AST kopyasında |
| Alınmış adlar, taze ad | `sv_collisions.rs:429` `seed_helper_taken`, `:416` `fresh_name` (SV metninden ad ayrıştırır) | — | K | ADR-0090 |
| Çakışma güvenlik ağı (E1003), SV adı (E1013) | `sv_collisions.rs:152`; `sv_names.rs:126` | `resolve/scope.rs` (E1003) | K | |
| Üretilen metinde ad sayma | `lib.rs:250` `count_ident` (tel okunuyor mu, reset kullanılıyor mu); `lib.rs:263` `silence_unused_resets` (`split_whitespace`) | — | K | IR'de kullanım grafiğiyle cevaplanır |

### 2.7 İki sabit değerlendirici (ayrı satır grubu)

Derleyicide sekiz sabit değerlendirici var (İV-env "Dağınık bilgiler" 2):
ORTAK `const_eval`, TD `ConstEvaluator`, TD `literal_fold`, SV
`literal_value`/`fold_literal_arith`, ayrıştırıcının
`mono/unroll.rs:602` `eval_const_scoped` ve `mono/clone.rs:346`
`fold_binary`, test dilinin `sim_const.rs:144` `TestConsts::eval` ve
`sim_port.rs:202` `fold_binary`. Üretilen donanımı belirleyen ikisi şunlardır:

| | TD `crates/volt-hir/src/consteval.rs` (`ConstEvaluator`) | ORTAK `crates/volt-ast/src/const_eval.rs` |
|---|---|---|
| Kim çağırır | tip denetimi (`typeck/mod.rs:314` `try_const_eval`, `type_ref.rs:109`, `matching.rs:258`, `:407`); üretici hiç | SV üretici (`expr.rs:214`, `lib.rs:2566`, `const_array.rs:60`, `structs/mod.rs:32`, `scope.rs:109`), `bit_width.rs:80`–`87`, `struct_signals.rs:55`, test dili (`sim_port.rs:177`), LSP (`hover.rs:174`); TD hiç |
| Değer | `ConstValue` (`:24`): Int(i128), Bool, Array, Tuple, EnumVariant, Struct | yalnız i128; bool 0/1 |
| Literal ≥ 2^127 | E2022 (`:310`, #207) | sessizce `None` |
| `as` | değeri kesmez (`:400`) | yok, `None` |
| `~` | `Int(!a)` (`:819`) | yok |
| `clog2` | var (`:851`) | yok |
| Sabitten bit ya da aralık seçimi (`K[3:0]`) | "sabit değil" (`:548`–`555`; int üstünde `[i]` `:493`) | yok |
| Enum varyantı | `:628` `variant_value`, kendi hesabı | yalnız `match`'te, `valid_layout` ile (`:338`) |
| `<<` | yalnız miktarı denetler (`:672`); bit kaybı sessiz | bit kaybında `None` (`:444`) |
| `& \| ^` negatifte | çalışır | `None` |
| Derinlik | sınırsız, döngü E2020 | 64 (`:26`) |
| Tanı | E2020–E2026, E2029, E2003 | yok (`Unknown`) |

**Ölçülen ayrışmalar (2026-11-30, #209 çalışması, PR #499 ve ADR-0151
"Reddedilenler").**

- Reset değeri kuralının ilk sürümü değerlendirici tabanlıydı ("TD
  değerlendiricisi değer verirse sabittir"). CI'ın Verilator işinde dört #207
  testini düşürdü: 2^127 ile 2^128 − 1 arasındaki literal reset değeri E2021
  aldı, çünkü değerlendirici i128 aralığında. Aynı sürüm sabitten seçimi
  (`K[3:0]`) ve main'de kabul edilen `f(3)`'ü de reddediyordu. ADR-0151 bu
  yüzden kuralı değerlendiriciye değil ad türüne dayandırdı.
- TD değerlendiricisini sabitten seçimle genişletmek de ölçüldü: iki
  değerlendirici uyuşmadı. `enum E : u8 { A = K[3:0], B = 9 }` denetimden
  geçip geçersiz SV üretti (#498); genişlik ve `const` bağlamları E2021
  yerine E2005 ya da E0003 aldı.
- #422'nin biçimleri TD'de değer veriyor, üreticide vermiyor: bugün kabul
  edilenler (`9 as u3`, `~K`) dalda kabul, bugün reddedilenler (`const K :
  u8 = 5 as u2` E0003, `clog2`/`~` genişliği E2005, satır içi `clog2(16)`
  E0003) birebir aynı tanıyı aldı.
- `volt test` (Verilator 5.054): `b[K[2:0]]` (b : u4, indeks 5) ve
  `c[K[7:4] +: 2]` tanısız derlenip 0 okudu; SV `1'((b) >> 3'(8'hA5))`.
  Aynı indeks literal olarak (`b[5]`) E2006 alır. Bu #500'dür (sessiz
  yanlış): TD değerlendiricisi seçimi değerlendirmediği için `select.rs`
  sınır denetimini atlar; üretici ise ORTAK değerlendiricinin dışında,
  seçimi SV metnine kaydırma olarak yazar.
- #490 (sessiz yanlış): `const K : u8 = 3` için `K - 4` kaydırma miktarında
  TD 511 (9 bit esnek) okur, üretici 32 bitlik −1 yazar (SV'de 2^32 − 1).

Sonuç: bugün bir sabitin "değeri" iki ayrı sorunun iki ayrı cevabıdır.
Tip denetimi bir değeri kabul edip üretici onu katlayamayınca ya geçersiz SV
çıkar (#498) ya üretici kendi E0003/E2005'ini verir (#422); tip denetimi
değer veremeyip üretici SV'ye yazınca denetim atlanır (#500); ikisi farklı
değer verince donanım tip denetiminin gördüğünden başka bir şey yapar
(#490). IR'nin sabitleri katlanmış taşıması (§4) bu dört biçimi tek soruya
indirir.

## 3. Sessiz yanlışların kök neden sınıflandırması

Sınıflar:

- **İki yer (TD ↔ arka uç):** aynı bilgi tip denetiminde ve bir arka uçta
  ayrı hesaplanır. IR, arka ucu AST'den ayırarak (crate çizgesi) yapısal
  olarak önler.
- **İki yer (TD içinde ya da ayrıştırıcı ↔ TD):** iki hesap da arka ucun
  önündedir. IR tek başına önlemez; "açılımlar IR kurulurken yapılır"
  (ADR-0137 §3.3, §8 Aşama 5) ya da TD içinde tek fonksiyon önler.
- **Kural boşluğu:** bilgi tek yerde ama kural eksik ya da spec sessiz. IR
  önlemez; doğrulayıcı (§7) bazılarını sessiz çıktı yerine iç hataya
  çevirir.

"IR önler" sütunu: **evet** (yapısal), **doğrulayıcı** (§7'nin kuralı
ikinci bir bağımsız denetimle yakalar), **hayır**.

### 3.1 Görevde sayılan issue'lar ve v0.1.5–v0.1.8'de düzeltilenler

| Issue | Bilgi | İki yer | Sınıf | IR önler mi |
|---|---|---|---|---|
| #215 (PR #414) | match ifadesinin genişliği | TD esnek [8, 9] ↔ üretici `value_arms` 8 | iki yer, TD ↔ arka uç | evet: `Expr`'in tipi TD'den, örtük dönüşüm yok |
| #216 (PR #326) | joker koldan sonraki kol | `match_cover` atlar ↔ üretici yazar | iki yer, TD ↔ arka uç | evet: `Case` yalnız canlı kolları taşır |
| #328 (PR #330) | ölü kolda atanan çıkış | sürücü analizi kolu sayar (`stmt.rs`) ↔ üretici atlar | iki yer, TD ↔ arka uç | evet (aynı) |
| #331 (PR #334) | kapsanan kol | TD `unreachable_value_arms`/`check_enum_match` ↔ üretici `enum_match_plan` | iki yer, TD ↔ arka uç | evet (aynı) |
| #234 (PR #416) | port saat mi | sözdizimsel (6 yer) ↔ `Ty::Clock` | iki yer; arka uç kısmı + ayrıştırıcı kısmı | arka uç kısmında evet; ayrıştırıcı kısmı (#415) Aşama 5 |
| #413 (PR #440) | `prev()` genişliği ve işareti | üretici `width_of` ↔ TD tipi | iki yer, TD ↔ arka uç | evet |
| #418 (PR #424) | genişlik üst sınırı | consteval 65536 ↔ `resolve_sized` 65535 | iki yer, TD içinde (+ ORTAK) | hayır; tek sabit (`MAX_WIDTH`) önledi; doğrulayıcı V18 |
| #419 (PR #429) | Trit'in genişliği | TD `signal_width` (Trit'e `None`→1) ↔ `stmt.rs` 2 ↔ SV 2 | iki yer, TD içinde ve arka uç | arka uç kısmında evet; TD içi tek fonksiyonla (`bit_width`) kapandı |
| #420 (PR #433) | `domain` alanları | TD, RDC, SV, SDC'nin üç ayrıştırıcısı | iki yer, TD ↔ arka uç ↔ kısıt modeli | evet (IR alanı bir kez taşır); ORTAK `domain_fields` önledi |
| #443 (açık) | dizi register'ının genişliği | üretici `symbols`'ta eleman imzası ↔ TD `bit_width` eleman × uzunluk | iki yer, TD ↔ arka uç | evet: sinyalin kodlaması tek; bütün dizi ataması açık `Pack`/`Unpack` (§6) |
| #463 (PR #466) | Trit aritmetiğinin genişliği | `let_width` Trit'i 2 bit tamsayı sayar ↔ TD `trit_arith_result` | iki yer, TD ↔ arka uç | evet |
| #465 (PR #473) | Trit indeks | TD indeks kuralı eksik (spec sessizdi) | kural boşluğu | doğrulayıcı V13 (indeks işaretsiz) |
| #468 (PR #483) | generic `const S : Trit` | ayrıştırıcı monomorflamada literale katlar ↔ TD Trit tipler | iki yer, ayrıştırıcı ↔ TD | Aşama 5 (generic açılım IR kurulurken) |
| #475 (PR #479) | indeks tipi | TD denetlemiyordu | kural boşluğu | doğrulayıcı V13 |
| #480 (PR #487) | negatif işaretli kaydırma miktarı | TD kuralı eksik | kural boşluğu | doğrulayıcı V13 |
| #488 (PR #489) | `x >> -1` | TD tip kuralı literali kaçırır ↔ TD consteval E2024 | iki yer, TD içinde | hayır; tek değerlendirici (§8 Aşama 1) önler; doğrulayıcı V13 |
| #208 (PR #496) | örnek saat çıkışının alanı | alan çıkarımı `Timeless`/`Error` veriyordu | kural boşluğu | doğrulayıcı V10: alansız saat ağı iç hata olurdu, sessiz değil |
| #209 (PR #499) | reset değeri | sabit olduğu yalnız struct'ta denetleniyordu | kural boşluğu | yapısal: `Reg { reset: Option<ConstId> }` sinyali taşıyamaz, kurucu durur; kullanıcı tanısı yine TD'de (E2021) |

### 3.2 Known bugs'taki sessiz yanlışlar (book/src/limitations.md, Volt 0.1.8)

Listede 21 madde var. Mekanizması issue'dan ya da limitations metninden
okunanlar yazıldı; okunmayanlar "doğrulanmadı" diye işaretli.

| Issue | Bilgi | İki yer | Sınıf | IR önler mi |
|---|---|---|---|---|
| #214 | tipine sığmayan `const` | derleme zamanı değeri ↔ donanımdaki değer | iki yer, TD ↔ arka uç | evet: `Const` değer kümesiyle katlanır; doğrulayıcı V14 |
| #490 | `K - 4` kaydırma miktarında | TD 511 ↔ üretici 32 bit −1 | iki yer, iki değerlendirici | evet (Aşama 1) |
| #500 | sabitten seçimle indeks | TD değerlendirmez, sınır atlanır ↔ üretici SV'ye yazar | iki yer, iki değerlendirici | evet (Aşama 1); doğrulayıcı V13 |
| #372 | `sync()` kaynağı örnek çıkışı ya da 8'den çok `let` | kısıt modelinin kendi sürücü saati izleyicisi (derinlik 8) ↔ TD alanı | iki yer, TD ↔ kısıt modeli | evet, kısıt modeli `Bridge`'i IR'den okursa (Aşama 3) |
| #421 | `@a_clk` kaynak saati | kısıt modeli ve `try_emit_sync_bridge` metin karşılaştırır ↔ TD çözer | iki yer, TD ↔ arka uç ve kısıt modeli | evet (Aşama 3) |
| #219 | `slow` kısıtı `slow_reg…`'e de uygulanır | ad öneki eşlemesi (doğrulanmadı) | iki yer olası: ad ↔ tanım | büyük olasılıkla evet: kısıtlar `SignalId`'ye bağlanırsa |
| #154 | struct `let` yaprağı port adını gölgeler | üreticinin yaprak adı ↔ çözümleyicinin kapsamı | iki yer, TD ↔ arka uç | evet: adlandırma geçişi tek ve çakışmayı görür (V16) |
| #161 | `use … as` ile gelen sabit SV'ye takma adıyla yazılır | üretici adı yazar ↔ çözümleyici tanıyı çözer | iki yer, TD ↔ arka uç | evet: sabit katlanmış değer olarak taşınır |
| #484 | `type W = Trit` ile `const S : W` | ayrıştırıcının monomorflaması ↔ TD | iki yer, ayrıştırıcı ↔ TD | Aşama 5 |
| #467 (şüphe) | Trit'i ifadenin biçiminden tanıma | üretici biçim ↔ TD tipi | iki yer, TD ↔ arka uç | evet |
| #229 | iki kez bağlanan port son bağlamayı alır | çözümleyici/denetim eksik | kural boşluğu | doğrulayıcı V15: `Instance` her portu bir kez taşır, kurucu durur |
| #155 | `let` ile bundle portu aynı ad | dilin ad kuralı | kural boşluğu | hayır |
| #217 | farklı gecikmeli değerler `comb`'da (E5010) | L1 zamanlama | kural boşluğu | hayır |
| #231 | `@false_path` denetimsiz SDC'ye | kısıt doğrulaması yok | kural boşluğu | hayır |
| #210 | gizli sinyal sınıflandırılmamış alt modül portundan | güven analizi | kural boşluğu | hayır (güven seviyesi aynı TD'den gelir) |
| #211 | `wire`/`let` güven açıklaması okunmaz | güven analizi | kural boşluğu | hayır |
| #162 | test bloğu başka dosyanın özel sabitini okur | test dili | kural boşluğu | hayır |
| #220 | `@mmio` hizalama, C yorumu | MMIO, SW üretici | kural boşluğu | hayır |
| #222 | bozuk `Volt.toml` yok sayılır | sürücü | kural boşluğu | hayır |
| #382 | extern SV'de `$finish` | test koşucusu | kural boşluğu | hayır |
| #311 | Verilator hatası | dış araç | dış | hayır |

**Özet.** 21 maddeden 9'u "iki yer, TD ↔ arka uç ya da kısıt modeli"
sınıfındadır ve IR onları yapısal olarak önler (#214, #490, #500, #372,
#421, #154, #161, #467; #219 olası). #484 ayrıştırıcıdadır ve Aşama 5'i
bekler. #229 doğrulayıcıyla sessizlikten çıkar. 10 madde IR'nin konusu
değildir. Kapanan 17 issue'nun 12'si "iki yer"dir: 7'sini IR yapısal
olarak önlerdi (#215, #216, #328, #331, #413, #420, #463), 2'sinin arka uç
kısmını önlerdi (#234, #419), 3'ü TD ya da ayrıştırıcı içindedir (#418,
#488, #468). Kalan 5'i (#208, #209, #465, #475, #480) kural boşluğudur.
Açık #443 de "iki yer, TD ↔ arka uç"tur.

### 3.3 IR'nin önleyemeyecekleri

- **Tek kaynağın kendisi yanlışsa** IR yanlışı tutarlı biçimde her arka uca
  taşır. #208, #209, #465, #475 ve #480 böyleydi. Bunlara karşı araç IR
  değil; fark testi (ADR-0108), tohumlu hata (ADR-0113), metamorfik test
  ve `real_bugs` derlemidir (ADR-0117). Doğrulayıcı bunların bir kısmını
  (alansız saat ağı, sabit olmayan reset değeri, işaretli indeks) ikinci
  kez denetler.
- **Arka ucun önündeki geçitler** (ayrıştırıcının açılımları, W1001
  süzgeci, test blokları). ADR-0137 §3'ün izin listesi onları sayar; IR
  ancak açılımlar IR kurulurken yapılınca (Aşama 5) onlara ulaşır.
- **İndirgemenin kendisi** yeni bir hesap yeridir. IR kurucusu bir bilgiyi
  TD'den okumak yerine yeniden hesaplarsa aynı sınıf IR'nin içinde yeniden
  doğar. Önlem: kurucu `volt-ast`'in anlamsal yardımcılarını değil yalnız
  TD'nin sonucunu okur (§4 G1) ve doğrulayıcı her geçişten sonra koşar.
- **Dış araçların hataları** (#311) ve dilin anlam soruları (#155, #217).

## 4. Gereksinimler

| # | Gereksinim | Kaynak | Nasıl sınanır |
|---|---|---|---|
| G1 | Anlamsal bilgi (genişlik, işaret, sabit değer, takma ad, saat alanı, saat/reset sınıfı, struct yaprakları) IR'ye bir kez, TD ya da ad çözümlemeden girer; arka uç onu IR'den okur ve yeniden hesaplamaz. Arka uç `volt-ast`'e bağlı değildir; kural crate çizgesinde durur. | ADR-0136 §1, ADR-0137 §1 | Aşama 6'da `volt-sv-emit/Cargo.toml`'da `volt-ast` yok; o güne kadar §9'un "üreticinin kendisi hesapladığı bilgi" sayısı |
| G2 | Değer kümesi, kodlama ve zaman modeli bir sinyalde ayrı alanlardır. Arka uç bit genişliğini kodlamadan, "saatli" olmayı alandan okur. | ADR-0139 §3 | Her sinyal için üç alanı ayrı okuyan bir test (ADR-0139 Aşama 2'nin sınaması) |
| G3 | Tek sabit değerlendirici; IR'deki her sabit onun katlanmış sonucudur. IR'de sabit ifade yoktur, sabit değer vardır. | ADR-0151 "Reddedilenler"; #498, #500, #490 | §9'un "değerlendirici sayısı"; sabit gölgesi (§8 Aşama 1) |
| G4 | Okunur SV: modül ve ad korunur (ADR-0012), kaynağın `let` ve sinyal adları SV'de görünür, yardımcı sinyallerin adları öngörülebilir (ADR-0090); IR optimizasyon geçişi taşımaz. Volt arkandan iş çevirmez: kullanıcının yazmadığı bir yapı (senkronizör, yardımcı register, OE teli) IR'de adıyla ve kökeniyle durur. | ADR-0010, ADR-0012, ADR-0090 | ADR-0136'nın yöntemi: üretilen çıktı her aşamada bayt bayt aynı |
| G5 | Köken: her düğüm bir span ve bir açılım zinciri taşır (`for` yinelemesi, generic örnekleme, fn çağrısı, struct alanı). Kimlik arena indeksidir, span değildir. `Span.ctx`'in `u16` sınırı IR'nin kimliğini sınırlamaz. | ADR-0068, ADR-0056 (E2027), ADR-0081 | Açılmış bir ifadenin tanısı zinciri gösterir; IR'de iki düğümün aynı kimliği yok |
| G6 | CDC köprüleri (`sync`, `sync3`, yerleşik CDC primitifleri) ve reset senkronizörleri ayrı düğümlerdir; aşamaları ve yakalama register'ı `Helper` sinyallerdir. SV, SDC/XDC ve ileride CDC raporu aynı düğümleri okur. | ADR-0137 (SDC ↔ SV kopyaları), #421, #372 | Kısıt modelinin köprü listesi ile SV'nin senkronizörleri aynı listeden; doğrulayıcı V9 |
| G7 | Saat kimliği ADR-0150'nin tablosuna uyar: CDC ve reset paylaşımı (R5/R5') **alan** sayar, R6 **ağ** sayar, E3010 **port** sayar. IR üçünü ayrı taşır: `Domain`, `ClockNet`, port. Örnek saat çıkışı kendi alanını açar (`DomainSource::InstanceClock`). | ADR-0150 Karar 1–3 | Doğrulayıcı V9 (alan), V11 (alan ve ağ); `clock_identity_tests`'in biçimleri IR üzerinde |
| G8 | Her geçişten sonra çalışan bir doğrulayıcı; ihlal kullanıcı tanısı değil iç hatadır. | dış inceleme; ADR-0113'ün ruhu | §7'nin her kuralı için IR'yi elle bozan bir test |
| G9 | Örtük dönüşüm yok: genişletme, kesme ve değer kümesi değişimi (`as`, Trit ↔ iN) açık düğümdür. | ADR-0041, ADR-0025, ADR-0115 | Doğrulayıcı V1, V2 |
| G10 | Yalnız denetimden geçmiş tasarım IR'ye girer; IR'de `Error` tipi, `Timeless` saat, çözülmemiş ad yoktur. | ADR-0136 §2 | Kurucu `Error` görünce iç hata verir |

## 5. Seçenekler

Not: ADR-0136 §3'ün harfleri (A `volt-lower`, B yeni crate, C `volt-hir`
içinde modül) IR'nin **yerini** sayar. Aşağıdaki harfler **yolu** sayar.
Eşlemesi: buradaki (A), §3'ün A ya da B'sidir; (B), §3'ün C'sidir; (C) IR
kurmaz.

### (A) Yeni bir IR crate'i ve `volt-lower`

IR'nin tipleri yeni bir crate'te durur (bağımlılığı yalnız `volt-span`);
`volt-lower` IR'yi AST'den ve TD'nin sonuçlarından kurar; arka uçlar
yalnız IR'yi görür.

- **Kapattığı sınıflar:** §3'ün "iki yer, TD ↔ arka uç" sınıfının tamamı
  (kapananlardan 7 ve 2'sinin arka uç kısmı; açık sessiz yanlışlardan 8,
  olası 9; açık #443). Açılımlar IR kurulurken
  yapılınca (Aşama 5) "ayrıştırıcı ↔ TD" sınıfı da (#468, #484, #415).
  Doğrulayıcıyla bazı kural boşlukları sessizlikten çıkar.
- **Maliyet (yaklaşık):** IR tipleri 1,5–2,5 bin satır. Kurucu 5–8 bin
  satır; büyük kısmı üreticiden taşınır, yeni yazılmaz: struct indirgemesi
  (`structs/` 1,6 bin), fn açılımı (`inline/` 1,8 bin), `let` genişliği
  (500), `match` planı, köprüler, adlandırma (`sv_collisions.rs` 586).
  Doğrulayıcı 1–1,5 bin satır. Üretici, okuduğu yer değiştikçe küçülür
  (bugün 18,5 bin satır). PR sayısı 20–30: her aşama birkaç PR, her PR
  bayt bayt aynı çıktıyla. Gerekçe: #407'nin şimdiye kadarki adımları
  (ADR-0141, ADR-0145, ADR-0148) bilgi başına bir PR sürdü ve 83 satırlık
  tabloda (§2) yaklaşık 15 bilgi grubu var.
- **Risk:** göç sürerken iki yol yan yana yaşar; bu, çözmeye çalıştığı
  "iki hesap" durumunun geçici bir biçimidir. Önlem: her aşamada eski yol o
  PR'da silinir, gölge eşleşmeyi sınar (ADR-0136 Aşama 1'in biçimi).
  İkinci risk: kurucunun kendisi yeni bir hesap yeri olur (§3.3). ADR-0010
  `volt-lower`'ı CIRCT için ayırır; tutarlılık denetimi 4 CIRCT
  başvurularını yalnız orada kabul eder (karar gerektirir, §10).
- **Göç yolu:** §8.
- **ADR-0139 uyumu:** tam. Üç bilgi ayrı alanlardır (§6).
- **İki değerlendiriciye ne olur:** TD'nin değerlendiricisi tek kalır;
  sonuçları IR'de `Const` olarak katlanır. ORTAK `const_eval` önce
  üreticiden (Aşama 1), sonra `bit_width`, `struct_signals` ve test dilinden
  çekilir; ayrıştırıcının iki değerlendiricisi Aşama 5'te kalkar.
- **Nasıl sınanır:** IR gölgesi (kurulur, okunmaz, üreticinin
  bildirimleriyle karşılaştırılır), her aşamada çıktının bayt bayt
  karşılaştırması, doğrulayıcı derlem üzerinde, fark testi ve metamorfik
  test değişmeden.

### (B) HIR'i zenginleştirip üreticiyi HIR'den yazdırmak

`volt-sv-emit` `volt-hir`'e bağlanır; TD'nin tablolarını (`expr_types`,
`def_types`, `DomainResult`, `DeadArms`) doğrudan okur.

- **Önemli gerçek:** bugünkü "HIR" ayrı bir ağaç değildir; AST'nin
  üzerinde yan tablolardır (`TypeckResult::expr_types:
  HashMap<Idx<Expr>, TypeId>`, `typeck/mod.rs:73`;
  `ResolveResult::decl_spans: HashMap<Span, DefId>`, `resolve/mod.rs:77`).
  "HIR'den yazmak" üreticinin AST'yi yürümeye devam edip tabloya bakması
  demektir.
- **Kapattığı sınıflar:** tablosu olan bilgiler (genişlik, işaret, sabit,
  alan, ölü kollar) için "iki yer, TD ↔ arka uç". Üreticinin kendi
  dönüşümlerinin ürettiği düğümler (fn açılımı, struct indirgemesi; 699
  eşleşmeyen ifade) tabloda yoktur; onlar için sınıf açık kalır.
- **Maliyet:** en düşük ilk adım (bağımlılık eklemek). Sonra bilgi başına
  bir PR, 10–15 PR. AST kopyaları için kökene eşleme her bilgi için ayrıca
  yazılır.
- **Risk:** kural crate çizgesinde değil disiplinde durur: üretici
  `volt-hir`'in iç yapısını ve onun üzerinden AST'yi görür (ADR-0136 §3 C
  satırının eksisi). ADR-0141 "Reddedilenler" ve ADR-0136 "Reddedilenler"
  bu bağımlılığı reddetti. `volt-hir` dosya sistemi ve test dili de taşır
  (`manifest_search`, `extern_source`, `sim*`); üretici bunlara da bağlanır.
- **Göç yolu:** bilgi bilgi; son hâl yine AST + tablolar.
- **ADR-0139 uyumu:** kısmi. Değer kümesi `Ty`'de, kodlama
  `TypeArena::bit_width`/`is_signed`'da, zaman modeli `DomainResult`'ta
  ayrı durur; ama arka ucun okuyacağı birleşik bir sinyal kaydı yoktur.
- **İki değerlendiriciye ne olur:** üretici `ConstEvaluator`'ı çağırabilir;
  ama kopya AST düğümleri için çağrı kökene eşleme ister. Eşlenemeyenlerde
  ORTAK değerlendirici kalır.
- **Nasıl sınanır:** bilgi başına gölge ve bayt bayt karşılaştırma.

### (C) Bugünkü `CheckedTypes` kanalını büyütmek

`volt_ast::checked::CheckedTypes` (ADR-0141) bilgi bilgi büyür: sabit
değerler, enum kodları, saat alanı, saat/reset sınıfı, ölü kollar. Üretici
AST'den yazmaya devam eder.

- **Kapattığı sınıflar:** tabloya giren her bilgi için "iki yer, TD ↔ arka
  uç", kök AST'nin düğümlerinde. #413, #463 ve #468 bu yolla kapandı.
- **Maliyet:** bilgi başına bir PR (ADR-0141, ADR-0145 ve ADR-0148
  boyunda); 8–12 PR. Her biri küçük ve geri alınabilir.
- **Risk:** kimlik `(Idx<Expr>, Span)` ile kurulur ve span eşitliği bir
  nöbetçidir (`checked.rs:75`); AST'yi yerinde dönüştüren her geçiş tabloyu
  sessizce ıskalayabilir (T bir cevap yerine `None` alır). Kopya düğümler
  tabloda yoktur. Köprülerin, yardımcı sinyallerin ve doğrulayıcının yeri
  yoktur. ADR-0141 "bu IR değildir" der ve tabloyu "IR geldiğinde onun
  içine taşınır ya da kaldırılır" diye sınırlar; kanalı kalıcı yol yapmak o
  kararı değiştirmek demektir.
- **ADR-0139 uyumu:** zayıf. Tablo kodlamayı (genişlik ve işaret) taşır;
  değer kümesi ve zaman modeli için yer yoktur, eklenebilir ama birleşik
  sinyal kaydı yoktur.
- **İki değerlendiriciye ne olur:** tablo TD'nin sabit değerini taşıyabilir;
  üretici onu okur. Kopya düğümlerde ORTAK değerlendirici kalır.
- **Nasıl sınanır:** bilgi başına gölge; bayt bayt karşılaştırma.

### Karşılaştırma

| | (A) IR crate'i | (B) HIR'den | (C) kanal |
|---|---|---|---|
| "İki yer, TD ↔ arka uç" | tamamı, crate çizgesiyle | tablosu olanlar, disiplinle | tabloya girenler, kök AST'de |
| "Ayrıştırıcı ↔ TD" | Aşama 5'te | hayır | hayır |
| Kopya AST düğümleri | yok (açılım kurucuda) | eşleme ister | kapsanmaz |
| Köprü, yardımcı, doğrulayıcı | ayrı düğümler | yok | yok |
| ADR-0139 | tam | kısmi | zayıf |
| Değerlendirici | tek | tek, kopyalarda iki | tek, kopyalarda iki |
| Maliyet | 20–30 PR | 10–15 PR | 8–12 PR |
| Geri alınabilirlik | aşama aşama | bilgi bilgi | bilgi bilgi |

### Öneri: (A), ilk adımı (C)'nin kanalında

IR'nin hedefi (A)'dır. Kanıt §3'tedir: kapanan ve açık sessiz yanlışların
çoğu "iki yer, TD ↔ arka uç" sınıfındadır ve bu sınıfı yapısal olarak
yalnız arka ucun AST'yi görmemesi kapatır. (B) aynı bilgiyi okutur ama
kuralı disipline bırakır ve kopya düğümleri açık bırakır; (C) bugün işe
yarıyor ama ADR-0141'in kendi sınırını kalıcılaştırır ve köprülere,
yardımcı sinyallere, doğrulayıcıya yer vermez. Ancak (A)'nın ilk adımı
crate'i beklememelidir: sabitler ailesi (#490, #500 sessiz yanlış; #498,
#422 açık hata) bugün açıktır, ve iki değerlendiriciden birini ötekine
uydurmaya çalışmak ölçüldüğü gibi yeni ayrışma üretir (ADR-0151). Tek
değerlendiricinin sonucunu bugünkü kanaldan üreticiye taşımak hem bu aileyi
kapatır hem de IR'nin `Const` düğümünün kaynağını hazırlar. Kanal, IR'nin
bildirimleri ve ifadeleri okumaya başladığı aşamada (Aşama 4) içine
taşınır ve Aşama 6'da kalkar; ADR-0141'in "IR geldiğinde onun içine taşınır
ya da kaldırılır" cümlesi böyle uygulanır.

## 6. Veri yapısı taslağı (önerilen seçenek için)

Rust benzeri sözde kod; derlenmesi gerekmez. Adlar yer tutucudur.

```rust
// Crate: IR tipleri (adı açık soru, §10). Bağımlılık: volt-span.
// volt-ast ve volt-hir tiplerini dışa açmaz (ADR-0136 §3, son paragraf).

pub struct Design {
    pub modules: Arena<Module>,
    pub value_sets: Interner<ValueSet>,   // değer kümesi (ADR-0139)
    pub encodings: Arena<Encoding>,       // kodlama, tek yerde (ADR-0139 §2)
    pub domains: Arena<Domain>,           // alanlar (zaman modeli, ADR-0150)
    pub consts: Arena<Const>,             // katlanmış sabitler (G3)
    pub expansions: Arena<Expansion>,     // açılım zinciri (G5)
}

// --- Değer kümesi: tipin anlamı. Genişlik burada "değer aralığı"dır,
// tel sayısı değil. Esnek aralık (ADR-0025) yoktur: kurucu her kullanımda
// TD'nin seçtiği somut tipi yazar.
pub enum ValueSet {
    Bool,
    Trit,                                    // {-1, 0, +1} (ADR-0003)
    UInt { width: u32 },
    SInt { width: u32 },
    Bits { width: u32 },
    Enum(EnumId),
    Struct(StructId),
    Array { elem: ValueSetId, len: u32 },
    Clock,
    Reset(ResetSpec),
}

// --- Kodlama: değer kümesinin bu hedefteki temsili. Tek fonksiyon
// `encoding_of(ValueSetId) -> EncodingId` kurucuda, volt-ast'in kodlama
// katmanını (Scalar, enum_layout, struct_layout) bir kez okuyarak doldurur.
pub struct Encoding {
    pub width: u32,                          // tel sayısı, 1..=MAX_WIDTH
    pub interp: Interp,                      // Unsigned | TwosComplement
    pub layout: Layout,
}
pub enum Layout {
    Plain,                                   // bits, uN, iN, bool, clock, reset
    TritCodes { pos: u8, zero: u8, neg: u8 },// 0b01, 0b00, 0b11; 0b10 geçersiz (ADR-0062)
    EnumCodes(EnumId),                       // ADR-0074
    PackedStruct(Vec<FieldSlot>),            // ADR-0077 Karar 3
    PackedArray { elem: EncodingId, len: u32 },   // port ve tel (ADR-0056), eleman 0 LSB'de
    UnpackedArray { elem: EncodingId, len: u32 }, // dizi register'ı (#443)
}

// --- Zaman modeli: alan ve alanın türü. ADR-0150'nin üç kimliği ayrı:
// CDC ve R5/R5' Domain sayar, R6 ClockNet sayar, E3010 port sayar.
pub struct Domain {
    pub name: Symbol,                        // "Fast", "p.c0"
    pub source: DomainSource,                // Declared | Implicit { port } | InstanceClock { inst, port }
    pub edge: Edge,                          // Posedge | Negedge | None (clock = none; flop E3016)
    pub reset: Option<ResetSpec>,            // yazılmamışsa spec varsayılanı, bir kez (#422)
    pub trust: Option<TrustLevel>,
}
pub struct ClockNet {                        // bir saat teli: port ya da örnek çıkışı
    pub signal: SignalId,
    pub domain: DomainId,
}
pub enum Timing {
    Domain(DomainId),                        // alanın kenarı Domain.edge'de
    Timeless,                                // derleme zamanı değeri (ADR-0151)
}

// --- Sinyal: üç bilgi üç alanda (G2).
pub struct Signal {
    pub src_name: Symbol,                    // kaynaktaki ad ya da yardımcının kökü
    pub sv_name: Symbol,                     // adlandırma geçişi verir, bir kez (ADR-0090)
    pub value_set: ValueSetId,
    pub encoding: EncodingId,
    pub timing: Timing,
    pub trust: Option<TrustLevel>,
    pub kind: SignalKind,
    pub origin: Origin,
}
pub enum SignalKind {
    Port { dir: Dir, position: u32 },        // SV port sırası burada sabitlenir
    Wire,
    Let,                                     // adı SV'de görünür (G4)
    Reg { reset: Option<ConstId> },          // reset değeri yalnız sabit (ADR-0151)
    Helper(HelperRole),
}
pub enum HelperRole {
    PastStage { arg: ExprId, k: u32 },       // prev() zinciri (ADR-0040, ADR-0141)
    SyncStage { bridge: BridgeId, k: u32 },
    SyncCapture { bridge: BridgeId },        // sync_<x>_src (#421)
    ResetSyncStage { sync: ResetSyncId, k: u32 },
    OutputEnable { port: SignalId },         // <p>_oe (çift yönlü port)
}

// --- Sabitler: tek değerlendiricinin sonucu. Değer, değer kümesinde bir
// değerdir (tamsayı), bit deseni değil; bit deseni kodlamadan türetilir.
pub struct Const {
    pub value: ConstValue,
    pub value_set: ValueSetId,
    pub origin: ConstOrigin,                 // Literal | Named { def: SourceDef } | Folded
}
pub enum ConstValue {
    Int(WideInt),                            // gösterim açık soru (§10): i128 mi, MAX_WIDTH bit mi
    Bool(bool),
    Trit(i8),
    Enum { enum_id: EnumId, variant: u32 },
    Struct(Vec<ConstId>),
    Array(Vec<ConstId>),
}

// --- İfadeler: tipli, örtük dönüşüm yok (G9).
pub struct Expr {
    pub kind: ExprKind,
    pub value_set: ValueSetId,
    pub encoding: EncodingId,
    pub origin: Origin,
}
pub enum ExprKind {
    Const(ConstId),                          // sabit ifade yok, katlanmış değer var
    Read(SignalId),
    Index { base: ExprId, index: ExprId },   // dizi elemanı ya da bit; index işaretsiz (V13)
    Slice { base: ExprId, lo: u32 },         // genişlik encoding'de
    DynSlice { base: ExprId, start: ExprId },
    Unary(UnOp, ExprId),
    Binary(BinOp, ExprId, ExprId),           // işlenenler aynı kodlamada (V1)
    Mux { sel: ExprId, then_: ExprId, else_: ExprId },
    Case { scrut: ExprId, arms: Vec<CaseArm>, default: Option<ExprId> }, // yalnız canlı kollar
    Concat(Vec<ExprId>),
    Resize { arg: ExprId, kind: ResizeKind }, // Zext | Sext | Trunc
    Convert { arg: ExprId, kind: ConvertKind }, // değer kümesi değişimi: As, TritToInt, ...
    Pack(ExprId), Unpack(ExprId),            // UnpackedArray <-> PackedArray (#443)
    TritMul { trit: ExprId, other: ExprId }, // çarpansız eşleme (ADR-0062) adıyla
}

// --- Süreçler.
pub enum Process {
    Comb { drives: Vec<SignalId>, body: Block },
    Ff {
        clock: ClockNetId,                   // ağ; alanı ClockNet.domain
        reset: Option<ResetBinding>,         // hangi reset teli, senkron mu
        on_reset: Vec<(SignalId, ConstId)>,  // Reg.reset'ten türetilir; sabit dışı yazılamaz
        body: Block,
    },
}

// --- Köprüler ve reset senkronizörleri: ayrı düğümler (G6).
pub struct Bridge {
    pub kind: BridgeKind,                    // Sync { stages: 2 | 3 } | Builtin { inst: InstanceId }
    pub src: SignalId,
    pub src_domain: DomainId,                // #421: kaynak saati alandan, adla değil
    pub dst: SignalId,
    pub dst_clock: ClockNetId,
    pub capture: Option<SignalId>,           // HelperRole::SyncCapture
    pub stages: Vec<SignalId>,               // HelperRole::SyncStage
    pub origin: Origin,
}
pub struct ResetSync {
    pub raw: SignalId,
    pub clock: ClockNetId,
    pub spec: ResetSpec,
    pub out: SignalId,
    pub stages: Vec<SignalId>,
    pub origin: Origin,
}

// --- Örnekler: her port bir kez bağlanır (V15; #229).
pub struct Instance {
    pub target: InstanceTarget,              // Module(ModuleId) | Extern { .. } | Builtin(prim)
    pub conns: Vec<(PortIndex, Conn)>,       // port başına tek kayıt
    pub clock_outputs: Vec<ClockNetId>,      // ADR-0150 Karar 2
    pub origin: Origin,
}

pub struct Module {
    pub name: Symbol,
    pub signals: Arena<Signal>,
    pub exprs: Arena<Expr>,
    pub clock_nets: Arena<ClockNet>,
    pub procs: Vec<Process>,
    pub instances: Arena<Instance>,
    pub bridges: Arena<Bridge>,
    pub reset_syncs: Arena<ResetSync>,
    pub props: Vec<Property>,                // kontratın alanı açık (bugün "ilk saat" kuralı iki yerde)
    pub origin: Origin,
}

// --- Köken (G5). Kimlik arena indeksidir; Span.ctx'e dayanmaz.
pub struct Origin { pub span: Span, pub expansion: Option<ExpansionId> }
pub struct Expansion {
    pub kind: ExpansionKind,                 // For { iter: u32 } | Generic { args } | FnCall | StructField { path }
    pub site: Span,
    pub parent: Option<ExpansionId>,
}
```

**Dış incelemenin taslağından alınanlar** (v0.1.4, fd341c37): arena tabanlı
`Design`/`Module`; `Process::{Comb, Ff}` ve `on_reset`'in süreçte açık
durması; `Resize`'ın açık düğüm olması ("örtük dönüşüm yok"); yalnız canlı
kolları taşıyan `Case`; `Bridge` ve `Helper` sinyallerinin ayrı düğüm
olması; `Origin { span, expansion }` ve açılım arenası; port sırasının IR'de
sabitlenmesi; IR crate'inin bağımlılığının yalnız `volt-span` olması; her
geçişten sonra doğrulayıcı; gölgeyle başlayan göç.

**Değiştirilenler.**

| İncelemede | Burada | Neden |
|---|---|---|
| `Shape { width, signed }` "tek genişlik gösterimi"; `Signal.shape` ve `Expr.shape` | `ValueSet` + `Encoding` (genişlik, yorum, düzen) | ADR-0139 §3: değer kümesi ve kodlama ayrı taşınır. `Shape` ikisini birleştirir; Trit'in `01`/`11` kodu, enum kodu, struct düzeni yine dağınık kalırdı. İnceleme ADR-0139'dan sonra yazıldı (ADR-0139 v0.1.4'te vardı) ama onu anmaz. |
| `Signal.repr: Repr` (Bits, Enum, Trit, Packed, Leaf) | `Encoding.layout` | `repr` kodlamanın bir parçasıydı ama genişlik ayrıca `shape`'teydi; iki yer. |
| `Signal.domain: DomainRef` (`Clock(ClockId) \| Const \| Async`) | `Timing` + `Domain` + `ClockNet` | ADR-0150 (v0.1.4'ten sonra): CDC ve R5 alan, R6 ağ, E3010 port sayar. Tek bir `ClockId` bu üçünü ayıramaz; #79 tam bu karışıklıktan çıktı. Örnek saat çıkışı kendi alanını açar (`DomainSource::InstanceClock`). |
| `ClockDomain { clock: SignalId, edge, reset }` alanın saati tek sinyal | alan birden çok `ClockNet` taşıyabilir | ADR-0150: aynı alanda iki saat portu bir alandır, iki ağdır. |
| `ExprKind::Const(BigUint)` | `Const(ConstId)` → `Const { value, value_set, origin }` | G3: değer tek değerlendiricinin sonucudur ve değer kümesinde bir değerdir (işaretli olabilir); köken tanılar için gerekir. |
| `Reg { reset: Option<Const> }` | `Reg { reset: Option<ConstId> }` | Aynı fikir; ADR-0151 (v0.1.4'ten sonra) onu dilin kuralı yaptı. |
| `Mem { depth }` ayrı tür; `MemRead` | `Array` değer kümesi + `UnpackedArray` kodlaması; `Index`; bütün dizi ataması `Pack`/`Unpack` | #443 (v0.1.4'ten sonra açıldı): dizi register'ının genişliği tek yerde; paketli ↔ paketsiz geçiş açık. |
| `name: Symbol // çakışmasız, SV'de geçerli` | `src_name` + `sv_name` | G4: kaynak adı korunur; SV adını tek bir adlandırma geçişi verir (bugün `sv_collisions.rs` metinden ad ayrıştırıyor). |
| `enums: Arena<EnumLayout>` | `Encoding.layout = EnumCodes(id)` | kodlama tek tabloda. |
| İlk üç adım: gölge kurulum, köprüler, ifadeler | Aşama 1 tek değerlendirici, 2 gölge kurulum, 3 bildirimler ve köprüler | §8: en büyük açık sessiz yanlış ailesi sabitlerdedir ve crate'i beklemeden kapanabilir. |
| Doğrulayıcı altı kural | on dokuz kural, her biri bir tanının ikinci denetimi (§7) | ADR-0113'ün biçimi: her kural bir tanıya bağlanır. |

## 7. Doğrulayıcının kuralları

Doğrulayıcı her geçişten sonra koşar ve ihlalde iç hata verir (kullanıcı
tanısı değil: tanı TD'nindir, doğrulayıcı onun ikinci, bağımsız denetimidir).
Kuralların bazısı TD'nin bir kuralını yeniden hesaplar; bu ADR-0137'nin
"bir kez" kuralına aykırı değildir, çünkü doğrulayıcı çıktı üretmez, yalnız
reddeder (genişlik gölgesiyle aynı gerekçe). Kullanıcı ikilisinde koşup
koşmayacağı açık sorudur (§10).

| # | Kural | İkinci denetimi olduğu tanı | Bugün bu kuralın ihlali nerede görülür |
|---|---|---|---|
| V1 | Her `Expr`'in kodlaması, işleneninin kodlamasından operatör kuralıyla (ADR-0025, ADR-0041) yeniden hesaplananla aynı; ikili operatörün işlenenleri aynı kodlamada | E2001, E2003 | genişlik gölgesi (yalnız test, yalnız `width_of`) |
| V2 | Atamanın hedefi ve kaynağı aynı kodlamada (dönüşüm `Resize`/`Convert`/`Pack` olarak açık) | E2001, E2010 | #443 Verilator'da (`CASTSIZE`) |
| V3 | Her sinyalin her biti en çok bir süreç, örnek ya da port tarafından sürülür | E4001 | |
| V4 | Her çıkış portu ve kullanılan her sinyal tamamen sürülür | E4002, E4012 | #328 |
| V5 | `Comb` süreci `drives`'ındaki her sinyali her yolda atar (mandal yok) | E0008 ve sürücü analizi; tek bir tanıya karşılığı ölçülmeli | |
| V6 | `Ff` gövdesinde yazılan her sinyal `Reg`; `Comb`'da `Reg` yazılmaz | E0019, E0020 | üreticinin `unreachable!`'ları (`lib.rs:2074`) |
| V7 | `Ff`'nin saat ağının alanı kenarlı (`Edge::None` değil) | E3016 | `flop_audit.rs:232` `audit_edge` (aynası) |
| V8 | Bir `Reg`'i yazan bütün `Ff`'ler aynı alanda | E3011 | |
| V9 | Bir sürecin okuduğu sinyal hedefle aynı alanda, `Timeless` ya da arada bir `Bridge` var; `Bridge`'in iki ucu farklı alanda | E3001; W3002 | E3001 TD'de tek; üretici ve kısıt modeli kendi kopyalarıyla (#421, #372) |
| V10 | Her `ClockNet`'in bir `Domain`'i var; `Timeless` ya da hata alanlı saat yok | E3002; #208 sınıfı | #208 sessizdi |
| V11 | Otomatik reset portunu örnekleyen saatler alan başına bir; ikiden çok alan → paylaşım; R6 ağ sayar | E3003, W3010 (ADR-0150 Karar 3) | `reset_free_clock` (üretici) ADR-0150 öncesi kuralı yorumunda taşır |
| V12 | Güven seviyesi yüksek bir sinyal daha düşük seviyeli bir hedefe akmaz | E3009 | #209'un güven kısmı, #210, #211 |
| V13 | Sabit indeks ve aralık tabanın sınırında, `hi ≥ lo`; dinamik indeks ve kaydırma miktarı işaretsiz değer kümesinde; sabit kaydırma miktarı 0 ile genişlik arasında | E2006, E2007, E2003 (ADR-0146, -0147, -0149), E2024 | #500, #465, #475, #480, #488 |
| V14 | Her `Const`'un değeri kendi değer kümesine sığar | E2010 | #214 |
| V15 | Bir örnekte her giriş ve saat portu tam bir kez bağlı | E4011 | #229 |
| V16 | Bir modülde `sv_name`'ler tekil ve hedef dilin ayrılmış sözcüğü değil | E1003, E1013 | `sv_collisions.rs:152` (güvenlik ağı), #154 |
| V17 | Trit kodlamalı bir sinyale yazılan değer Trit değer kümesinden; `TritCodes`'un geçersiz kodu üretilmez | E2009, E2011, E2003 (ADR-0142) | #434 (kapandı) |
| V18 | Her kodlamanın genişliği 1..=`MAX_WIDTH` | E2025 | #418 (kapandı) |
| V19 | Her `Reg.reset` bir `ConstId`'dir ve `Ff.on_reset` ondan türetilmiştir | E2021 (ADR-0151) | #209 (kapandı) |

Her kural için IR'yi elle bozan bir test (kuralın yakaladığını gösterir) ve
derlemin hiçbir biriminde kuralın ihlal edilmediğini gösteren bir test
(ADR-0136 Aşama 1'in derlemi). Kural bir güvenlik özelliğini (V9–V12)
koruduğu için tohumlu hata derlemine (ADR-0113) bir tür eklemek
düşünülmelidir: TD'nin tanısını devre dışı bırakan mutantı doğrulayıcı
yakalamalıdır.

## 8. Göç aşamaları

Her aşama: dil ve tanılar değişmez (bulunan sessiz yanlış kendi issue'su
ve ADR-0100'le); üretilen çıktı derlemde bayt bayt aynıdır (ADR-0136'nın
yöntemi: main ve dalın ikilileri `tests/ui`, `tests/fixtures`,
`tests/real_bugs`, `examples`, `templates`, `demo` ve kitap blokları
üzerinde `volt check --format json` ve `volt build --single-file
--emit=sva,sdc,xdc,rust,c,regmap`). Fark testi (ADR-0108), metamorfik test
ve `real_bugs` değişmeden geçer.

### İlişki: #407 Aşama 2, ADR-0141 ve sabitler ailesi

- **#407 / ADR-0136 Aşama 2** "bilgi bilgi geçiş"tir: genişlik, işaret,
  sabit değer, takma ad, saat alanı. ADR-0141 (`prev()`), ADR-0145 (Trit
  aritmetiği) ve ADR-0148 (Trit literali) bu aşamanın adımlarıdır ve
  ADR-0141'in kanalını kullanır. Aşağıdaki Aşama 1, #407 Aşama 2'nin "sabit
  değer" adımıdır; Aşama 3 ve 4 genişlik, işaret ve saat alanı adımlarını
  IR üzerinden tamamlar; Aşama 6, #407 Aşama 3'tür.
- **ADR-0141'in kanalı** Aşama 1'de büyür (sabit değerler), Aşama 4'te
  IR'nin içine taşınır, Aşama 6'da kalkar.
- **Sabitler ailesi** (#422, #490, #491, #498, #500): **IR'nin ilk adımı
  olarak, ama IR crate'ini beklemeden.** Gerekçe:
  1. İki sessiz yanlış (#490, #500) ve bir geçersiz SV (#498) bugün açıktır;
     IR crate'i birkaç aşama sonra gelir.
  2. Aileyi IR'den **önce**, değerlendiricilerden birini ötekine uydurarak
     kapatmak ölçüldü ve yeni ayrışma üretti (ADR-0151 "Reddedilenler":
     sabitten seçimle genişletilen TD değerlendiricisi #498'i doğurdu).
     Aile iki değerlendiricinin farkıdır; kapatmanın yolu birini kaldırmaktır.
  3. IR'nin `Const` düğümü (G3) tek değerlendiricinin sonucunu ister;
     Aşama 1'in tablosu o sonucu üretir. Yani iş IR için de yapılmış olur,
     iki kez yapılmaz.
  4. Değer gösterimi (#207'nin i128 sınırı) ve `as`'ın sabitteki anlamı
     (#422) bu adımda bakımcının kararını ister (§10); IR veri yapısı o
     karara bağlıdır, sırası da bu yüzden öndedir.

### Aşama 1 — Tek sabit değerlendirici, sonuç kanalda (ayrıntılı)

**Ne.**

1. TD'nin `ConstEvaluator`'ı tek değerlendirici olur. Eksikleri kapanır:
   sabitten bit ve aralık seçimi (#500), `as`'ın kesmesi (#422; anlamı
   ADR-0115'in ve `shift_amount`'un bugünkü kesmesiyle aynı mı, bakımcının
   kararı), değer gösterimi (#207, §10), E2024'ün negatif miktar metni
   (#491). Her eksik ayrı PR'dır.
2. `TypeckResult::checked_types` her sabit ifadenin değerini de yazar
   (`CheckedTypes::const_value(idx, span) -> Option<CheckedConst>`).
   Enum varyant değerleri ve kodları da tabloya girer; `variant_value`
   (`consteval.rs:628`) ile ORTAK `enum_layout` tek hesaba iner (#498).
3. Üreticinin sabit okuyan yerleri (§2.3, §2.4) tablodan okur:
   `eval_const` (`expr.rs:213`) tablodan okur; tablo cevap vermiyorsa ORTAK
   değerlendiriciye düşmez, bugünkü tanısını (E0003 ya da E2005) verir
   (ADR-0141 Karar 5'in "varsayılan yok" kuralı). `fold_literal_arith`, `literal_value`, `shift_amount`'un kendi
   kesmesi kalkar.
4. fn açılımının ve struct indirgemesinin kopya düğümleri için
   `InlineNotes::origins` ve `StructNotes`'un köken eşlemesi kullanılır
   (#463'te Trit için kuruldu).

**Nasıl sınanır.**

- **Sabit gölgesi** (ADR-0136 Aşama 1'in biçimi, yalnız testte): derlemde
  üreticinin her `eval_const` sonucu TD'nin değeriyle karşılaştırılır;
  (a) iki değer farklı, (b) bir taraf değer vermiyor, (c) dilin tanımladığı
  fark. Aşama 1'in ilk PR'ı yalnız gölgeyi ekler ve sayıları yazar; katı
  hâl (a = 0, b = 0) geçişten önce.
- **Fark testi**: `crates/volt-difftest`'e sabitten seçim, geniş literal,
  `as`'lı sabit, enum varyant ifadesi biçimleri (model spec'ten).
- **`real_bugs`**: #490, #500, #498'in en küçük örnekleri; önce kırmızı.
- **Çıktı karşılaştırması**: derlemde bayt bayt aynı; fark yalnız bu
  issue'ların girdilerinde.

**Kapatacağı issue'lar.** #490, #500, #498, #422 (sabit kısmı; `DomainInfo.reset`
varsayılanı ayrı), #491 (metin). #214 değerin tipine sığmasının denetimiyle
(V14'ün TD karşılığı) bu aşamada kapanabilir. Üreticinin E0003/E2005'lerinden
sabite bağlı olanlar kalkar.

**Geri alınabilirlik.** Her değişiklik ayrı PR'dır; tablodan okuma bir
fonksiyonda (`eval_const`) toplandığı için geri almak o fonksiyonu eski
gövdesine döndürmektir. Gölge testi kalır ve geri dönüşü ölçer. Kullanıcıya
açık yeni seçenek yoktur.

**Ölçüt değişimi (§9).** Değerlendirici sayısı: üreticiden ORTAK ve
`literal_value` çekilir; ORTAK `const_eval` yalnız `bit_width`, `struct_signals`,
test dili ve LSP'de kalır (izin listesine alınır, ADR-0137 §4'ün biçimi).

### Aşama 2 — IR crate'i ve gölge kurulum (ayrıntılı)

**Ne.**

1. IR tiplerinin crate'i (§6) ve kurucu (yer §10'un kararı). Kurucu
   AST'yi, `ResolveResult`'ı, `TypeckResult`'ı (tablo dahil),
   `DomainResult`'ı ve `DeadArms`'ı okur; her modül için sinyalleri (değer
   kümesi, kodlama, zaman modeli), süreçleri, örnekleri, köprüleri ve reset
   senkronizörlerini kurar.
2. Kimse IR'yi okumaz. Kurucu yalnız testte koşar (genişlik gölgesindeki
   gibi bir cargo özelliği; kullanıcı ikilisine girmez, ADR-0136 §4'ün
   gerekçesi).
3. Doğrulayıcı (§7) kurulan her IR üzerinde koşar.

**Nasıl sınanır.**

- **IR gölgesi** (`ir_shadow_tests`): derlemin her biriminde (a) her
  sinyalin IR kodlama genişliği ile üreticinin `symbols`'taki `Sig`'i, (b)
  IR'nin köprü listesi ile üreticinin ürettiği senkronizörler (`sync_bridges`)
  ve kısıt modelinin köprüleri (`constraints/walk.rs` `sync_bridge`), (c)
  IR'nin reset senkronizörleri ile üreticininkiler karşılaştırılır.
  Ayrışmalar ADR-0136 §1'in üç sınıfına ayrılır. #443'ün dizi register'ı
  burada (a) olarak görünmelidir; görünmüyorsa gölge eksiktir.
- **Doğrulayıcı derlemde temiz**: `tests/ui/pass`, `examples`, `templates`,
  kitap blokları; her kural için IR'yi bozan bir test.
- **Çıktı karşılaştırması**: üretici değişmediği için derlemde bayt bayt
  aynı (yalnız test derlemesinde yeni kod).
- **Mutasyon kapısı**: kurucu ve doğrulayıcı `src/` altında olduğu için
  kapsamdadır (ADR-0109); kaçan mutant ya testle öldürülür ya
  sınıflandırılır.

**Kapatacağı issue'lar.** Doğrudan yok. Gölge yeni sessiz yanlış
bulabilir: her biri `silent-wrong` issue'su olur (§10 son soru: sıra).

**Geri alınabilirlik.** Tamamen: yeni crate ve test; üretim yolu
değişmez. Crate silinirse eski hâle dönülür.

### Aşama 3 — Bildirimler ve köprüler IR'den (ayrıntılı)

**Ne.**

1. Üretici her sinyalin bildirimini (port, tel, `let`, register, dizi
   register'ı, yardımcı) IR'nin `Signal` ve `Encoding`'inden yazar;
   `sig_of_typeref`, `signal_sig`, `port_sig`, `array_reg_sig`,
   `leaf_sig`, `wide_int_type` bildirim için kullanılmaz.
2. `sync()`, `sync3()` ve reset senkronizörleri IR'nin `Bridge` ve
   `ResetSync` düğümlerinden yazılır; yardımcı adları IR'nin `sv_name`'idir
   (`sv_collisions.rs`'in ad ayrıştırması kalkar).
3. Kısıt modeli (`volt-hir/src/constraints/walk.rs`) köprüleri ve kaynak
   saatlerini IR'den okur: `sync_bridge`, `builtin_bridge`,
   `driver_clock_depth` (derinlik 8), `feeding_raw` kopyası kalkar.
4. `count_ident` ve `silence_unused_resets` IR'nin kullanım bilgisini
   okur (bir telin okunması, bir reset'in kullanılması).

**Nasıl sınanır.**

- Aşama 2'nin gölgesi bu aşamanın her PR'ından önce ilgili bilgide (a) = 0,
  (b) = 0 gösterir (ADR-0136 §2'nin kuralı: ayrışması kalan bilgi geçmez).
- Çıktı karşılaştırması: SV, SVA, SDC ve XDC bayt bayt aynı; #421 ve
  #372'nin girdilerinde fark beklenir ve o issue'ların PR'ındadır.
- `real_bugs`: #421, #372, #443 (#443 için bakımcının kararıyla: bütün
  dizi ataması açık `Pack`/`Unpack` ile kabul mü, tanı mı).
- Verilator lint işi (`VOLT_REQUIRE_TOOLS=all`) ve SDC'nin OpenSTA
  denetimleri değişmeden geçer.

**Kapatacağı issue'lar.** #421, #372, #443; olası #219 ve #154 (gölge
gösterirse). `reset_free_clock`'un eskimiş kuralı (§2.5) kalkar.

**Geri alınabilirlik.** Bilgi grubu başına PR (bildirimler, köprüler,
kısıt modeli ayrı); her biri eski fonksiyonu silmeden önce bir PR boyunca
gölgeyle yan yana durabilir. Kısıt modelinin geçişi üreticiden bağımsız
geri alınabilir.

### Aşama 4–6 (özet)

| Aşama | Ne | Nasıl sınanır | Kapatacağı | Geri alınabilirlik |
|---|---|---|---|---|
| 4. İfadeler | `expr.rs` ve `let_width.rs` IR `Expr`'den yazar; `width_of`, `own_width`, `untyped_let_sig`, `binary_range`, `value_arms`, `enum_match_plan`, `dead_arms` kalkar; kanal IR'ye taşınır | genişlik gölgesi IR'ye karşı; fark testi; bayt bayt aynı | #467; #215/#216/#328/#331 sınıfı yapısal olarak | ifade türü başına PR |
| 5. Açılımlar | fn açılımı ve struct indirgemesi üreticiden kurucuya; generic ve `for` açılımı ayrıştırıcıdan kurucuya (ADR-0137 §3.3) | sınıflama gölgesi (ADR-0137 §4) #415 farkını kaybeder; `Span.ctx` sınırına IR kimliği bağlı değil; bayt bayt aynı | #484, #415; ayrıştırıcının iki değerlendiricisi | en riskli aşama; açılım türü başına |
| 6. Tek girdi | `volt-sv-emit`'in `volt-ast` bağımlılığı kalkar (ADR-0136 Aşama 3); `CheckedTypes` kalkar; kapısız `emit()`/`emit_full()` yalnız IR alır; `volt-sw-emit` ve test simülasyonu da IR okur | `Cargo.toml`'da bağımlılık yok; derleme | ADR-0005'in katman maddesi (yerini alma) | geri dönüş yok; önceki aşamalar tamamlanmış olmalı |

## 9. Ölçütler

Göç ilerledikçe küçülmesi gereken sayılar. Küçülmüyorsa göç hedefini
tutturmuyor demektir.

| Ölçüt | Bugün (2026-11-30, 40980640) | Nasıl ölçülür | Hangi aşama küçültür |
|---|---|---|---|
| Üreticinin kendisi hesapladığı bilgi satırı | 76 K + 3 Kr (83 satırda; §2) | §2'nin tabloları yeniden sayılır | 1 (sabit satırları), 3 (bildirim, alan, köprü), 4 (ifade); hedef 0 |
| Üreticinin TD tablosundan okuduğu fonksiyon | 6 | grep `checked` | önce artar (1), sonra IR'ye taşınır ve 0 olur (6) |
| Sabit değerlendirici | 8 (ana iki: TD, ORTAK) | §2.7'nin listesi | 1: üreticiden ORTAK ve `literal_value`; 5: ayrıştırıcının ikisi; hedef: TD + test dilinin u64 modeli (ayrı karar) |
| Üreticinin kendi verdiği tanı kodu | 18 kod, 49 yer; yalnız üreticide: E2005, W5001 | grep, test modülleri hariç | 1 (sabite bağlı E0003/E2005), 3, 4; hedef: yalnız SV'ye özgü tanılar (E1013 gibi) |
| Known bugs'ta sessiz yanlış | 21 madde; IR'nin sınıfında 9 (§3.2) | `book/src/limitations.md` | 1: #490, #500 (#214); 3: #421, #372 (#154, #219); 4: #467; 5: #484 |
| Known bugs'ta sabitler ailesinden açık hata | #422, #491, #498 (ve #443) | aynı | 1 ve 3 |
| Mutasyon dışlamaları (`.cargo/mutants.toml` `exclude_re`) | 46 (A1 10, A2 35, karma 1, C 0); `volt-sv-emit` 16, `volt-syntax` 18, `volt-hir` 10, `volt-driver` 2 | `exclude_re` girdileri ve `# expect:` yolları | üreticinin silinen fonksiyonlarıyla (`expr.rs` 8, `let_width.rs` 3, `structs/mod.rs` 3, `trit.rs` 2); yeni kurucu yeni dışlama getirmemeli |
| `unreachable!` sözleşmesi (üretici) | 10; 6'sı "flop_audit reddeder" | grep | 3–4: IR'nin şekli (Reg/Wire ayrımı) ifade edemez hâle getirir; hedef 0 |
| `struct Emitter` alanı / elle `.clear()` | 41 / 14 | okuma | 3–4; modül başına taze bağlam |
| AST kopyasından gelen, kökle eşleşmeyen ifade | 699 (2026-11-24) | genişlik gölgesinin çıktısı | 5; hedef 0 |
| `volt-sv-emit`'in `volt-ast` bağımlılığı | var | `Cargo.toml` | 6; hedef yok |
| `real_bugs` derlemi | 49 dosya; IR'nin sınıfındaki açık issue'ların (#421, #443, #490, #498, #500) dosyası yok | `ls tests/real_bugs/*.volt` | her kapanışla artar (ADR-0117) |

Bağlam için (IR'ye bağlı değil): metamorfik testin bilinen hataları 5
girdi (#211, #298, #415); tohumlu hata `KNOWN_MISSES` 2 (#358). #415'in
girdisi Aşama 5'te kalkmalıdır.

## 10. Açık sorular

Her biri bakımcının bir ADR'de karar vermesi gereken tek bir soru.

1. **IR'nin yeri:** tipler yeni bir crate'te, kurucu `volt-lower`'da mı
   (ADR-0010'un CIRCT maddesi değişir), hepsi `volt-lower`'da mı, yoksa
   hepsi yeni bir crate'te ve `volt-lower` CIRCT için yer tutucu mu kalır?
   Karar (2026-12-08): tipler ve kurucu yeni bir crate'te (ör. `volt-ir`),
   `volt-lower` CIRCT için yer tutucu kalır, ADR-0010 değişmez; ADR-0171.
2. **`volt-lower`'ın geleceği (#98):** IR'nin kurucusu mu olur, CIRCT
   yer tutucusu olarak mı kalır, yoksa kaldırılır mı?
   Karar (2026-12-08): CIRCT yer tutucusu olarak kalır (soru 1'in
   kararı); ADR-0171.
3. **Sabit değer gösterimi:** i128 mi kalır, `MAX_WIDTH` bitlik keyfi
   genişlikte bir tamsayı mı olur (yeni bağımlılık mı, kendi tipi mi), yoksa
   (genişlik, bit deseni) mi?
   Karar (2026-12-08): i128 kalır; ADR-0171.
4. **Tek değerlendiricinin yeri:** TD'nin `ConstEvaluator`'ı mı, yeni bir
   ortak modül mü, yoksa IR kurucusu mu?
   Karar (2026-12-08): TD'nin `ConstEvaluator`'ı; değerleri
   `CheckedTypes`'ta, arka uçlar oradan okur; ADR-0171.
5. **`as`'ın sabitteki anlamı (#422):** TD değerlendiricisi `as uN`'yi 2^N
   modunda mı keser (bugün üreticinin `shift_amount`'u gibi), yoksa değer
   korunup sığma denetimi mi yapılır?
   Karar (2026-12-08): ADR-0167 Karar 2 cevaplar (`as uN` 2^N modunda
   keser, her denetim kesilmiş değeri görür); ADR-0171.
6. **ORTAK `const_eval`'ın kalan çağıranları** (`bit_width`,
   `struct_signals`, test dili, LSP hover): TD'nin sonucunu mu okur, izin
   listesinde mi kalır, yoksa kaldırılır mı?
7. **Test dilinin u64 değerlendiricisi:** TD'nin değerlendiricisine mi
   bağlanır, yoksa üretilen C++'ın modeli olarak ayrı mı kalır?
8. **Açılımların taşınma zamanı (Aşama 5):** ifadelerden önce mi,
   sonra mı, yoksa her açılım türü kendi ADR'siyle mi?
9. **SV yazıcısı:** string şablon kalır mı, yoksa IR ile metin arasına
   yapısal bir SV ağacı mı girer?
10. **Doğrulayıcı nerede koşar:** yalnız testte mi, debug derlemede mi,
    yoksa her derlemede (ihlal iç hata) mı?
11. **Kısıt modeli ve sürücüler:** `volt-hir/src/constraints` ve
    `volt-sw-emit` IR'yi okur mu (Aşama 3 ve 6), yoksa kendi yollarında mı
    kalır?
12. **Kapısız API:** `emit()`/`emit_full()`/`emit_full_opts()` (boş tabloyla,
    tip denetimi olmadan) kalkar mı, yalnız teste mi iner, yoksa IR alır mı?
13. **Kodlamanın sahibi (ADR-0139 §2):** IR'nin `Encoding`'i `volt-ast`'in
    katmanından (`Scalar`, `enum_layout`, `struct_layout`) mı doldurulur,
    yoksa katman IR'ye mi taşınır?
14. **#443'ün anlamı:** bütün dizi register'ı ataması (paketli ↔ paketsiz)
    açık dönüşümle kabul mü edilir, yoksa tanı mı alır?
15. **Gölgenin bulduğu yeni ayrışmalar:** IR geçişi her (a) ayrışmasının
    issue'su kapanana kadar o bilgide bekler mi (ADR-0136 §2'nin kuralı),
    yoksa bilinen listeyle mi ilerler?
   Karar (2026-12-08): yeni ayrışma issue alır (sessiz yanlışsa ADR-0100
   ve üç günlük pencere), gölge bilinen listeyle ilerler, o bilgi issue
   kapanana kadar IR'ye taşınmaz; ADR-0171.

## 11. Yöntem ve dış incelemenin iddiaları

**Yöntem.** Kod okuması ve grep; derleme, test, mutasyon, coverage ve
fuzz koşturulmadı. Sayılar 2026-11-30'da `main` 40980640'ta ölçüldü;
ölçümler (2026-11-30'un #209 ölçümleri dahil) PR #499'un açıklamasından ve
ADR-0151'den alındı; ADR-0136 §5'in gölge sayıları 2026-11-24 koşusudur ve
yeniden koşturulmadı. Issue mekanizmaları issue gövdelerinden okundu.

**Dış inceleme.** fd341c37'de (Volt 0.1.4, 2026-11-26) yazılmış bir dış
inceleme bir RTL IR taslağı önerdi. Bu not onu bir girdi olarak kullandı;
iddiaları bugünkü `main`'de kodla denetlendi. v0.1.4'ten bu yana 21 commit
var; `volt-sv-emit/src` +279/−27 satır değişti (18 285 → 18 502). Arada
gelen ADR'ler: ADR-0142–ADR-0151 (Trit'te `~`, indeks ve kaydırma tipleri,
Trit literali, saat kimliği, reset değeri). İncelemenin yazıldığı gün
ADR-0139 ve ADR-0141 vardı; ADR-0150 ve ADR-0151 yoktu.

| # | İddia | Sonuç | Kanıt (bugün) |
|---|---|---|---|
| 1 | `volt-lower`'ın `src/` dizini boş | **yanlış** (v0.1.4'te de) | `crates/volt-lower/src/lib.rs`: 4 satır, bir belge satırı ve bir lint özniteliği; kod yok |
| 2 | Üretici başlığı "F0, string template … kaba çıkarım" | doğrulandı | `volt-sv-emit/src/lib.rs:1`–`5` |
| 3 | Kendi sembol tablosu, `collect_domains`, sabit katlaması, enum çözümü, `untyped_let_sig` | doğrulandı | `lib.rs:888`, `:859`; `expr.rs:213`, `:227`, `:1530`; `enums.rs:81`, `:118`; `let_width.rs:76` |
| 4 | `count_ident` üretilen metinde ad sayar; yorumdaki ad "kullanım" sayılabilir | mekanizma doğrulandı; yanlış sayım **doğrulanamadı** | `lib.rs:250`; taranan metinde üretilmiş yorumlar var (`lib.rs:1936` `// CDC synchronizer: …`, `lib.rs:685`, `sva.rs:550`), kullanıcının modül belge yorumu taramadan sonra eklenir (`lib.rs:1306`); aranan adların bu yorumlarda geçtiği bir girdi bulunamadı. Ek bulgu: `reset_sync.rs:155`–`160` `chain_referenced` sözcük sınırı aramaz |
| 5 | `silence_unused_resets` port satırlarını `split_whitespace` ile ayrıştırır | doğrulandı | `lib.rs:263`, `:269`–`271` |
| 6 | Tablolar ad anahtarlı; gölgeleme `root_paths`, `loop_vars` ile | doğrulandı | `lib.rs:888`–`954`, `:924`, `:928` |
| 7 | Geçişler arası sözleşmeler `unreachable!` ile | doğrulandı | 10 çağrı; 6'sı "flop_audit reddeder" |
| 8 | ~40 alanlı `Emitter`, elle `.clear()` | doğrulandı (değişmedi) | 41 alan; 14 `.clear()` (`lib.rs:1086`–`1100`) ve dağınık üç temizlik |
| 9 | İki orkestrasyon yolu (`analyze_with` kapısız, `run_semantic_stages` kapılı) | doğrulandı, ayrıntıyla | `volt-hir/src/lib.rs:127`, `pipeline.rs:58`; sürücü ve LSP yalnız kapılı yolu çağırır, kapısız yolu yalnız testler |
| 10 | `emit()`/`emit_full()` tip denetimsiz; bu yüzden üreticide TD tanılarının kopyaları | ilk yarı doğrulandı; ikinci yarı **kısmen yanlış** | `lib.rs:340`, `:456`, `:467` boş tabloyla; ama E2005 ve E0003 TD'nin kopyası değil, yalnız üreticinin kodlarıdır; TD ile ortak olanlar E1003, E2003, E2021, E3002, E3016, E0020, E2012 |
| 11 | Katman sızıntıları (`volt-hir`'de dosya sistemi ve test dili; `volt-ast`'te `reset_chain`, `checked`, `builtin`; ayrıştırıcıda `for` açılımı ve çift yönlü port register'ı; LSP E0003 için üreticiyi çalıştırıp çıktıyı atar) | doğrulandı | `manifest_search.rs`, `extern_source.rs`, `testdata.rs`, `sim*.rs`; `parser/mono/unroll.rs`, `parser/bidir.rs`; `volt-lsp/src/analysis.rs:224` → `validate_unit` |
| 12 | `is_expansion_note` iki dilde cümle önekine bakar | doğrulandı | `volt-hir/src/lib.rs:321`–`330`, dört önek |
| 13 | `VOLT_VERSION = "0.1.3"` elle | sürüm **yanlış** (v0.1.4'te "0.1.4"; bugün "0.1.8"), çift kaynak doğrulandı | `lib.rs:76`; kayma testle korunur (`emit_tests.rs:117`, `cli_tests.rs:123`) |
| 14 | `cstree`, `thiserror` tanımlı ama kullanılmıyor | doğrulandı (değişmedi) | kök `Cargo.toml:28`, `:30`; `Cargo.lock`'ta yok |
| 15 | `Span.ctx` `u16`; taşmaya bakılmalı | doğrulandı; taşmanın bir yolu **doğrulanamadı** | `volt-span/src/lib.rs:22`; `for` açılımı `u16::MAX`'ta E2027 verir (`parser/mono/unroll.rs:441` `alloc_ctx`); generic monomorflama sayacı `saturating_add(1)` ile artırır (`parser/mono/mod.rs:541`), sınırda örnekler aynı `ctx`'i paylaşabilir; düğüm bütçesinin (ADR-0068 §4, E2027) bundan önce kesip kesmediği okumayla kesinleşmedi |
| 16 | `lvalue_sig` ters aralıkta sessizce 1 bit verir | **yanlış** (v0.1.4'te de) | `lib.rs:2403`: değerler i128, `(hi.saturating_sub(lo) + 1) as u32` `hi = lo − 1`'de 0, daha tersinde sarmış dev bir genişlik verir; kapılı yolda TD ters aralığa E2007 verir, yalnız kapısız `emit()` ulaşır |
| 17 | `tower-lsp` 0.20, `lsp-types` 0.94 | bilgi | `Cargo.toml:36`; `lsp-types` 0.94.1 geçişli |
| 18 | Kimlik span üzerinden (`decl_spans`, `use_spans`, `CheckedTypes::expr(idx, span)`) | doğrulandı | `resolve/mod.rs:77`, `:79`; `domain/rdc/facts.rs:117`; `volt-ast/src/checked.rs:75` |
| 19 | `CombGraph` hazır; kombinasyonel döngü bugün sessiz; grafik port düzeyinde | doğrulandı | `summary.rs:321`; testler `:890`, `:1008`; genel tanı yok (yol haritasında #83 "Partial") |
| 20 | `TypeArena::display`'de sabit Türkçe metin | doğrulandı; İngilizce tanıda görünüp görünmediği **doğrulanamadı** (koşturulmadı) | `volt-hir/src/ty.rs:429`, `:430`, `:438` |
| 21 | `ResetSpec`/`ResetSync`/`ResetPolarity` iki crate'te; genişlik `u16` ve `u32` | doğrulandı | `volt-ast/src/lib.rs:791`; `volt-hir/src/ty.rs:31`, `:49`, `:68`; `checked.rs:32` |
| 22 | `DeadArms` TD'de bir kez; üreticinin kendi `dead_arms`'ı | doğrulandı, inceltmeyle | kural ORTAK `match_cover.rs:94`'te tek; yaprak değerlerini üretici kendi değerlendiricisiyle hesaplar (§2.4) |
| 23 | `helper_taken`, `sync_bridges`, `sv_collisions` | doğrulandı | `lib.rs:978`, `:981`; `sv_collisions.rs` |
| 24 | `reset_assignments`'ta "her hedef register" `unreachable!` ile | doğrulandı | `lib.rs:2074` |
| 25 | GOVERNANCE.md sessiz yanlışların çoğunu iki hesaba bağlar | doğrulandı | `GOVERNANCE.md:56`–`64` |
| 26 | `prev_depth`'te `unwrap_or(1)` | doğrulandı | `past.rs:111`; yalnız kapısız `emit()` ulaşır (kapılı yolda E5017) |

**Taslağa dair iddialar.** "`Case` yalnız canlı kolları içerir; emitter'daki
`dead_arms` ve `enum_match_plan` kalkar" ve "`Origin.expansion`,
`Span.ctx: u16`'nın yerini alır" tasarım önerileridir; bu not ikisini alır
(§6). "SV ve SDC aynı köprü düğümlerinden üretilir" iddiası bugün kısıt
modelinin `volt-hir/src/constraints`'te ayrı bir sürücü saati izleyicisiyle
yaşadığını hesaba katmaz; bu not onu Aşama 3'e koyar. "İlk üç adım: gölge,
köprüler, ifadeler" sırası, incelemeden sonra ölçülen sabitler ailesi
(#490, #498, #500; 2026-11-30) yüzünden değişti (§8).
