# ADR-0183: Üretici Sabitin Değerini Okuma Yeri Başına Tablodan Okur — Geçişin Sırası, Ortak Değerlendiricinin İzin Listesi, Birlikte Yaşamanın Sonu Aşama 5

> Statü: Önerildi
> İlgili: ADR-0171 (§6'nın ikinci PR'ı tek adım değil, okuma yeri başına bir geçiştir; bu ADR sırasını, ilk iki yerini ve kalan yerlerin nedenini yazar)
> Issue: #422 (Refs; kapatmaz: #422'nin biçimleri v0.2.0'da, okuma yerlerinin geçişiyle aynı değişiklikte kabul edilir)
> Tarih: 2026-12-19 (bakımcı kararları 2026-12-19, "IR: sıradaki kararlar": E1, E2 A, E4, §10.6 A; PR-3'ün durma raporundan sonra Karar 1 B ve Karar 2 (i))
> Etkilenen: `crates/volt-sv-emit/src/expr.rs` (YENİ: `Emitter::table_const`), `crates/volt-sv-emit/src/builtin_prim.rs` (`builtin_inst_info`), `crates/volt-sv-emit/src/past.rs` (`prev_depth`), `crates/volt-sv-emit/src/scope.rs` ve `generate.rs` (döngü değişkeninin bildirim konumu koşulsuz), `crates/volt-hir/src/typeck/instance.rs` (kurala uymayan sabit argümanın değeri de tabloda), `crates/volt-driver/tests/const_eval_callers_tests.rs` (YENİ: izin listesi), `crates/volt-driver/tests/emitter_refusal_lock_tests.rs` (YENİ: #422'nin 11 biçiminin kilidi), `tests/ui/fail/4221`..`4229` (YENİ), `crates/volt-driver/tests/const_shadow_tests.rs` (`SITES`), `crates/volt-sv-emit/tests/multifile_emit_tests.rs` ve `tests/typed/mod.rs` (YENİ: `emit_sources`)
> DOKUNULMADI: üretilen SV, SVA, SDC, XDC, Rust, C ve register haritası; tanılar ve metinleri; `docs/spec/`; ADR-0171'in karar metni

## Sorun

ADR-0171 §6 Aşama 1'in geçişini tek bir PR olarak tanımlar: üretici her
sabiti tip denetiminin tablosundan okur, tablo cevap vermezse bugünkü
tanısını verir (ADR-0141 Karar 5), #422'nin E0003/E2005'leri kalkar. O
tanımın ön şartları (kökü yok = 0, (b2) reddediyor = 0) bugün sağlanmıyor
ve bir okuma yerinin geçişi o yerin bütün girdilerini birden değiştirir.
Bakımcı geçişi okuma yeri başına yaptırır (E2 A): her yer kendi başına
geçer ve geri alınabilir; o süre boyunca iki değerlendirici (tip
denetiminin `ConstEvaluator`'ı ve ortak `volt_ast::const_eval`) birlikte
yaşar.

Plan (PR-3) sabit gölgesinde yalnız uyuşan ya da iki tarafı değersiz
okuma gösteren 12 yeri seçmişti. Gölge derlemin girdileridir; derlem
dışındaki biçimler başka bir yol gösterdi (T3 ölçümü, satır içi
kaynaklarla, gölgenin kaydı ve tablonun değeri yan yana):

| Yer | Derlem dışında bulunan | Bugün | Tablo |
|---|---|---|---|
| `lib.rs::array_reg_sig` | `reg m : [u8; clog2(N)]`; 80 düzeyli sabit zinciri | E2005 | 4 |
| `lib.rs::lvalue_sig` | `r[clog2(16):3]`, `r[H:3]` (`H = clog2(16)`) | E0003 | 4 |
| `const_array_element` | `const T : [u8; 2] = [clog2(16), 3]`, `T[0]` | E2006 | 4 |
| `const_array_elements` | aynı dizinin değişken indeksli okuması | E2021 | (gölge kaydetmez) |
| `structs::const_int` | `struct P { a : bits<clog2(16)> }` | E0003 | 4 |
| `enums.rs::arm_cover` | `const K = clog2(16)`, `match a { K => .. }` | E0003 | 4 |
| `expr.rs::shift_amount` | `i8 >> clog2(256)` | E0003 | 8 |
| `expr.rs::shift_amount` | `fn f(a: i8, k: u8) -> i8 { a >> k }`, `f(x, 8)` | `x >>> 7` | yok |
| `let_width.rs::comparison_ctx` | `x == (K as u8) - 1`, `x == ~K - 1` | 9 bitte, tanısız | 4 (8 bitte yazılırdı) |
| `generate.rs::for_bounds` | 80 düzeyli sabit zinciri `for i in 0..C79` | E2021 | 4 |
| `expr.rs::part_select_from_value` | fn gövdesinde `[S -: 2]`, `[0 +: W]` (global sabit) | kabul | yok (köksüz kopya) |

Tablodan okumak bu girdilerin ya reddini kaldırır (sessiz kabul) ya da
bugün kabul edilen bir girdinin çıktısını değiştirir. Kullanıcıya görünen
hiçbir şey değişmemeli.

## Karar

### 1. Geçiş okuma yeri başınadır

Bir okuma yeri, gölgede temiz olduğunda ve derlem dışında bugün reddedilen
ya da bugün kabul edilen hiçbir girdinin sonucunu değiştirmediği
ölçüldüğünde geçer. Her yerin geçişi ayrı bir committir: o yerdeki
`eval_const` çağrısı `table_const` olur ve izin listesinden o yerin
girdisi silinir. Geri almak o commit'i geri almaktır (ilk yerin commit'i
okuyucuyu da getirir; o yer geri alınırken okuyucu kalır).

Okuyucu `Emitter::table_const`'tır: toplu sabitin yaprağını `eval_const`
gibi bildirimdeki ifadeye çevirir; ifade kök AST'nin aynı indeksli ve
aynı konumlu düğümüyse onun değerini, değilse fn açılımının kopyası
gövdedeki özgün düğümün değerini okur (`checked_value` ile aynı eşleme);
değer bu yinelemenin zinciriyle okunur (`LoopChain::of`, ADR-0182). Bunun
için döngü değişkeninin bildirim konumu artık koşulsuz tutulur (önceden
yalnız `const-shadow` özelliğinde). Tablo cevap vermezse yer bugünkü
tanısını verir; değer tahmin edilmez ve ortak değerlendiriciye düşülmez
(ADR-0141 Karar 5).

### 2. Bu PR'ın yerleri

| Yer | Neden güvenli |
|---|---|
| `builtin_prim.rs::builtin_inst_info` | sabit argüman ön uçta literaldir (E2008); generic parametre örnekte ayrıştırıcının katladığı değere açılır (`G<16>`, `G<C>` ile `C = 8`), ayrıştırıcının katlayamadığı örnek argümanı E2008 alır (`clog2`, `as`, `~` ve derin zincir) |
| `past.rs::prev_depth` | sayı ön uçta pozitif literaldir (E5017); generic parametre örnekte aynı biçimde açılır |

İki yerde de derlemin her okuması uyuşandı (91 ve 20) ve derlem dışındaki
her biçim (generic, iç içe generic, aynı modülün iki örneği, sabit adıyla
örnek argümanı) aynı değeri verdi.

Tip denetimi primitifin sabit argümanının değerini tabloya yalnız kurala
uyduğunda yazıyordu. Kurala uymayan literalin (`AsyncDualPortRam<u8, 12>`)
değeri de odur; kural ihlali ayrı tanıdır (E2025). Değer artık tabloya
girer: ön ucun reddettiği birimde üreticinin savunması (`typed::defense`)
E2025'i yine kendi denetiminden verir. Sürücü böyle bir birimi üreticiye
vermez; tablo da yalnız üreticiye gider.

### 3. Kalan yerler ve ne zaman geçtikleri

- **#422'nin biçimlerine ulaşan yerler** (bakımcı kararı Karar 1 B):
  `array_reg_sig`, `lvalue_sig`, `const_array_element`,
  `const_array_elements`, `structs::const_int`, `arm_cover`,
  `shift_amount` ve `comparison_ctx`. Bu yerlerin tablodan okuması #422'nin
  biçimlerini kabul etmenin kendisidir; E4 ile o iş v0.2.0'a aittir. O gün
  bu yerlerin geçişi #422'nin kabulüyle aynı değişiklik olur. Araya
  biçimleri ayırt eden geçici bir kapı (kuralın ikinci kopyası) yazılmaz.
  `comparison_ctx` planın listesindeydi: `as` ve `~` bugün kabul edilen
  bir karşılaştırmanın genişliğini değiştirdiği için bu gruba girer.
- **`shift_amount`'ta fn parametresi kalıcı olarak (c) sınıfındadır**
  (ADR-0171 §3): üretici çağrıyı açar ve parametreyi argümanla ikame eder.
  Değer çağrıya bağlıdır; tip denetimi gövdeyi bir kez, parametre tipiyle
  denetler ve ifadeye tek değer veremez. O okuma tablodan hiç okunmaz;
  Aşama 5'te açılım kurucuya geçince değer ara temsilin çağrı başına
  düğümünden gelir. Fn gövdesindeki global sabitin köksüz kopyası da
  Aşama 5'i (ya da kopyalara kök veren PR-5'i) bekler.
- **`part_select_from_value`**: fn gövdesinde global sabit adı
  (`[S -: 2]`, `[0 +: W]`) açılımda köksüz kopyadır (ADR-0185); tablo cevap
  vermez ve bugün kabul edilen girdinin çıktısı değişirdi. Kopyalara kök
  verildiğinde (PR-5) geçer.
- **`for_bounds`**: 64 düzeyden derin sabit zinciri bugün E2021 alır.
  Ortak değerlendiricinin derinlik sınırı (`MAX_CONST_DEPTH`) bir
  savunmadır, dilin kuralı değildir; tip denetiminde aynı sınır yoktur ve
  tablo değer verir. Geçiş girdiyi sessizce kabul ederdi. Sınırın dilin
  kuralı olup olmadığı bakımcının kararıdır (Sınırlar); geçiş o karardan
  sonradır.
- **Gölgede temiz olmayan yerler** (köksüz kopya, (b2) SV ifadesi) PR-5 ve
  #422 ile geçer. Bugün gölgede temiz olan ama planın listesinde olmayan
  `select_from_value` ve `try_emit_const_array_index` için #422'nin
  biçimlerine ulaşıp ulaşmadıkları ölçülmedi; geçişleri aynı ölçümle
  başlar.

Her kalan yerin nedeni ve onu kaldıracak adım izin listesindedir (§5).

### 4. Birlikte yaşamanın sonu: Aşama 5

İki değerlendiricinin birlikte yaşaması Aşama 5 ile kesin olarak biter
(bakımcı kararı). Aşama 5'te açılımlar (fn, struct, generic, `for`)
kurucuya taşınır; üreticinin bir sabiti ortak değerlendiriciyle bulmasının
bütün nedenleri (köksüz kopya, fn parametresi, tablonun ulaşamadığı düğüm)
ortadan kalkar. Aşama 5'in sonunda üretici ortak değerlendiriciyi
çağırmaz; izin listesinin üretici kısmı boştur. Volt-ast'in düzenleri,
test dili ve LSP de en geç o gün tablodan ya da ara temsilden okur.

### 5. İzin listesi ve onu zorlayan test

ADR-0137 §4'ün biçimi (bakımcı kararı §10.6 A):
`crates/volt-driver/tests/const_eval_callers_tests.rs` her
`crates/*/src/**/*.rs` dosyasını tarar ve iki kapının (dosya, fonksiyon)
çağıranlarını izin listesiyle karşılaştırır:

- `ALLOWED_SHARED`: `volt_ast::const_eval`'a başvuranlar (değerlendirme
  fonksiyonları, `Scope`, `Binding`, `Unknown`, `MAX_CONST_DEPTH`).
  Değerin genişlik sınırı `MAX_WIDTH` sayılmaz: değerlendirme değil, değer
  gösteriminin sınırıdır (ADR-0167) ve tip denetimi de onu okur.
