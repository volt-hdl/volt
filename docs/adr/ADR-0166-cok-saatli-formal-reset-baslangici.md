# ADR-0166: Çok Saatli Modülde Formal Düzenek Her Reset'i Bütün Saatlerin İlk Kenarına Dek Basılı Tutar (#581)

> Statü: Uygulandı — 2026-12-04
> İlgili: ADR-0086 (F4b düzeneğini genişletir: çok saatli modülde `initial assume` yerine tutma bayrakları; cover derinlik alt sınırı değişmez), ADR-0163 (aynı tutma bayraklarını kullanır; "Sınırlar"daki çok saatli maddeyi kapatır), ADR-0027 (çift saatli primitiflerin "iz ortasında reset yok" varsayımı tutma bitince başlar), ADR-0169 (iki saati aynı saate bağlı primitifte aynı varsayım o saatin tutma bayrağıyla kapılanır)
> Issue: #581
> Tarih: 2026-12-04
> Etkilenen: `crates/volt-sv-emit/src/sva.rs` (YENİ: `is_multiclock`, `ResetHold`, `reset_hold`, `hold_flag`; `RawResetHold` ve `raw_reset_hold` kalktı, ADR-0163'ün bloğu `reset_hold`'un içinde), `crates/volt-sv-emit/src/lib.rs` (`Emitter::formal_multiclock`, `Emitter::mid_trace`; `multiclock_modules` `is_multiclock`'u okur; kontratları yalnız yerleşik primitiflerden gelen modülün düzeneği), `crates/volt-sv-emit/src/builtin_prim.rs` (`builtin_contracts`: çok saatli modülde iz ortası varsayımı düzeneğe bırakılır), `crates/volt-sv-emit/tests/multiclock_reset_formal_tests.rs` (YENİ), `crates/volt-driver/tests/verify_multiclock_reset_tests.rs` (YENİ), `tests/real_bugs/581_two_clock_reset_formal.volt` (YENİ), `CHANGELOG.md`; spec `cli-contract.md` §8a için yama bakımcıda
> DOKUNULMADI: üretilen SV (`volt build`), `--sva inline|separate` çıktısı, tek saat portlu modülün formal SV'si, `.sby` dosyaları, cover derinlik alt sınırı (`harness_steps`), `docs/spec/`

## Sorun

İki ya da daha çok saat portu olan modülün `volt verify` görevi
`multiclock on` ile koşar (ADR-0027): saatler serbest girdidir, bir adım
her saat için bir kenar değildir. F4b'nin düzeneği (ADR-0086
"Kalibrasyon") bu modülde de yalnız port listesinde en üstteki saatin
alan reset koşulunu ve yalnız 0. adımda varsayıyordu
(`initial assume (<reset>)`). İki sonuç:

- Senkron reset ancak bir kenarda etkilidir. Çözücü reset'i 0. adımda
  basıp saat bir kenar görmeden bırakabilir: o saatin register'ları
  serbest başlangıç değerinde kalır.
- Öbür saatlerin reset'i hiç varsayılmaz: o alanın register'ları ve
  senkronizörleri serbest başlar.

