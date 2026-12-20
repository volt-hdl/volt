# ADR-0154: Kısıt Hedeflerinin Hücre Adları Tek Tablodan — Struct Register Alanlarına Açılır, Başka Bir Flop'u Seçen Desen E0017

> Statü: Uygulandı — 2026-12-01
> İlgili: ADR-0054 ("Sınırlar"daki `<ad>_reg*` geleneği satırını genişletir: `<ad>` üretilen SV'nin sinyal adıdır, struct register alan başına bir desen alır, başka bir flop'u da seçen desen E0017'dir), ADR-0065 (senkronizör aşamalarının `-to` ve `ASYNC_REG` desenleri aynı denetimden geçer), ADR-0077 (Karar 5: struct sinyali alan başına bir SV sinyali; kısıt dosyası aynı adları yazar, ad sv-emit'le ortak fonksiyondan), ADR-0137 (register'dan hücre adına giden kural tek fonksiyonda; sv-emit'in ürettiği flop adlarının kısıt modelindeki kopyası izin listesinde, B2'ye kadar), ADR-0153 (aynı kısıt modeli; `sync()` köprüsü aynı tablodan ad alır), ADR-0136 (sv-emit volt-hir'e bağlı değil; tek kaynak RTL IR'de), ADR-0090 (E1003 aynı adın iki bildirimidir; bu ADR farklı adların desen çakışmasıdır), ADR-0100 (sessiz yanlış düzeltmesi: üretilen SDC/XDC değişir, önce kabul edilen bir girdi E0017 alabilir; yeni kod ve yazım yok, v0.1.9), ADR-0117 (gerçek hata derlemi: `219_constraint_prefix_capture.volt`, `511_struct_register_timing.volt`), ADR-0125 (tanı ne oldu, neden, ne yapılmalı; önerilen ad sınanır), ADR-0099 (öneri uygulanınca tanı gider), ADR-0181 (`sync()` köprüsünün adı üreticiyle ortak `SyncNames`'ten okunur; takma adlı sabitin köprüsü aynı adlı sinyalinkiyle çakışmaz), ADR-0189 ("Sınırlar"daki denetlenmeyen desenleri kapatır: yerleşik primitifin `-to` ve ASYNC_REG desenleri, reset zincirinin ASYNC_REG deseni ve modül örnekleri tabloya girer), ADR-0190 ("Sınırlar"daki struct port maddesini kapatır: `signal_cells` port ucuna da uygulanır)
> Issue: #219, #511
> Tarih: 2026-12-01
> Etkilenen: `crates/volt-hir/src/constraints/cells.rs` (YENİ: `signal_cells`, `generated_flop`, `CellTable`), `crates/volt-hir/src/constraints/walk.rs` (`Scope` struct sinyallerini ve örnek adlarını taşır; `Collector::table`, YENİ `table_flops`, `signal_cells`, `sync_stmt`, `call_source`; `collect_module`, `path_rule`, `endpoint`, `body`, `sync_bridges`, `sync_bridge`, `builtin_bridge`, `reset_chains`; KALDIRILDI: `struct_leaf_suffixes`), `crates/volt-hir/src/constraints/mod.rs` (`Target::Cells(Vec<String>)`, `Target::name`), `crates/volt-sdc-emit/src/render.rs` (`target`), `crates/volt-ast/src/struct_layout.rs` (YENİ: `leaf_signal`, `Leaf::signal`), `crates/volt-sv-emit/src/structs/mod.rs` (`leaf_name` ortak fonksiyonu çağırır), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E0017 notu), `crates/volt-driver/tests/constraint_target_tests.rs` (YENİ), `crates/volt-driver/tests/sdc_emit_tests.rs`, `crates/volt-driver/tests/lsp_protocol_tests.rs`, `crates/volt-driver/tests/signal_class_callers_tests.rs` (`ALLOWED_CELLS`), `crates/volt-driver/tests/ui_pass_build_tests.rs`, `crates/volt-hir/tests/constraints_tests.rs`, `crates/volt-hir/tests/ui_semantic_tests.rs`, `crates/volt-syntax/tests/parser_tests.rs`, `scripts/sta/sweep.py` (`pattern_problems`), `tests/ui/pass/173_struct_register_timing_targets.volt` (YENİ), `tests/ui/fail/387_constraint_pattern_catches_register.volt` (YENİ), `tests/ui/fail/388_sync_stage_pattern_catches_register.volt` (YENİ), `tests/real_bugs/219_constraint_prefix_capture.volt` (YENİ), `tests/real_bugs/511_struct_register_timing.volt` (YENİ), `examples/sample_link/scaler.volt`, `examples/README.md`, `docs/design/tek-yerde-bilgi-envanteri.md`, `book/src/limitations.md`, `CHANGELOG.md`; spec yaması (`cli-contract.md` kısıt kuralları, `sv-mapping.md` §3) bakımcıda

