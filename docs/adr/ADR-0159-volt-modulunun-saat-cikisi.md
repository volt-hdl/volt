# ADR-0159: Volt Modülünün Saat Çıkış Portu — SV'de `output logic`, Örnekte Ön Bildirilen Tel, Kendi Kısıt Dosyasında `create_clock` Yok

> Statü: Uygulandı — 2026-12-02
> İlgili: ADR-0150 (Karar 2'nin "kural Volt modülü örneklerinin saat çıkışlarına da uygulanır" cümlesi üretimde de geçer: Volt modülünün saat çıkışı örneklenebilir, alanı extern'inkiyle aynı kuraldan), ADR-0157 (ebeveynin kısıt dosyasında Volt modülünün saat çıkışı extern'inki gibi bir örnek saat çıkışıdır; modülün kendi dosyası için kural eklenir), ADR-0158 ("Sınırlar"daki #495 satırı kapanır: çocuğun flop süren saat çıkışı ebeveyne `w.c0` olarak, extern'in `p.c0`'ı gibi geçer)
> Issue: #495
> Tarih: 2026-12-02
> Etkilenen: `crates/volt-sv-emit/src/lib.rs` (YENİ: `clock_port_dir`; `emit_ports`), `crates/volt-sv-emit/src/instance.rs` (`emit_user_instance`, `parent_clock_id`; YENİ: `instance_clock_id`), `crates/volt-sv-emit/src/sim.rs` (`collect_sim_ports`, `cycle_fn`), `crates/volt-hir/src/port_class.rs` (YENİ: `DefTypes::clock_port_dir`), `crates/volt-hir/src/constraints/walk.rs` (`Scope::new`, `sync_bridge`, `bound_clock`; YENİ: `Scope::out_clocks`, `Scope::clock_named`), `crates/volt-hir/src/domain/rdc/facts.rs` (`clock_facts`, `child_facts`, `reset_samplers`, `translate`; YENİ: `ClockFact::output`, `ChildFact::inst`, `output_sampler`), `crates/volt-driver/tests/volt_clock_output_tests.rs` (YENİ), `crates/volt-driver/tests/child_reset_sampler_parity_tests.rs`, `crates/volt-driver/tests/seeded_bugs/specials.rs` ve `crates/volt-driver/tests/seeded_bug_tests.rs` (tohumlanmış hata türü, el sınıflandırması), `crates/volt-hir/tests/ui_semantic_tests.rs`, `crates/volt-driver/tests/ui_pass_build_tests.rs` ve `crates/volt-syntax/tests/parser_tests.rs` (ui/pass sayımı 160 → 162), `tests/ui/pass/176_volt_clock_output.volt` (YENİ), `tests/ui/pass/177_volt_pll_wrapper_clock_output.volt` ve `tests/ui/pass/rtl/177_pll.sv` (YENİ), `tests/ui/fail/393_volt_clock_output_bound.volt` (YENİ), `tests/ui/fail/394_volt_clock_output_shared_reset.volt` (YENİ), `tests/real_bugs/495_volt_clock_output.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec `sv-mapping.md` §1 ve §9, `cli-contract.md` kısıt tablosu için yama bakımcıda

## Sorun

Saat çıkış portu olan bir Volt modülü (`out co : clock @ci` ve `co = ci`;
bir PLL'in saatini dışarı veren sarmalayıcı, `out c0 : clock @Core` ve
`c0 = p.c0`) örneklenemiyordu. Aynı portlu bir `extern module` (saat
tamponu, PLL) ADR-0150'den beri örneklenebiliyor: çıkışının alanı
açıklamasının adlandırdığı alandır (Karar 2), ebeveyn onu bir tele bağlar
ve `p.c0` olarak okur, ebeveynin kısıt dosyası onu örnek saat çıkışı olarak
yazar (ADR-0157).

Kök sv-emit'tedir: saat portunun yönü okunmuyordu, her saat portu giriş
sayılıyordu. Üç yerde (main `98941139`):

- **Örnek bağlaması** (`instance.rs`): çocuğun saat portları
  `input_binding`'den geçiyordu; bağlanmamış çıkış saati E4011 "input port
  'co' of instance 'cp' is not bound" aldı. Tasarım derlenmiyordu.
- **Modül başlığı** (`lib.rs` `emit_ports`): saat portu her zaman `input
  logic` yazılıyordu. Kök olarak derlenen bir modülde (`ClkPass` tek
  başına) SV `input logic co` ile `assign co = ci` taşıyordu: bir girişe
  atama.
- **Testbench** (`sim.rs`): her saat portu sürülüyordu.

Aynı varsayım kısıt modelinde de vardı: `constraints/walk.rs` `Scope::new`
modülün kendi kısıt dosyasına çıkış saat portu için `create_clock -name co
[get_ports co]` yazıyordu. Ölçüm sırasında üçüncü bir yer bulundu: RDC
olgularının çocuk özeti (`rdc/facts.rs`, ADR-0158) çocuğun flop süren çıkış
saatini bir saat portu sayıp ebeveynin bağlamasında arıyor, bulamayınca
düşürüyordu. Sarmalayıcı derlenebilseydi 09 biçimi (sarmalayıcı kendi çıkış
saatinde sayaç çalıştırır, ebeveyn aynı otomatik reset'i başka alanda
kullanır) async'te yalnız W3009, sync'te hiçbir tanı almazdı; extern
eşdeğeri E3003 / W3010 alır.

Ölçüm (main `98941139`, `volt check` ve `volt build --emit=sdc,xdc`):

| Biçim | main | Bu dal |
|---|---|---|
| c01 `co = ci`, ebeveyn çocuğu `cp.co`'da çalıştırır | E4011 | temiz |
| c02 PLL sarmalayıcısı | W3010, E4011, W0022 | W3010, W0022 |
| c03 sarmalayıcının sarmalayıcısı | W3010, 2 × E4011, W0022 | W3010, W0022 |
| c05 sarmalayıcı kendi çıkış saatinde flop sürer | E4011 | temiz |
| 09 async / sync (ADR-0158 ölçümü) | E4011 (+ W3009) / E4011 | E3003 / W3010 |

c02 ve c03'ün W3010'u ve W0022'si değişmez: W0022 extern biçiminde de
vardır (ADR-0157); W3010 aşağıdaki "Sınırlar" (a)'dadır.

## Karar

Volt modülünün saat çıkış portu (`out` yönlü, tipi `clock` ya da `clock`'a
açılan takma ad), modülün sürdüğü bir saattir. Alanı ve reset kuralı extern
modülün saat çıkışınınkiyle aynıdır (ADR-0150 Karar 2); üretim ve kısıtlar
aşağıdaki gibidir. Yeni tanı kodu, CLI seçeneği ya da JSON alanı yok.

### 1. Modül başlığı: `output logic`

Saat çıkış portu SV başlığında `output logic <port>` olarak, saat
portlarının yerinde (kaynak sırasıyla, giriş saatleriyle birlikte; sonra
reset'ler, sv-mapping.md §1'in sırası) yazılır. Gövdedeki `co = ci`
ataması `assign co = ci;` olarak kalır: artık bir çıkışa atamadır.

### 2. Örnek bağlaması: ön bildirilen tel

Ebeveyn çıkış saatini bir veri çıkışı gibi bağlar (sv-mapping.md §9):
`<örnek>_<port>` teli modül gövdesinin başında bildirilir (`logic cp_co;`)
ve porta bağlanır (`.co (cp_co)`); `cp.co` okuması o teldir. Çıkış saatine
örnek literalinde değer yazmak, veri çıkışındaki gibi E4011'dir ("output
port 'co' of instance 'cp' cannot be bound in the instance literal").

ADR-0152'nin C2 kaydı (`child_reset`) çıkış saatini de taşır: değeri tel,
kimliği ebeveynin `cp.co` okumasıyla aynı kuraldan (`instance_clock_id`,
`parent_clock_id`'nin örnek saat çıkışı kolu, ADR-0150 Karar 2). Çocuğun
`on co` flop'ları C2'de bu kimlikle görünür.

### 3. Yön tek yerden

Saat portunun yönü her crate'te tek bir yardımcıdan okunur:

- **sv-emit:** `lib.rs` `clock_port_dir` (saat değilse `None`, değilse
  portun yönü). Modül başlığı (`emit_ports`), örnek bağlaması
  (`emit_user_instance`), örnek saat kimliği (`instance_clock_id`) ve
  testbench (`collect_sim_ports`) onu çağırır.
- **volt-hir:** `port_class.rs` `DefTypes::clock_port_dir` (sınıf tip
  denetiminden, #234). Kısıt modeli (`Scope::new`) ve RDC olguları
  (`clock_facts`) onu çağırır.

İki yardımcı aynı bilgiyi okur: yön AST'deki `Port::direction`'dır, saat
sınıfı her crate'in var olan kaynağından gelir. sv-emit volt-hir'e bağlı
değildir (ADR-0136); sv-emit'in saat sınıfı takma ad zincirinin
sonundaki tiptir (`volt_ast::alias::alias_chain_end`, ADR-0132'nin tek
yeri), ve bu sözdizimsel sınıfın tip denetiminin sınıfıyla uyuşmasını
`class_shadow_tests.rs` sınar (ADR-0137). `inout` saat portu zaten E4008'dir; yön
fiilen `in` ya da `out`tur.

### 4. Alan ve reset: extern'in saat çıkışıyla aynı kural

- **Alan** ADR-0150 Karar 2'den: `@ci` açıklaması ebeveynin `ci`'ye
  bağladığı saatin alanı, bildirilmiş alan (`@Core`) o alan, açıklamasız ya
  da bağlanmamış sembolik alan örnek başına yeni alan. Alan çıkarımı bunu
  zaten Volt modülleri için de yapıyordu (`DomainResult::instance_clocks`);
  değişen, örneğin üretilebilmesidir.
- **Reset örnekleyicileri** (ADR-0150 Karar 3, ADR-0158): çocuğun flop
  süren çıkış saati çocuğun özetinde bir iç saattir; ebeveyne `w.c0` adıyla
  ve ebeveynin `w.c0` okumasının kimliğiyle (`instance_clocks[(w, c0)]`)
  geçer (`facts.rs` `output_sampler`). `co @ci` çıkışı ebeveynin `ci`'ye
  bağladığı saatle aynı kimliktir, ikinci kez sayılmaz. Ebeveynde bir
  çocuğun saat portuna bağlanan `w.c0` zaten örnek saat çıkışı olarak
  sayılıyordu (`inst_clock_facts`).

Böylece 09 biçimi async'te E3003, sync'te W3010 alır, üye adları
`('osc', 'w.c0')`: extern eşdeğerinin (`('osc', 'p.c0')`) kodu.

### 5. Kısıtlar

- **Ebeveynin dosyası** değişmez: `w.c0` ADR-0157'nin örnek saat
  çıkışıdır. Alan ebeveynin bir saat portunun alanıysa (`co @ci`) saat o
  porttur; değilse `create_clock` almaz, W0022 onu adlandırır. Ebeveynin
  `.sdc` ve `.xdc` dosyası extern biçiminkiyle aynıdır (`# Source:` satırı
  dışında).