Kontrat en üstteki saatte örneklenir (#565); başka alanın register'ını
okuyan bir kontrat, reset'ten ulaşılamayan bir değeri okuyabiliyordu.

### Ölçüm (main `f33e275d`)

Volt 0.1.12 ve #577, `hdlc/formal@sha256:d0852c89…`, `volt verify`
Docker arka ucuyla. Biçimler: `Top`'un iki saati var, `clk_a` (alan A)
üstte, `clk_b` (alan B) altta; bir sayaç `0, 1, 2`'de durur ve kontrat onu
okur. `cov3` = `cover: q == 3` (ulaşılamaz), `inv` = `invariant: q != 3`
(doğru), `cov2` = `cover: q == 2` (ulaşılabilir).

| Biçim | Alanlar | Sayaç | `cov3` (cover) | `inv` (bmc) | `cov2` (cover) |
|---|---|---|---|---|---|
| K (#581'in en küçük biçimi) | A, B `sync active_high`, ortak otomatik `rst` | `clk_b` | verified, 0 | E5001 cycle 2, 6 | 0 |
| KA | aynı | `clk_a` | verified, 0 | E5001 cycle 2, 6 | 0 |
| R | aynı, ham `in rst : reset(sync, active_high)` | `clk_b` | verified, 0 | E5001 cycle 3, 6 | 0 |
| O | A `sync active_high`, B `async active_low` | `clk_b` | verified, 0 | E5001 cycle 2, 6 | 0 |
| S | A `sync active_high`, B `sync active_low` | `clk_b` | verified, 0 | E5001 cycle 2, 6 | 0 |
| T | üç saat; C `negedge`, A ile `rst`'yi paylaşır | her saatte bir | verified, 0 | E5001, 6 | 0 |

Doğru sonuç (elle, tasarımlardan): `cov3` E5001 (çıkış 6), `inv` geçer
(0), `cov2` ulaşılır (0). Doğru tasarım ve ulaşılamaz cover yanlış
sonuç veriyordu; karşı örneklerde reset ya hiç basılmıyor ya da sayacın
saati bir kenar görmeden bırakılıyordu. Sessiz yanlış (ADR-0100).

Aynı kökten ikinci biçim: çift saatli bir yerleşik primitifi (AsyncFifo,
HandshakeSync, PulseSync, AsyncDualPortRam) olan modülde primitifin
"iz ortasında reset yok" varsayımı (ADR-0027,
`always @(posedge clk) assume (!rst)`) her saatin ilk kenarında da
geçerliydi. Otomatik reset portunda (`rst` serbest girdi) senkron
reset'li register'lar ilk kenarda reset'i hiç görmüyordu. Ham reset
portunda ise varsayım zincirin çıkışı içindir ve zincir yalnız bir
kenarda bırakır: `initial assume (rst_sync_clk_stage1)` ile ilk kenarda
`assume (!(rst_sync_clk_stage1))` çelişir, saat hiç kenar veremez ve
görev boşalır. Ölçüm (main): ham reset'li ve çift saatli primitifli
dokuz görevin hiçbirinde tek bir cover ulaşılmıyordu (aşağıdaki tablo;
`examples/hybrid_accel` `HybridTop`'un dört cover'ı,
`examples/sample_link` `Fabric`, `tests/ui/pass` 27, 28, 29, 74, 87,
129, kitabın `sample_bridge`'i). Bu görevlerin bmc ve
prove sonuçları ("verified") hiçbir kenarı denetlemiyordu; cover kipi
primitifin otomatik cover'ını E5001 sayıyordu. Görev modülünde ham
reset portu olmayan 65 (`DualClockBuffer`) ve 88 (`FrameStore`)
boşalmıyordu.

## Karar

### 1. Her reset, bütün saatler ilk kenarını görene dek basılıdır

Yalnız `volt verify`'ın düzeneğinde (Immediate SVA) ve yalnız iki ya da
daha çok saat portu olan modülde:

```systemverilog
    // formal: hold every reset asserted until each clock has had an edge
    logic volt_reset_hold_clk_a;
    initial volt_reset_hold_clk_a = 1'b1;
    always @(posedge clk_a) volt_reset_hold_clk_a <= 1'b0;
    logic volt_reset_hold_clk_b;
    initial volt_reset_hold_clk_b = 1'b1;
    always @(posedge clk_b) volt_reset_hold_clk_b <= 1'b0;
    always @* if (volt_reset_hold_clk_a || volt_reset_hold_clk_b) assume (rst);
    always @* if (volt_reset_hold_clk_a || volt_reset_hold_clk_b) assume (!rst_n);
```

- **Bayrak:** reset'li ve kenarlı her saatin bir tutma bayrağı vardır;
  başta 1, o saatin ilk flop kenarında (`negedge` alanda `negedge`) 0.
  `reset = none` alanın bayrağı yoktur, onun register'ları varsayılmaz.
- **Koşul:** her saatin alan reset koşulu, kendi polaritesiyle
  (`ResetInfo::condition`). Ham portla beslenen alanda koşul bırakma
  zincirinin çıkışıdır (`rst_sync_<saat>_stage1`), F4b'deki gibi. Aynı
  koşulu paylaşan saatler için varsayım bir kez yazılır.
- **Süre:** bayraklardan herhangi biri 1 iken. Bütün saatler ilk
  kenarını görene dek her reset basılıdır.
- **`initial assume`:** F4b'ninki çok saatli modülde yazılmaz; tutma
  onu kapsar (0. adımda bütün bayraklar 1'dir). Çift saatli
  primitiflerin kendi 0. adım varsayımları (`builtin_contracts`) kalır;
  tutmayla aynı şeyi söylerler.
- **Ad:** `volt_reset_hold_<saat>`, çakışırsa `fresh_helper` sonuna `_2`,
  `_3`, … ekler (ADR-0163 ile aynı).

### 2. ADR-0163 ile birleşir

ADR-0163'ün ham reset varsayımı (bir örneğe olduğu gibi giden ham port,
beslediği saatlerin ilk kenarına dek) aynı bayrakları kullanır. İki kural
tek fonksiyondadır, `Emitter::reset_hold`: bir saatin bayrağı bir kez
bildirilir (`hold_flag`), iki varsayım da onu okur. Bu ADR ADR-0163'ü
kapsamaz: tek saatli modülde ADR-0163'ün tutması değişmeden kalır (orada
Karar 1 yoktur); çok saatli modülde ham port varsayımı Karar 1'in
yanında kalır, çünkü örnek ham portu zincirsiz alır ve Karar 1 yalnız
zincirin çıkışını tutar. ADR-0163'ün cover alt sınırı (`harness_steps`,
zincirin iki aşaması) yalnız ham port varsayımından gelir; Karar 1 onu
değiştirmez.

### 3. "İz ortasında reset yok" tutma bitince başlar

Çok saatli modülde çift saatli primitiflerin varsayımı
(`builtin_contracts`) doğrudan yazılmaz; düzenek onu bütün bayraklar 0
olunca başlayacak biçimde kapılar:

```systemverilog
    always @(posedge fast_clk) if (!(volt_reset_hold_fast_clk || volt_reset_hold_slow_clk)) assume (!(rst_sync_fast_clk_stage1)); // formal: no mid-trace reset
```

(`tests/ui/pass/27_async_fifo.volt`, `FifoBridge`.)

Kapısız biçim ilk kenarda Karar 1 ile çelişirdi (reset basılı ve basılı
değil). Tek saat portlu modüldeki çift saatli primitif (her iki saati
aynı porttan) değişmez.

### 4. Kontratları yalnız yerleşik primitiflerden gelen modül

Kullanıcı kontratı olmayan, yalnız yerleşik primitiflerin
kontratlarını taşıyan modülün düzeneği önce yoktu (`sva_immediate`
yalnız modül kontratları için çalışır). Çok saatli böyle bir modül de
Karar 1'i ve Karar 3'ü alır. Tek saatli olanı değişmez.

### 5. Tek kural: çok saatli

"Modül çok saatli koşar" kuralı tek yerde, `sva::is_multiclock` (iki ya
da daha çok saat portu); `multiclock on` görev seçimi
(`EmitOutput::multiclock_modules`) ve düzenek onu okur (ADR-0137).

## Gerekçe

### Neden her saat kendi reset'ini kendi kenarına dek tutmuyor

İlk denenen biçim buydu: `always @* if (volt_reset_hold_clk_b) assume
(rst_n);`, yani her reset yalnız kendi saatinin ilk kenarına dek. K, KA
ve O biçimlerinde doğru sonuç verdi; R'de vermedi: `cov3` yine 3.
adımda ulaşıldı. İz (VCD): A'nın zinciri `clk_a`'nın ilk kenarında
bırakılıyor, `clk_b` henüz kenar görmemiş; kontrat `clk_a`'da örneklenir
ve sayaç (`clk_b`'de, senkron reset'li) serbest değeriyle okunur.
Reset'ler ayrı senkron sinyallerse (R: iki ayrı zincir; S: zıt
polariteli iki port) A'nın bırakılması B'nin register'larını sıfırlamış
olmaz; K'de iki alan aynı `rst`'yi paylaştığı için, O'da B'nin reset'i
asenkron olduğu için (0. adımda etkili) sorun görünmüyordu. S, bu
bulgudan sonra eklendi ve dalın biçimiyle ölçüldü. Bir saatte örneklenen kontratın başka saatin register'ını reset
değerinden okuması için o saatin de bir kenar görmüş olması gerekir:
bütün saatler kenar görene dek her reset basılıdır. Varsayım yalnız
başlangıcı kısıtlar; bütün bayraklar inince reset'ler serbesttir.