## Sorun

Kısıt dosyaları (`--emit=sdc,xdc`) bir register'ı hücre adıyla seçer:
`get_cells {<ad>_reg*}` (Vivado / Design Compiler geleneği, ADR-0054,
`cli-contract.md`). Sentez aracı `ad` sinyalinin flop'larını `ad_reg` ya da
`ad_reg[3]` diye adlandırır; sondaki `*` adı `ad_reg` ile başlayan her
hücreyi seçer. Kısıt modeli `<ad>`'ı üretilen SV'nin adlandırmasından
türetmiyordu. Ölçümler (`main` `5e83b461` ve `c97e6b68`, OpenSTA 3.1.0,
Yosys 0.66) iki sessiz yanlış gösterdi:

- **#511: desen hiçbir hücreyi bulmuyor.** Struct register SV'de alan
  başına bir sinyaldir (ADR-0077 Karar 5: `reg p : Pair` → `p_a`, `p_b`).
  `@timing(max_delay(p, acc))`, `@false_path` ve `@multicycle` ise
  `get_cells {p_reg*}` yazıyordu. OpenSTA `Warning 349: instance 'p_reg*'
  not found` verip kısıtı düşürüyor, çıkış 0. `p_a → acc` yolu 5 ns
  sınırı yerine saat periyoduyla (gerekli 9.90 ns) ölçülüyordu; false path
  ve multicycle da kayboluyordu. Kök: `walk.rs`'in `endpoint`'i struct'ı
  açmıyor, `sync()` köprüsü (`sync_bridges`, `struct_leaf_suffixes`)
  açıyordu; kural aynı dosyada iki yerdeydi (ADR-0137).
- **#219: desen başka bir register'ı da seçiyor.** `@multicycle(4) reg slow`
  `get_cells {slow_reg*}` yazıyor; bu desen `slow_reg` register'ının
  hücrelerini (`slow_reg_reg[0..7]`) de seçiyor. OpenSTA 16 hücre buluyor,
  `slow → slow_reg` yoluna 4 çevrimlik gevşetme uygulanıyordu (gerekli
  39.90 ns). Aynı biçim `@timing(max_delay)`'in iki ucunda, `@false_path`'te,
  alt modül önekinde (`u/acc_reg*`) ve senkronizör aşamasında
  (`sync_x_stage0_reg*` kullanıcının `sync_x_stage0_regq`'sunu da seçer,
  `ASYNC_REG` ona da uygulanır) ölçüldü. #511'in alana açılması da tek
  başına #219'u alanlara taşır: `p_a_reg*` kullanıcının `p_a_reg`'ini seçer
  (b03).

İkisi de tanısızdı; `volt check` bir şey söylemiyordu.

## Karar

### 1. Hücre adları tek tablodan (B1)

Kısıt modelinde bir register'dan SV sinyal adlarına giden kural tek
fonksiyondadır: `constraints::cells::signal_cells`. Struct tipli sinyalde
(bildirilen tipten ya da tipsiz `let`/`reg`'in değerinden,
`StructTypes::module_signals`) yaprak başına bir ad verir, değilse sinyalin
kendi adını. Yaprak adı `volt_ast::struct_layout::leaf_signal`'dan gelir
(`<taban>_<alan yolu>`, yol `_` ile: `p_a`, `p_i_x`, dizi alanı `p_arr`);
sv-emit'in struct indirgemesi (`structs::Lowerer::leaf_name`) aynı
fonksiyonu çağırır. Nitelik uçları (`endpoint`) ve `sync()` köprüleri
(`sync_bridges`) adları buradan alır; `struct_leaf_suffixes` kalkar.