- `ALLOWED_EMITTER`: üreticinin kapısı `Emitter::eval_const`'ın
  çağıranları.

Listede olmayan yeni bir çağıran, artık çağırmayan bir girdi, çağrıyı
gizleyen içe aktarma (`*`, `as`) testi ADR-0125 biçiminde düşürür. Her
girdi nedenini ve onu kaldıracak adımı taşır. Aynı test, üreticinin
testlerinde tablosuz çağrının (`CheckedTypes::default()`) yalnız
`typed::defense::emit_with_empty_table`'da kaldığını da denetler
(ADR-0185).

Bugünkü sayılar: `ALLOWED_SHARED` 13 girdi, 10 dosya; `ALLOWED_EMITTER`
20 girdi, 6 dosya (geçişten önce 22 girdi, 8 dosya).

### 6. #422'nin 11 biçiminin kilidi

Geçişte sessiz bir kabul oluşmasın diye #422'nin bugün reddedilen 11
biçiminin tanısı ve satırı `tests/ui/fail`'de kilitlidir
(`emitter_refusal_lock_tests.rs`). v0.2.0'da #422 düzeltildiğinde bu
dosyaların beklenen çıktısı bilerek değişir:

| Biçim | Dosya | Bugün |
|---|---|---|
| `bits<clog2(N)>` | `4221_width_clog2_emitter_cannot_fold.volt` | E2005 ×2 |
| `bits<~K>` | `4222_width_bit_not_emitter_cannot_fold.volt` | E2005 ×2 |
| `bits<K as u8>` | `4223_width_cast_emitter_cannot_fold.volt` | E2005 ×2 |
| `[u8; clog2(N)]` | `4224_array_length_clog2_emitter_cannot_fold.volt` | E2005 ×2 |
| `const W = clog2(16)` | `4225_const_clog2_emitter_cannot_fold.volt` | E0003 |
| `const W = 300 as u8` | `4226_const_cast_emitter_cannot_fold.volt` | E0003, W2010 |
| `const W = ~K` | `4227_const_bit_not_emitter_cannot_fold.volt` | E0003 |
| enum varyantında `5 as u8` | `498_enum_value_emitter_cannot_fold.volt` | E0003 ×3 |
| struct sabitinin alanında `clog2(16)` | `600_aggregate_const_leaf_cannot_fold.volt` | E0003 ×10 |
| indekste `clog2(16)` | `4228_index_clog2_emitter_cannot_fold.volt` | E0003 |
| kaydırma miktarında `clog2(16)` | `4229_shift_clog2_emitter_cannot_fold.volt` | E0003 |