- **Modülün kendi dosyası:** çıkış saat portu `create_clock` almaz. Saat,
  onu süren saattir (`ci`, `p.c0`); çıkış portunda ikinci bir saat
  tanımlamak aynı ağa iki saat koymaktır. Kısıt modelinde "saat portu"
  giriş saatidir (`Scope::new`); çıkış saati veri portu gibi durur.
- **Modülün içinde** çıkış saati alanının saatidir (`Scope::clock_named`):
  `sync(x, co)` ve `Child { clk: co }` `co = ci`'de `ci`'ye eşlenir;
  ebeveynin `w.co` için kullandığı `clock_of` kuralı. Alanı bir giriş
  saatinin değilse (`c0 = p.c0`, `@Core`) eşlenmez.
- `@timing(co = F)` bir giriş saati ister: çıkış saatinde var olan E0017
  ("name a port declared as 'in co : clock'"). Kök olarak derlenen modülde
  önce `create_clock -name co [get_ports co]` yazılıyordu.

### 6. Testbench

`volt test` yalnız giriş saatlerini sürer (`cycle_fn`); çıkış saatini
model sürer.

## İlke denetimi

1. **Önce reddedilen tasarım derlenir** (ADR-0100, son hane): c01, c02,
   c03, c05 ve 09 örneklenebilir. Bir hata düzeltmesidir.