`Target::Cells` birden çok ad taşır. Struct register'a yazılan her nitelik
alan başına bir desen yazar:

```
set_max_delay 5.000 -from [get_cells {p_a_reg* p_b_reg*}] -to [get_cells {acc_reg*}]
set_false_path -to [get_cells {h_a_reg* h_b_reg*}]
set_multicycle_path 2 -setup -to [get_cells {m_a_reg* m_b_reg*}]
```

Desenin metni (`<ad>_reg*`) değişmez; düz register'ın satırı aynı kalır.

### 2. Modülün flop tablosu

Her modül kendi yürüyüşünde (alt modül örneği olarak değil) bir flop
tablosu kurar (`CellTable`):

- kullanıcı register'ları, struct alanlarıyla (`signal_cells`);
- `sync()`/`sync3()` köprülerinin üretilen register'ları
  (`sync_<x>_stage<i>`, başka alandan gelen portta `sync_<x>_src`);
- ham reset bırakma zincirleri (`rst_sync_<saat>_stage<i>`);
- flop üreten yerleşik primitif örnekleri. Örnek `i`'nin her flop'u
  `i_<ad>`'dır ve `<ad>` "reg" içermez; bu yüzden `c_reg*` deseni bir
  primitif flop'unu ancak örnek adı `c_reg` ile başlıyorsa seçer. Durumsuz
  `PriorityArbiter` flop üretmez. Varsayımı üretilen SV'den bir test
  denetler (`every_builtin_flop_carries_its_instance_prefix_and_no_reg`).

### 3. Başka bir flop'u seçen desen E0017

**Kural.** Bir niteliğin (`@timing(max_delay)`/`min_delay`, `@false_path`,
`@multicycle`) bir ucunun ya da bir `sync()` köprüsünün aşamalarının
(`-to` ve `ASYNC_REG`) `<ad>_reg*` deseni tablodaki başka bir flop'un
hücresini de seçiyorsa (`<öteki>_reg…`, `<öteki>_reg` `<ad>_reg` ile
başlar) E0017 verilir ve kısıt dosyası yazılmaz. "Başka": aynı desen
grubunun hücreleri değil (struct register'ın kendi alanları birbirini
seçebilir, kısıt zaten hepsine yazılır). Aynı niteliğin öteki ucu başka bir
register'dır (`max_delay(x, x_reg_y)`).

- Adı ötekini `_reg` olmadan uzatan register seçilmez (`slow` ve `slower`,
  struct alanı `p_a` ve `p_ab`): `slower_reg` `slow_reg` ile başlamaz.
- `sync()` köprüsünün **kaynak** deseni (`-from [get_cells {x_reg*}]`)
  denetlenmez: `-to` aşaması yalnız `x`'ten (ya da yakalama register'ından)
  beslenir, desenin seçtiği öteki flop'tan aşamaya yol yoktur; yol kümesi
  değişmez (b04 ölçümü). Yerleşik primitiflerin ve reset zincirlerinin
  kendi desenleri de bu kuralın dışındadır (Sınırlar).
- Denetim modülün kendi yürüyüşündedir: alt modüldeki çakışma, örnek
  sayısından bağımsız, bir kez ve alt modülün niteliğinde raporlanır
  (`u/acc_reg*` ile `u_2/acc_reg*` aynı tanıya gelir).

**Tanı** (ADR-0125, ADR-0099): iki ad, desen, neden ve ne yapılmalı.

```
error[E0017]: constraint pattern 'cfg_reg*' of 'cfg' also selects the cells of register 'cfg_reg_x'
 9 │ @timing(max_delay(cfg, acc) <= 5.ns)
   │         ^^^^^^^^^^^^^^^^^^^^^^^^^^^ this constraint is written as get_cells {cfg_reg*}
16 │     reg cfg_reg_x : u8 = 0
   │         --------- synthesized as cfg_reg_x_reg*
   = reason: synthesis names the flip-flops of a register <name>_reg and <name>_reg[i], and get_cells {cfg_reg*} selects every cell whose name starts with cfg_reg: the constraint would also apply to register 'cfg_reg_x'
   = help: rename 'cfg_reg_x' so that its cells no longer start with 'cfg_reg', for example to 'cfg_r_x'
```