Gerçek donanımda reset, bütün alanların saatleri onu görene dek tutulur
(ADR-0027 "iz ortası reset yok" maddesinin gerekçesi). Tutma bu
sözleşmeyi başlangıca taşır.

### Neden `initial assume` yetmiyor

`multiclock on`'da 0. adım bir kenar değildir; senkron reset'in etkisi
saatin ilk kenarındadır. Reset 0. adımda basılı, 1. adımda bırakılırsa
saat o arada kenar görmeyebilir. Tek saatli koşumda her adım bir kenar
olduğundan bayrak yalnız 0. adımda 1'dir ve `initial assume` ile
aynıdır; tek saatli modülün formal SV'si bu yüzden değişmez (Karar 1
yalnız çok saatli modülde).

### Cover derinliği

Tutma bütün saatlerin ilk kenarını bekletir; ilk ulaşılan cover adımı
bu kadar geç olabilir. ADR-0086'nın ofseti (3) ve `harness_steps`
değişmez: ofset "çok saatli koşum kenar başına daha çok adım harcar —
değer yine alt sınırdır" der; alt sınır olarak geçerli kalır
(`the_cover_depth_bound_is_unchanged_by_the_domain_hold`).

Ölçülen kaymalar (ilk ulaşılan sby adımı, cover kipi, derinlik 20):