2. **Var olan tasarımların çıktısı değişmez:** depo taramasında (aşağıda)
   saat çıkış portlu bir Volt modülü yok; hiçbir girdinin tanısı, SV'si ya
   da kısıt dosyası değişmez. Değişen, yalnız kök olarak derlenen saat
   çıkışlı modüldür: SV'si `input logic co` yerine `output logic co`
   (önceki SV bir girişe atıyordu), kendi dosyasında `co` için
   `create_clock` yok, `@timing(co = F)` E0017, `co`'ya örnek literalinde
   değer E4011. CHANGELOG'da "**Davranış değişikliği.**".
3. **Yeni kod, seçenek, JSON alanı yok.** E4011, E0017, E3003, W3010 var
   olan kodlardır.
4. **Kullanıcı metninde ADR numarası ve spec yolu yok** (ADR-0099).
5. **Niyet tahmini yok:** çıkış saatinin alanı kullanıcının açıklamasıdır
   (ADR-0150).
6. **Metamorfik yeniden yazım eklenmedi.** "Volt sarmalayıcısı ile extern
   eşdeğeri aynı tanıyı ve aynı ebeveyn kısıtını alır" eşdeğerliği bu
   ADR'dedir; `volt_clock_output_tests.rs` ve eşitlik testi onu sınar.