Öneri, öteki flop'un sahibinin adında (register, struct register, `sync()`
kaynağı, saat portu, örnek) desenin seçtiği `_reg`'i `_r`, `_q`, `_d` ya da
`_n` ile değiştirir; modülde kullanılmayan ve tablo üzerinde uygulanınca o
adla hiçbir çakışma bırakmayan ilk adı yazar. Böyle bir ad yoksa (ör. `_reg`
üretilen önekin içinde) iki addan birinin değiştirilmesini metinle söyler.
Aynı sahibin birden çok flop'u (struct alanları, zincirin aşamaları) tek
tanıdır; bir niteliğin iki ucu da çakışıyorsa iki tanı çıkar.

Tanı `volt check`'te, `volt build`'de ve dil sunucusunda aynıdır (kısıt
modeli üçünde de koşar).

### 4. Kural tek yerde (ADR-0137)

- Register → SV sinyal adı: `cells::signal_cells` (yaprak adı sv-emit'le
  ortak `leaf_signal`). Tek yer.
- sv-emit'in ürettiği flop adları (`sync_<x>_stage<i>`, `sync_<x>_src`,
  `rst_sync_<saat>_stage<i>`, `<örnek>_<ad>`) kısıt modelinde ikinci kez
  yazılır: `cells::generated_flop`. sv-emit volt-hir'e bağlı değildir
  (ADR-0136), bu adları okuyamaz. Kopyanın çağıranları (`walk.rs`
  `sync_bridge`, `builtin_bridge`, `reset_chains`) ADR-0137 izin
  listesindedir (`signal_class_callers_tests::ALLOWED_CELLS`); onu
  kaldıracak adım B2'dir (kısıt modeli hücre adlarını RTL IR'den okur,
  v0.2.0). Ayrışmayı `sdc_emit_tests`'in hücre adı testi yakalar: üretilen
  her desen üretilen SV'de bir register adlandırır ve başka bir register'ı
  seçmez.

### 5. Testler

- `tests/real_bugs/219_constraint_prefix_capture.volt` (`//~ E0017`) ve
  `511_struct_register_timing.volt` (`//~ PASS`; koşucu yalnız kodlara
  baktığından korumasını `constraint_target_tests` üstlenir).
- `constraint_target_tests`: üç nitelik struct register'da SDC ve XDC'de
  alan hücreleri; iç içe struct ve dizi alanı (alan adları üretilen SV'den
  okunur: tablonun SV kuralından türediği); `sync()` köprüsü ile niteliğin
  aynı adları; `ui/fail/387` ve `388`; `slower` tanı almaz; önerilen ad
  uygulanınca tanı gider, yeni tanı çıkmaz, kısıt dosyası yazılır; yerleşik
  primitif varsayımı.
- `constraints_tests` (volt-hir): üretilen senkronizör, yakalama ve reset
  zinciri register'ıyla, primitif örneğiyle, struct alanıyla, aynı kuralın
  öteki ucuyla çakışma; kaynak desen denetlenmez; durumsuz primitif; alt
  modülde tek tanı.
- `sdc_emit_tests`: hücre adı testi `ui/pass/173`'ü ve `examples/sample_link`'i
  kapsar ve başka register seçen deseni reddeder.
- `lsp_protocol_tests`: E0017 dil sunucusunda.
- `scripts/sta/sweep.py`: her desen (struct grubunda her biri) en az bir
  hücre bulur ve yalnız kendi register'ının hücrelerini (`<ad>_reg`,
  `<ad>_reg[i]…`) bulur.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni yazım yok.