## Sınırlar

- **Derinlik sınırı.** 64 düzeyden derin sabit zinciri üreticide E2005
  (`array_reg_sig`, `sig_of_typeref`) ya da E2021 (`for_bounds`) alır, tip
  denetiminde değer alır. Sınırın dilin kuralı (yeni bir tanı, ADR-0100'e
  göre bir karar) mı, yoksa kalkacak bir savunma mı olduğu açık sorudur;
  `for_bounds` ve `array_reg_sig` bu karara bağlıdır.
- **Gölgeden çıkan yer.** Tablodan okuyan yer ortak değerlendiriciyi
  çağırmaz; gölgede kaydı yoktur (`builtin_inst_info` 91, `prev_depth` 20
  uyuşan okuma gölgeden çıktı). O yerin doğruluğunu derlemin bayt bayt
  karşılaştırması ve yerin kendi testleri gösterir.
- `select_from_value` ve `try_emit_const_array_index` ölçülmedi (§3).

## Doğrulama

- Derlem: main'in izlediği her `.volt` dosyasında main ikilisi ve dalın
  ikilisi, `volt check --format json` ve `volt build --emit sva`; çıktı,
  çıkış kodu ve üretilen her dosya bayt bayt aynı.
- Sabit gölgesi: öteki sınıfların sayıları değişmez; uyuşan okuma 111
  azalır (gölgeden çıkan iki yer).
- `emitter_refusal_lock_tests`: 11 biçimin kodu ve satırı.
- `const_eval_callers_tests`: iki izin listesi, tablosuz çağrı, tarayıcının
  kendi testleri.

## Reddedilenler

- **Kapı** (taşınan yerde tablonun değeri yalnız ortak değerlendiricinin
  katlayabileceği bir ifadede okunur): kuralın ikinci kopyasıdır ve
  ortak değerlendiriciyle birebir aynı kalması ayrıca kanıtlanmalıdır.
  Bakımcı kararı (Karar 1): araya geçici kapı yazılmaz.
- **İki çağrı** (değer tablodan, kabul ortak değerlendiriciden): davranış
  aynı kalır ama değerlendirici o yerden çekilmez; izin listesi küçülmez.
- **Tablo cevap vermezse ortak değerlendiriciye düşmek** (`shift_amount`
  için): ADR-0141 Karar 5'in "varsayılan yok" kuralıyla çelişir (Karar 2).
