# ADR-0151: Register'ın Reset Değeri Bir Çalışma Zamanı Değeri Okumaz — ADR-0077 Karar 4 Bütün Register'lara Genişler (E2021)

> Statü: Uygulandı — 2026-11-30
> İlgili: ADR-0077 (Karar 4'ün struct register'ı için koyduğu "reset değeri sabit bir değerdir, aksi hâlde E2021" kuralı bütün tiplere genişler ve yapısal tanımı alır; struct'ta sinyal okuyan reset değeri yine E2021), ADR-0088 (açıklamalı register'ın alanı; reset değeri artık bir alana ait değildir), ADR-0052 (güven seviyesi; reset değeri hiçbir seviyeye ait değildir), ADR-0137 (kural tek fonksiyonda: ad türü `names_a_compile_time_value`'dan okunur), ADR-0041 (monomorfizasyon: generic const parametresi örneklemede literale döner), ADR-0111 (hiç örneklenmemiş şablonun SV'si yazılmaz, W1006), ADR-0136 (iki sabit değerlendirici; kural onlara dayanmaz), ADR-0100 (sessiz yanlış düzeltmesi önce kabul edileni reddedebilir; yeni kod yok, v0.1.8), ADR-0125 (help metni son hanede değişebilir), ADR-0099 (help'in deseni gidiş-dönüş yapar; kullanıcı metninde ADR ve spec yolu yok), ADR-0113 (tohumlanmış hata türü `reset.signal-value`), ADR-0117 (gerçek hata derlemi: `209_reset_value_signal.volt`), ADR-0144 (fark testinin üreteci register üretmez; ret tablosuna satır gerekmez), ADR-0167 (sabit değerlendirmenin anlamı; reset değerini değerlendirmez)
> Issue: #209
> Tarih: 2026-11-30
> Etkilenen: `crates/volt-hir/src/typeck/reset_value.rs` (YENİ: `check_reset_value`, `reads_runtime_value`, `names_a_compile_time_value`, `builtin_is_pure`), `crates/volt-hir/src/typeck/structs.rs` (`check_struct_reset` kaldırıldı), `crates/volt-hir/src/typeck/stmt.rs` (`handle_reg`), `crates/volt-hir/src/typeck/mod.rs`, `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E2021), `crates/volt-driver/tests/reset_value_tests.rs` (YENİ), `crates/volt-driver/tests/seeded_bugs/specials.rs`, `tests/ui/fail/372`–`383` (YENİ), `tests/ui/pass/170`–`171` (YENİ), `tests/real_bugs/209_reset_value_signal.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec `sv-mapping.md` §3-4 ve `const-eval.md` §0 için yama bakımcıda

## Sorun

Register'ın reset değeri (`reg r : u8 = 0`'daki `0`) reset etkinken
register'a yüklenir. Gramer orada herhangi bir ifadeye izin verir
(`RegDecl = "reg" … "=" Expr`); sabit olması gerektiği yalnız struct
register'ı için yazılıydı (ADR-0077 Karar 4, `typeck/structs.rs`
`check_struct_reset`). Öteki tiplerde reset değeri bir port, `let`,
register, ifade, `wire` ya da örnek çıkışı olabiliyordu ve bu okuma
hiçbir denetime girmiyordu:

- `domain/walk.rs` "init sabittir" varsayımıyla reset değerinin alanını
  hesaplıyor ama denetlemiyordu: başka alandan bir sinyal (`a @Fast`,
  `r` `slow_clk`'te) senkronizörsüz ve E3001'siz yükleniyordu; açıklamalı
  register'da (`reg r : u8 @Slow = a`) da. Aynı okuma `on` bloğunda E3001
  alır.
- `trust.rs` `StmtKind::Reg`'i atlıyordu: gizli bir sinyal açık bir
  register'a (`reg r : u8 @Pub = key`) ya da açık çıkışın okuduğu
  sınıflandırılmamış bir register'a E3009'suz giriyordu.
- Asenkron reset'te sinyal reset değeri standart bir flop değildir: Yosys
  0.66 `synth_xilinx` aynı 8 bitlik register'ı 8 LDCE (mandal) + 8 FDCE +
  8 FDPE ile, "Emulating async set + reset" uyarılarıyla kuruyor; genel
  `synth` 8 `$_ALDFF_PN_` ve "Async reset value is not constant!".

Ölçüm (v0.1.7, `4adc9360`; dal tabanı `ee91a160`'ta aynı): port, `let`,
register, ifade, `wire`, örnek çıkışı, başka alandan sinyal, gizli sinyal,
async reset ve dizi literalinin hepsi 0 hatayla derleniyordu; reset dalında
sinyal yazılıyordu (`if (rst) r <= a;`).

Struct kuralı ise sabitliği tip denetiminin sabit değerlendiricisine
soruyordu ve onun boşluklarını taşıyordu: sabitten bit ya da aralık seçimi
(`P { a: K[3:0] as u4, b: 0 }`) ve hiç örneklenmemiş şablonda generic
parametre (`= N`) sinyal okumadıkları hâlde E2021 alıyordu.

## Karar

### 1. Kural

Register'ın reset değeri bir çalışma zamanı değeri okursa E2021. Kural
yapısaldır: reset değerinin ifade ağacındaki her ad, ad çözümlemesindeki
türüne göre denetlenir; değeri hesaplanmaz. ADR-0077 Karar 4'ün struct
kuralı böylece bütün tiplere genişler ve aynı tanımı alır.

İzin verilen adlar pozitif bir listedir (`names_a_compile_time_value`):

- `const`, generic const parametresi, enum varyantı, tip ve struct adları
  (bakımcı kararı, 2026-11-30);
- fonksiyon adı: fonksiyon bir öğedir, modül sinyallerini göremez; değeri
  argümanlarından gelir ve argümanlar ayrıca denetlenir. `f(3)` main'de
  kabul ve SV'si doğru (`8'(8'd3 + 8'd1)`); `f(a)` E2021;
- yalnız argümanlarının fonksiyonu olan yerleşikler (`zext`, `sext`,
  `trunc`, `concat`, `replicate`, `popcount`, `clog2`): bunlar reset
  değerinde bugün E0003 alır ve aynı tanıyı almaya devam eder; ek E2021
  yok;
- `match` örüntüsünün bağladığı ad: değerini denetlenen sorgulanan
  ifadeden alır;
- hata kurtarma tanımı: ad zaten tanılandı (E1001).

Listede olmayan her tür E2021 alır: port, register, `wire`, örnek (ve
örnek çıkışı), `let`, döngü değişkeni, `extern` alan parametresi, `use`
ile getirilen ad, modül ve alan adları; yerleşiklerden `prev()` ve
`sync()`. Çözümlemesi olmayan bir ad da reddedilir. Yeni bir ad türü
eklenirse eşleme `_` kolu içermediği için derleme onu bu listeye
koymayı ister.

Literaller ad değildir: tamsayı (i128'e sığmayanlar dahil, #207), bool,
Trit literali kabul. Operatörler, `as`, `if`, `match` (sorgulanan ifade,
koşul ve kollar), dizin ve seçim (`K[0]`, `K[3:0]`, `K[2 +: 4]`), alan
erişimi, struct, dizi ve demet literalleri alt ifadeleriyle denetlenir.
`as`'ın hedef tipi denetlenmez: genişlik derleme zamanıdır (E2005).

Derleme zamanı adlarından kurulan değer hiçbir saat alanına ve güven
seviyesine ait değildir (Timeless). Böylece `walk.rs`'in "init sabittir"
varsayımı ve `trust.rs`'in reg bildirimini atlaması doğru olur; güven
geçidine ve alan çıkarımına ikinci bir kural eklenmez.

### 2. Tek kaynak (ADR-0137)

Kural tek yerdedir: `typeck/reset_value.rs`. `handle_reg` her register
için `check_reset_value`'yu çağırır; struct'a özel `check_struct_reset`
kaldırıldı. Ad türü tek fonksiyondan okunur
(`names_a_compile_time_value`, yerleşikler için `builtin_is_pure`);
`reads_runtime_value` ağacı yürür. Sabit değerlendirici kullanılmaz.

### 3. Generic şablon

Generic const parametresi bir derleme zamanı adıdır. Örneklenen modülde
parser onu literale çevirir (ADR-0041); hiç örneklenmemiş şablonda
(ADR-0111, W1006) `GenericParam` olarak çözülür ve listededir. Kural iki
yerde de aynıdır: `= N` ve `= N * 2 + 1` kabul, `= a` E2021. İlk
sürümdeki şablon muafiyeti (`in_template`) gereksiz olduğu için kaldırıldı.

### 4. Tanı (ADR-0125, ADR-0099)

Yeni tanı kodu yok: E2021.

- İleti: `the reset value of register 'r' is not a compile-time constant`
  (struct iletisinin genel biçimi: "struct register" yerine "register").
  Etiket: `not a constant`.
- Reason notu: `the reset value is loaded while reset is asserted; a
  signal there skips the clock domain and trust checks, and with an
  asynchronous reset synthesis does not produce a standard flip-flop`.
- Help: `reset 'r' to a constant and load the signal in an 'on' block; to
  load it once, one cycle after reset is released: reg started : bool =
  false; on clk { started <= true; if !started { r <= <signal> } }`.
  Struct'ta "a constant" yerine "a constant (P { ... } with constant
  fields, or a const P)".
- Makine önerisi yok: sabitin ve sinyalin yeri kullanıcının
  tasarımındadır. Help'in deseni sınandı: uygulanınca tanı gider ve yeni
  tanı çıkmaz (`the_help_applied_removes_the_diagnostic_and_adds_none`);
  Verilator'da değer reset bırakıldıktan bir çevrim sonra yüklenir, ikinci
  reset'ten sonra yeni pin değeri yüklenir
  (`the_help_loads_the_value_one_cycle_after_reset_in_simulation`).
- `volt explain E2021` reset değerinin hangi adlardan kurulabildiğini,
  gerekçesini ve deseni anlatır.

### 5. Testler

- `tests/ui/fail/372`–`383` (E2021, yalnız o kod, işaretli satırda):
  port, `let`, register, ifade, `wire`, örnek çıkışı, başka alandan
  sinyal, açıklamalı register'a başka alandan sinyal, gizli sinyal açık
  register'a, gizli sinyal sınıflandırılmamış register'a, async reset,
  dizi.
- `tests/ui/pass/170` (sabit biçimler: örneklenen generic, sabitten bit,
  aralık ve parça seçimi, struct literalinin içinde seçim, sabit
  argümanlı fonksiyon dahil), `171` (`9 as u3`, `~K`).
- `crates/volt-driver/tests/reset_value_tests.rs` (YENİ, 15 test): fail
  dosyalarının taraması, metin (en, tr), struct help'i, sabitten seçim
  (her tipte ve struct'ta kabul; Verilator'da değeri), fonksiyon ve
  yerleşik (`f(3)` kabul, `f(a)` E2021, `clog2` yalnız E0003), `sync()`,
  `match`'in sorgulanan ifadesi, koşulu ve kolları, i128'e sığmayan
  literal, sinyalden seçim, generic (örneklenen ve şablon), help'in
  gidiş-dönüşü ve Verilator'da sınaması.
- `crates/volt-driver/tests/wide_literal_sim_tests.rs`'in dört #207
  testi (`issue_207_two_pow_127_*`, `issue_207_two_pow_128_minus_one_*`,
  `issue_207_wide_literal_in_a_256_bit_context`) değişmeden yeşil.
- `tests/real_bugs/209_reset_value_signal.volt` (`E2021`, ADR-0117).
- Değişen mevcut test: `crates/volt-hir/tests/typeck_tests.rs`
  `reg_without_type_infers_from_non_literal_init` tipsiz register'ın
  tipini bir porttan (`reg r = a`) çıkarıyordu; o biçim artık E2021.
  Çıkarım literal olmayan bir sabitten (`const` adı) sınanır; port
  biçiminin E2021 aldığı ve tipinin yine u8 çıkarıldığı ayrıca denetlenir.
- Tohumlanmış hata türü `reset.signal-value` (ADR-0113): `pass/130`'da
  `@Fast` register'ın reset değeri `@Slow` tel, `pass/71`'de reset değeri
  gizli register'dan kurulan açık çıkış; beklenen E2021 bu ADR'den.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni yazım yok.
2. **Çıkarım (İ2):** reset değerinin alanı ve güven seviyesi çıkarılmaz;
   derleme zamanı adlarından kurulduğu için hiçbirine ait değildir.
3. **Anlam değişikliği (İ3):** iki yönde.
   - Önce kabul edilen girdi reddedilir: sinyal okuyan her reset değeri
     E2021 alır. Buna tek saatli ve aynı güven seviyeli doğru programlar
     da girer (port, `let`, register, ifade, `wire`, örnek çıkışı; karar
     belgesinin 209a ölçümü): bunlarda CDC ya da güven deliği yoktur ama
     kural onları da reddeder. Gerekçe ADR-0100'ün sessiz yanlış
     istisnasıdır: önceki çıktı başka alandan ve gizli sinyali denetimsiz
     yüklüyordu, async reset'te standart olmayan donanım üretiyordu.
   - Önce yanlışlıkla reddedilen girdi kabul edilir: struct reset
     değerinde sabitten seçim (`P { a: K[3:0] as u4, b: 0 }`) ve hiç
     örneklenmemiş şablonda generic parametre (`= N`).

   CHANGELOG'da "Davranış değişikliği". Depoda değişen dosya yok: karar
   belgesinin ölçüm kopyası 620 struct dışı reset değerinin 620'sini sabit
   buldu; bu PR'ın çıktı karşılaştırmasında mevcut dosyalarda fark yalnız
   iki struct E2021'inin ileti metnindedir.
4. **Niyet tahmini (İ4):** derleyici bir sinyal reset değerinin "aynı
   alanda olduğu için güvenli" olduğunu tahmin etmez; kural adın türüne
   bakar.

## Doğrulama

Bkz. pull request (#209): komutlar, çıkış kodları ve CI logları orada.
Özet:

- **Ölçüm (main `ee91a160`):** karar belgesinin `209*.volt` dosyaları
  belgenin §6'sıyla aynı sonucu verdi. Sabit biçimler bugün kabul; #422'nin
  bugün reddedilen biçimleri (`const K : u8 = 5 as u2` E0003, `bits<W>`
  E2005, satır içi `clog2(16)` E0003) dalda birebir aynı tanıyı alır, ek
  E2021 yok.
- **İlk sürüm değerlendirici tabanlıydı** ve CI'ın Verilator işinde dört
  #207 testini düşürdü: 2^127 ile 2^128 − 1 arasındaki literal reset
  değeri E2021 aldı (değerlendirici i128 aralığında). Aynı sürüm `f(3)`'ü
  de reddediyordu. Yapısal kural ikisini de kabul eder.
- **Önce kırmızı:** main kaynağıyla `reset_value_tests`'in sinyal okuyan
  biçimleri bekleyen testleri düşer; `real_bugs` "#209 expect E2021 got
  PASS"; ui/fail 372–383 main'de tanısız.
- **Çıktı karşılaştırması (ADR-0147 yöntemi):** bkz. PR.

## Sınırlar

- **Hiç örneklenmemiş şablonun SV'si yazılmaz** (W1006): şablonda kabul
  edilen reset değeri ancak örneklendiğinde donanıma dönüşür.
- **Kabul edilen bir reset değerinin SV'ye çevrilmesi bu ADR'nin konusu
  değildir.** Yapısal kural yalnız E2021'i belirler; reset değeri olarak
  ayrışmayan ya da üretilemeyen biçimler bugünkü tanılarını alır:
  birleştirme `{K1, K2}` E0001 ("expected initial value"), `zext(…)` gibi
  ifade içi yerleşik çağrıları E0003, `todo!()` E0003. #422'nin biçimleri
  (`9 as u3`, `~K`) kabul; SV üreticisinin değerlendiricisinin
  katlayamadığı sabitler (`const K : u8 = 5 as u2`, `clog2` ya da `~`
  içeren genişlik) bugünkü E0003 ve E2005'lerini alır.
- **Sabitten sınır dışı seçim** (`K[2:0]`'ı dizin olarak kullanmak gibi)
  reset değerinde de bugünkü davranışını korur; sınır denetimi ayrı bir
  iştir (bakımcı açtıracak).
- **`use` ile getirilen ad reddedilir:** F1b tek dosya derler, adın türü
  bilinmez.
- **"Reset'te pin değerini yükle" deseni bir çevrim gecikmeli yazılır**
  (strap pinleri): `reg started : bool = false; on clk { started <= true;
  if !started { mode <= mode_pins } }`. Değer reset bırakıldıktan sonraki
  ilk kenarda yüklenir; reset süresince register sabit değerindedir.

## Reddedilenler

- **#209-B: reset değeri register'ın alanında bir okuma gibi
  denetlensin** (başka alan E3001, yüksek güven E3009, async'te sabit
  şartı). Tek saatli doğru programları korur ama iki kural ve iki geçiş
  ister: register'ın alanı `on` bloğundan sonra belli olur (K4), güven
  geçidinde reg için yeni bir akış kenarı sabit nokta hesabına girer.
  İki mutasyon yüzeyi, iki tohumlanmış hata türü. Bakımcı kararı (#209-A).
- **#209-C: reset sırasında bir sinyali yükleyen açık bir yazım** (ör.
  `on clk.reset { … }`). Yeni yazım: son haneye girmez (ADR-0100);
  ihtiyaç ölçülürse v0.2.0'da.
- **Değerlendirici tabanlı kural** (reset değeri, tip denetiminin sabit
  değerlendiricisi bir değer verirse sabittir). Bu PR'ın ilk sürümüydü.
  Değerlendiricinin boşluklarını kurala taşır: i128 aralığı (2^127 ve
  üstü literal reset değeri E2021 alıyordu, dört #207 testi düştü),
  sabitten seçim (`K[3:0]` E2021) ve sabit argümanlı fonksiyon (`f(3)`
  E2021). Değerlendiriciyi sabitten seçimle genişletmek de ölçüldü: iki
  değerlendirici uyuşmaz (#498): `enum E : u8 { A = K[3:0], B = 9 }`
  denetimden geçip geçersiz SV üretiyor, genişlik ve `const` bağlamları
  E2021 yerine E2005 ya da E0003 alıyor. Değerlendiricilerin aralığı ve
  kapsamı sabitler ailesinin ayrı işidir; ADR-0136'nın ikinci
  değerlendiriciyi kaldırma planıyla birlikte düşünülmelidir.
- **Yalnız reset bağlamında istisna** (değerlendiricinin değer veremediği
  geniş literali ya da sabitten seçimi reset değerinde ayrıca kabul
  etmek). Bağlama göre değişen bir değerlendirme tek kaynağı (ADR-0137)
  zayıflatır: aynı ifade reset değerinde sabit, genişlikte sabit değil
  olurdu. "Değer yok" ile "sabit değil" ayrımı değerlendiricinin tanı
  izinden de güvenle okunamaz: önbellekteki sonuç tanıyı yeniden üretmez.
- **#207 testlerini gevşetmek** (2^127 ve üstü literal reset değerini
  Sınırlar'a yazıp dört testin beklentisini değiştirmek). Doğru ve
  sınanmış bir biçimi reddederdi; geniş bir değeri sabit olarak yazmanın
  başka yolu da yok (`const` E2022 alıyor).