2. **Çıkarım (İ2):** hedef adlar üretilen SV'nin adlandırmasından türer;
   çıktı `cli-contract.md`'nin "register hücre adları `get_cells
   {ad_reg*}`" kuralını struct register için doğru yapar.
3. **Anlam değişikliği (İ3):** sessiz yanlış düzeltmesi (ADR-0100).
   - **Üretilen SDC/XDC değişir:** struct register'a yazılan nitelik alan
     başına desen alır. Depoda (`examples/`, şablonlar, `tests/ui/pass`,
     `tests/fixtures`, `tests/real_bugs`, kitabın blokları; 337 derlenen
     girdi, 231'inde kısıt dosyası) böyle bir nitelik yoktu.
   - **Yeni tanı kodu yok:** E0017 var olan koddur (desteklenmeyen ya da
     tutarsız kısıt).
   - **Önce kabul edilen bir girdi E0017 alabilir:** kısıtlı bir
     register'ın yanında adı `<ad>_reg` ile başlayan bir flop varsa. Aynı
     337 girdinin 62 nitelik deseni ve 315 senkronizör aşama deseninin
     hiçbiri başka bir flop seçmiyordu (üretilen SV'ye karşı sayıldı); depoda
     E0017 alan dosya yok. Bu ret B2 (kesin hücre adları) gelince
     kalkabilir (Sınırlar).

   CHANGELOG'da "Davranış değişikliği".
4. **Niyet tahmini (İ4):** derleyici hangi register'ın kastedildiğini
   tahmin etmez; desen birden çok register'ı seçerse reddeder ve yeniden
   adlandırmayı önerir.

## Doğrulama

- **Ölçümler** (`main` `c97e6b68`, kaynak değişmeden): belgedeki b01–b07
  yeniden koşuldu, sonuçlar ölçüm belgesiyle aynı (b01 `slow_reg*` 16
  hücre; b02 `cfg_reg*`, `acc_reg*`, `st_reg*` 16'şar; b03 ve b07 `p_reg*`,
  `h_reg*` 0; b05 `sync_x_stage0_reg*` 2). Dalda b01, b02 (üç tanı), b03,
  b05 ve b06 E0017 alır; b04 geçer (kaynak deseni); b07 `{p_a_reg* p_b_reg*}`
  ve `{h_a_reg* h_b_reg*}` yazar.
- **Önce kırmızı:** `constraints_tests`'in dokuz yeni testi,
  `constraint_target_tests`'in altı testi (`issue_511_…`, iç içe alan,
  köprü/nitelik aynılığı, `ui_fail_387`, `ui_fail_388`, öneri gidiş-dönüşü),
  `lsp_reports_e0017_…`, `sdc_emit_tests::every_generated_cell_pattern_…`
  (173'te `cfg_reg*`, `rec_reg*`, `hold_reg*` SV'de register bulamıyor) ve
  gerçek hata koşucusu (`219`: E0017 bekleniyor, PASS) main'de düşer;
  sonra hepsi geçer.
- **OpenSTA 3.1.0** (Yosys 0.66, tek kap, `--rm`):
  - #511 (`tests/real_bugs/511`): main'de `p_reg*`, `h_reg*`, `m_reg*` 0
    hücre (`Warning 349`), `p_a_reg[1] → acc_reg[7]` gerekli 9.90 ns,
    `p_a → h_a` ve `p_a → m_a` 9.90'a karşı zamanlanıyor. Dalda her alan
    deseni 8 hücre; gerekli 4.90 ns (5 ns sınırı), `p_a → h_a` "No paths
    found" (false path), `p_a → m_a` 19.90 ns (iki çevrim). SDC ve XDC
    aynı.
  - #219 (`tests/real_bugs/219`): main'de `slow_reg*` 16 hücre
    (`slow_reg_reg[0..7]` dahil), `slow → slow_reg_reg[0]` gerekli 39.90
    ns: gevşetme ikinci register'a uygulanıyor. Dalda E0017, kısıt dosyası
    yazılmaz.
  - `examples/sample_link/scaler.volt` (struct register'lı biçim): main'de
    `a_r_reg*`, `o_r_reg*` 0 hücre, multicycle düştüğü için
    `prod_r_reg[18]` −3.00 ns (VIOLATED). Dalda alan desenleri 2, 12, 2,
    12, 1 hücre; `prod_r_reg[18]` 19.90 ns (MET), `o_r_value`/`o_r_clip`
    5.90 ns (6 ns sınırı).
  - `tests/ui/pass/173`: 12 desen, her biri kendi register'ının hücrelerini
    buluyor; `slower` ve `cfg_ab` seçilmiyor (sweep'in yeni denetimi temiz).
- **Çıktı karşılaştırması** (ADR-0147'nin yöntemi): main ile dalın
  ikilileri `examples/` (proje kökünden), şablonlar, `tests/ui/pass`,
  `tests/ui/fail`, `tests/fixtures`, `tests/real_bugs` ve kitabın 30 `volt`
  bloğunda (910 girdi) `volt check` ve `volt build --emit=sdc,xdc`: 903'ünde
  çıkış kodu, tanılar ve üretilen dosyalar (sürüm satırı dışında) aynı. 7
  fark: `examples/sample_link/scaler.volt` ve `clocked_top.volt` (struct
  register'lara dönen kaynak; kısıt dosyaları alan desenleri yazar),
  `tests/real_bugs/219` ve `511`, `tests/ui/pass/173`, `tests/ui/fail/387` ve
  `388`. Beklenen listeyle aynı.
- `examples/sample_link` testbench'leri (`scaler_test.volt`,
  `clocked_top_test.volt`) Docker'da Verilator 5.054 ile 10/10 geçer.

## Sınırlar

- **E0017'nin bu biçimi B2 ile kalkabilir.** Kesin hücre adları
  (`get_cells {slow_reg slow_reg[*]}`, ya da üretimden sonra desenleri
  SV'deki bildirimlerle sayan son güvence) gelince iki register `slow` ve
  `slow_reg` adlarıyla yan yana durabilir. B2 hir/sv-emit sınırını geçer;
  RTL IR'yle (ADR-0136 Aşama 2) v0.2.0'da ele alınır.
- **Struct port (#229)** bu ADR'nin dışındadır: `@false_path` bir struct
  porta yazılınca kısıt `get_ports cfg` olur, SV'de portlar `cfg_a`,
  `cfg_b`'dir. Aynı `signal_cells` port ucuna da uygulanabilir (`endpoint`'in
  port kolu); ayrı karar.
- **Denetlenmeyen desenler.** Yerleşik primitiflerin geçiş desenleri
  (`fifo_wgray_reg*`) ve reset zincirlerinin `ASYNC_REG` desenleri
  (`rst_sync_clk_stage0_reg*`) başka bir flop'u seçebilir (kullanıcının
  `fifo_wgray_regx` adlı bir register'ı); bu ADR yalnız nitelik uçlarını ve
  `sync()` aşamalarını denetler. Kullanıcı modülü örneğinin hücresi (örnek
  adı `slow_reg_u` olan bir alt modül) flop değildir, tabloda yoktur.
- **Araçların hücre adlandırması.** `<ad>_reg` ve `<ad>_reg[i]` Vivado /
  Design Compiler geleneğidir (Yosys ölçümünde `fixnames.py` aynı adı
  verir); Quartus `<ad>[i]` kullanır (ADR-0054). Vivado'nun çoğaltma ve RAM
  adlandırması ölçülmedi; XDC Vivado'da okutulmadı, OpenSTA'da yaklaşığı
  okutuldu.
- Yerleşik primitif kuralı (`i_<ad>`, `<ad>`'da "reg" yok) sv-emit'in
  bugünkü adlarına dayanır; yeni bir primitif ya da iç ad bu varsayımı
  bozarsa test düşer.

## Reddedilenler

- **B2: kesin hücre adları ya da üretimden sonra sayım** (v0.2.0). Her
  `get_cells` satırının metni değişir (.sdc'de 36 dosyada 105 satır,
  .xdc'de 50 dosyada 244 satır); bellek dizileri yıldızlı kalmak zorunda;
  sentez adlandırmasına bağlılık artar ve kısıt modeli (hir) ile SV adları
  (sv-emit) arasındaki sınırı geçmeyi gerektirir (RTL IR).
- **B3: yalnız struct'ı alanlarına açmak.** #511'i kapatır ama #219'u
  alanlara taşır: `p_a_reg*` kullanıcının `p_a_reg`'ini seçer (b03); kural
  iki yerde kalır.
- **Deseni daraltmak** (`<ad>_reg` yerine `<ad>_reg[*]` gibi araca özgü
  bir biçim). Vivado ve Quartus flop'ları ayrı adlandırır; tek bitlik
  register `slow_reg`'in köşeli parantezi yoktur, desen onu kaçırır. Bir
  araca göre daraltılan desen ötekinde hiçbir hücreyi bulmayabilir: #511'in
  biçimine döner.