| Tasarım | main | dal | Neden |
|---|---|---|---|
| K, R, O, S, T `cover: q == 2` | 2 (R 3) | 6 | main'de sayaç serbest başlıyordu (2'de); dalda reset'ten iki kenar, önce bütün saatlerin bir kenarı |
| KA `cover: q == 2` (sayaç `clk_a`'da) | 2 | 7 | aynı; otomatik sayaç cover'ı da 7 |
| cdc şablonu `cover: count_r == 3` | 3 | 13 | main'de `count_r` serbest başlıyordu; dalda reset'ten üç olay, her biri senkronizörden geçer |
| `HybridTop` `TernaryArray` cover'ları (`hybrid_top.volt`) | ulaşılmıyordu | 3–19 | main'de görev boştu |

Testlerde hiçbir beklenen derinlik değişmedi: ADR-0086'nın derinlik
notları tek saatli modüllerdendir, `verify_multiclock_reset_tests`
yalnız sonucu (ulaşıldı / ulaşılmadı) bekler.

## Doğrulama

- **Önce düşen, sonra geçen:**
  - `multiclock_reset_formal_tests` (üretici, 16 test): 11'i main'de
    düşer (ortak reset, zıt polarite, ham reset zinciri, üç saat, reset'siz
    alanın bayrağı, kenarsız saat, örneğe giden ham port, iz ortası kapısı,
    iki primitifte bir kez, yalnız yerleşik kontratlı modül, ad
    çakışması); 5'i iki yanda geçer (tek
    saatli modül `initial assume`'u korur, tek saatli çift saatli
    primitif, `--sva inline|separate` değişmez, kontratsız modül,
    cover alt sınırı). SV metni karşılaştırması Karar 1 ve Karar 3'ün
    biçimi içindir.
  - `verify_multiclock_reset_tests` (sby, araç işinde zorunlu, 11 test):
    main'de 10'u düşer. `real_bugs/581` cover → E5001 (6); K, KA, O, S,
    R, iki ham port, üç saat ve çift saatli primitifli modül için
    `cov3` 6, `inv` bmc 0, `cov2` 0; reset'siz alan iki yanda cover 0,
    bmc 6 (varsayım yok, main'de de geçer); doğru invariant prove 7
    (Sınırlar). Beklenenler tasarımlardan elle.
  - `raw_reset_formal_tests` (15) ve `verify_extern_reset_tests` (7,
    ADR-0163) dalda değişmeden geçer.
  - Değişen iki mevcut test: `emit_tests::immediate_mode_emits_formal_init_state`
    ve `async_ram_emit_tests::immediate_assumes_no_mid_trace_reset_on_both_clocks`
    iki saatli modülde kapısız iz ortası varsayımını bekliyordu; şimdi
    Karar 3'ün kapılı biçimini, iki saatte de, tam metniyle bekler.
- **Biçimler, dalın ikilisiyle** (Docker, aynı imaj): K, KA, R, O, S, T
  için `cov3` E5001 Unreached (6), `inv` bmc 0, `cov2` 0.

- **Çok saatli girdiler, main ve dalın ikilileri** (Docker, aynı imaj,
  derinlik 20; `cov` = görevde ulaşılan cover sayısı / bütün cover'lar):

  | Girdi | bmc main → dal | cover main → dal | Neden |
  |---|---|---|---|
  | `templates/cdc` `EventCounter` | 0 → 0 | 0 → 0 (ilk ulaşma 3. → 13. adım); prove 0 → 0 | `count_r` main'de serbest başlıyordu; dalda reset'ten üç olay |
  | `examples/hybrid_accel/hybrid_top.volt` | 6 → 6 (`HybridTop`'ta ek E5001, cycle 3) | 6 → 6 (`HybridTop` cov 0/4 → 1/4) | main'de görev boştu; dalda `TernaryPe`'nin `requires weight != 2`'si `HybridTop`'ta düşer: `t_weight` serbest girdidir. `TernaryArray` görevi aynı nedenle iki yanda düşer (cycle 2) |
  | `examples/hybrid_accel/hybrid_test.volt` | 6 → 6 (`HybridTop`'ta ek E5001, cycle 3); `HybridTb` dalda 19. adımda 25 dakikadan uzun sürdü | ölçülmedi | main'de iki saatli iki görev (`HybridTop`, `HybridTb`) boştu, koşu 222 s; dalda çözücü gerçek izleri arar |
  | `examples/sample_link/clocked_top.volt` | 0 → 0 | 6 → 6 (`Fabric` cov 0/6 → 1/6) | `fifo_cov_0` (dolu) iki yanda derinlik 20'de ulaşılmaz |
  | `examples/vga/frame_buffer.volt`, `vga_top.volt` | 0 → 0 | 0 → 0, 6 → 6 | aynı sonuç (`VgaTiming.cov_0`, `VgaTop.cov_0` derinlik; ham reset yok) |
  | kitap `two-clocks.md` `sample_bridge` | 0 → 0 | 6 → 0 (cov 0/2 → 2/2) | main'de görev boştu |
  | `ui/pass/129` | 0 → 0 | 6 → 0 (cov 0/6 → 6/6) | main'de görev boştu |
  | `ui/pass/27` | 0 → 0 | 6 → 6 (cov 0/2 → 1/2) | `fifo_cov_0` (16 sözcük dolu) derinlik 20'de ulaşılmaz |
  | `ui/pass/28`, `29`, `74` | 0 → 0 | 6 → 0 (cov 0/1 → 1/1) | main'de görev boştu |
  | `ui/pass/87` | 0 → 0 | 6 → 6 (cov 0/5 → 4/5) | `fifo_cov_0` derinlik |
  | `ui/pass/65`, `88` | 0 → 0 | 0 → 0 | aynı |

  Dalda bmc'de düşen yeni sonuç `HybridTop`'tur (`hybrid_top.volt` ve
  `hybrid_test.volt`); kontrat açığı örneğin kendisindedir
  (`TernaryArray` main'de de aynı kontratla düşer). `HybridTb`'nin
  dal sonucu bu ölçümde alınamadı.
- **Çıktı karşılaştırması (ADR-0147'nin yöntemi):** main ve dalın
  ikilileri 551 girdide (örnekler proje kökünden 44, şablonlar 8,
  `tests/ui/pass` 162, `tests/fixtures` 238, `tests/real_bugs` 66,
  kitabın 33 `volt` bloğu): `volt check` çıkışı ve tanı kodları, `volt
  build --single-file --emit=sva,sdc` dosyaları, `volt verify --mode bmc`
  ve `--mode cover`'ın yazdığı formal SV ve `.sby`. 105 girdide formal SV
  var, 17'sinin görevi çok saatli. `check`, `build` ve `.sby` 551
  girdinin hepsinde aynı; formal SV 16 girdide değişir: yukarıdaki
  tablonun 15 girdisi ve yeni `real_bugs/581`. Değişmeyen çok saatli girdi
  `ui/pass/162`'dir (iki alanı da `reset = none`). Tek saat portlu
  modüllerin formal SV'si hiçbir girdide değişmez.

## Sınırlar

- **`--mode prove` serbest saatlerle:** doğru `invariant: q != 3` bmc'de
  geçer ama prove'da E5002 (7) alır. Tümevarım adımı keyfi bir durumdan
  başlar; kontrat `clk_a`'da örneklenir ve `clk_a` kenarı olmayan bir
  aralıkta `clk_b`'deki sayaç ulaşılamaz `3`'te olabilir. Bu ADR'den
  önce de prove geçmiyordu (temel durum E5001, 6). Kontratlar için
  `invariant` eklemek (sayacın ulaşılabilir değerleri) tümevarımı
  güçlendirir.
- **`--sva inline` ve `--sva separate`** (ticari araçlar) tutmayı almaz;
  orada F4b'nin `initial assume`'u ve primitiflerin kapısız varsayımı
  değişmeden kalır.
- **Hiç kenar görmeyen saat:** çözücü bir saati hiç kenar vermeden
  bırakabilir; o zaman o saatin bayrağı inmez ve bütün reset'ler derinlik
  boyunca basılı kalır. Bu izde kontrat reset'te örneklenir ve
  denetlenmez (`disable iff`); hata gizlemez, yalnız o izi boşaltır.
  Öbür izler ulaşılabilir kalır (`cov2` ulaşılır).
- **Kontratların saati** (#565) değişmez: her kontrat port listesinde en
  üstteki saatte örneklenir.