## Doğrulama

- **Önce kırmızı, sonra yeşil** (düzeltme kaynak dosyalarından geri
  alınınca, main'in davranışı): `tests/real_bugs/495_volt_clock_output.volt`
  (metamorfik testin `real_bugs`'ı: "expected PASS, volt check gave
  E4011"), `ui_pass_build_tests` (176 ve 177: E4011), `ui_semantic_tests`
  (sayım), `volt_clock_output_tests`'in dört derleme ve kısıt testi (E4011),
  `child_reset_sampler_parity_tests`'te
  `a_clock_output_of_a_volt_child_samples_like_an_extern_one` ve
  `hierarchical_and_flat_forms_get_the_same_codes` (09 async {E4011,
  W3009} ≠ {E3003}; sync {E4011} ≠ {W3010}). Düzeltmeyle hepsi geçer.
- **Eşitlik testi:** 09 (sarmalayıcı kendi çıkış saatinde sayar, ebeveyn
  aynı otomatik reset'i Osc'de kullanır), 09r (ham reset biçimi) ve 09w
  (sarmalayıcının çıkış saati ebeveyndeki bir çocuğu sürer) çiftleri, tek
  modüllü extern eşdeğeriyle aynı kodu alır: async E3003, sync W3010.
- **Ebeveynin kısıt dosyası:** c01, c02, c03, c05'te `Top.sdc` ve `Top.xdc`
  extern biçimininkiyle aynı (`# Source:` satırı dışında); W0022 aynı.
  Modülün kendi dosyasında çıkış saatine `create_clock` yok; modülün içinde
  `sync(x, co)` başlığı `b_clk -> ci`.
- **Verilator** (5.054, Docker): dört biçimin SV'si `--lint-only -Wall`
  ile uyarısız, kök olarak derlenen `ClkPass`, `PllWrap` ve `ClockGen` de.
  `volt test` real_bugs 495'te (`cp.co` ile sayan flop, `step(5)` sonra 5)
  ve iki seviyeli sarmalayıcıda (`g.core` ile sayan flop) geçer.
- **Çıktı karşılaştırması** (main `98941139` ile dal ikilisi; `volt check
  --format json` ve `volt build --emit=sdc,xdc`, üretilen dosyalar sürüm
  satırı dışında): 922 girdinin (kitabın 31 `volt` bloğu, 4 şablon,
  `examples/`'ın 44 dosyası proje olarak, `tests/real_bugs` 61,
  `tests/fixtures` 238 (eşitlik fixture'ları dahil), `tests/ui/fail` 382,
  `tests/ui/pass` 162) 917'sinde tanılar, çıkış kodları ve üretilen
  dosyalar aynı. 5 fark bu ADR'nin yeni dosyalarıdır (176, 177, 393, 394,
  real_bugs 495).
- **Tohumlanmış hata** (ADR-0113): `rdc.reset-on-child-clock-output` (177:
  Osc ve Core async, PllWrap kendi çıkış saatinde, Top osc'de sayar)
  E3003 ile yakalanır; main'de tasarım E4011 ile derlenmez. 176 ve 177'ye
  uygulanan genel mutasyonlardan sekizi el ile sınıflandırıldı
  (`seeded_bug_tests.rs` `HAND`): aynı alan (`@ci` = `@A`, `on co` = `on
  ci`), E3001 (PLL'in çıkışı @Osc ya da bildirilmemiş alan), Osc'nin
  kenarsızlığı (175'teki gibi), refclk'in modülün kendi çıkış saatine
  bağlanması (K8a: alan eşlenir; W1001).

## Sınırlar

- **(a) Sarmalayıcının giriş saati tutucu sayılır (#522, C3).** Osc'nin
  reset'i varken sarmalayıcı (`PllWrap`) otomatik `rst` portu taşır ve
  ebeveynin `osc`'yi ona bağlaması reset örnekleyicisi sayılır
  (sv-mapping.md §7.1, tutucu; ADR-0158 "İki sayım"). c02 ve c03 bu yüzden
  W3010 alır ('osc', 'w.c0'); extern biçimi almaz (extern bağlaması reset
  taşımaz). Ebeveyn ham reset'liyse sarmalayıcı için fazladan bir
  `rst_sync_osc` zinciri üretilir. Tek kaynak C3'tür (#522, v0.2.0).
- **(b) Sarmalayıcının arayüzü çıkış saatinin alanının reset'ini taşır.**
  Volt modülünün otomatik reset portları saat portlarının alanlarından
  gelir (sv-mapping.md §7, ADR-0065); çıkış saati de bir saat portudur.
  `out c0 : clock @Core` sarmalayıcıya Core'un `rst` portunu verir, hiçbir
  register onu okumasa da. Ebeveyn ham reset'liyse ve o alanda bir saat
  portu yoksa bağlanacak zincir yoktur: E4011 ("instance 'w' needs the
  reset port 'rst' but module 'Top' has no clock domain with that reset").
  Extern biçimi bu portu almaz. Değiştirmek otomatik reset portu kuralını
  değiştirmektir (ADR-0065, ADR-0150 sınırı); bu ADR'de değil.
- **Modülün içinde PLL saatine eşlenmeyen çıkış saati.** `c0 = p.c0`
  (`@Core`) sarmalayıcının içinde bir `sync()` hedefi ya da bir çocuğun
  saati olursa, kısıt modeli onu modülün dosyasında bir saate eşlemez
  (alanın giriş saati yok). Düz biçimde de `sync(x, p.c0)` bir saat
  adlandıramaz; köprü ebeveynin dosyasında kısıt almaz, zamanlama aracı
  yolu raporlar (sessiz değil).
- **Pin üstünde `create_clock`** (#494, v0.2.0) bu ADR'de değil: örnek
  saat çıkışı ebeveynin dosyasında yine `create_clock` almaz.

## Reddedilenler

- **Çıkış saatini veri portu saymak** (saat sınıfını yalnız girişe
  vermek): çıkışın alanı kaybolur, `cp.co`'ya bağlanan çocuk saatsiz kalır;
  ADR-0150 Karar 2'nin Volt modülü cümlesiyle çelişir.
- **Modülün kendi dosyasında çıkış portuna `create_generated_clock`:**
  kaynak saatin pinini adlandırmak gerekir (#494'ün işi); `co = ci`'de
  gereksizdir.
- **Çıkış saatine yeni bir tanı kodu:** var olan E4011 ve E0017 aynı
  durumu söyler.
- **Yönü kısıt modelinde ve RDC'de ayrı ayrı hesaplamak:** iki geçit aynı
  yardımcıyı (`DefTypes::clock_port_dir`) çağırır.
