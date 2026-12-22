# Volt CLI Sözleşmesi

> STATÜ: BAĞLAYICI
> İlgili: UX Anayasası, `error-recovery.md`
> Aşama: F0'dan itibaren — CI için ÖNKOŞUL
> Karar kayıtları: ADR-0021 (çıkış kodları §2, `build/` dizini §4, stdout/stderr §11), ADR-0004 (`--lang` §3, tanı biçimi §5), ADR-0015 (determinizm İ3, `--release` planı), ADR-0019 (E9001), ADR-0022 (E7001/E7002), ADR-0063 (`check-regmap` §6a, E9003/E9004), ADR-0084 (`doctor` §9a, `new`/`init` §9b, araç keşfi §10), ADR-0094 (Docker köprüsü §8b, §9a, §10)

---

## 0. Tasarım İlkeleri

```
İ1. UNIX GELENEĞİ
    Başarıda sessiz, hatada gürültülü.
    stdout = veri, stderr = tanılar.

İ2. MAKİNE + İNSAN
    Aynı bilgi iki formatta: renkli metin ve JSON.
    CI JSON okur, insan metin okur.

İ3. ÖNGÖRÜLEBİLİR ÇIKTI
    Aynı girdi → aynı çıktı (--release modunda bit-bit).

İ4. TEK KOMUT YETERLİ
    volt run design.volt → derle + simüle + sonuç göster.
    Kurulum, yapılandırma, ön adım yok.
```

---

## 1. Komut Listesi

```
volt new <isim>              Yeni proje oluştur (ADR-0084 §9b)
volt init                    Mevcut dizinde proje başlat (ADR-0084 §9b)
volt doctor                  Kurulum teşhisi: hangi komut çalışır (ADR-0084 §9a)

volt build [dosya]           Derle → SystemVerilog (dosyasız: proje, §4a)
volt check [dosya]           Sadece kontrol (çıktı üretme; dosyasız: proje, §4a)
volt check-regmap <dosya> --against <sürücü>
                             Sürücü ↔ register haritası denetimi (ADR-0063)
volt run [dosya]             Derle + simüle (dosyasız: projenin üst modülü, §4a)
volt test [filtre]           Test çalıştır (--waves, --no-waves, --watch; §8)
volt fmt [dosya]             Biçimlendir
volt explain <KOD>           Hata kodunu açıkla

volt sim [dosya]             Simülasyon                      [F4]
volt verify [dosya]          Formal doğrulama (dosyasız: §4a) [F4]
volt doc [dosya]             Belge üret                      [F5]
volt add <paket>             Bağımlılık ekle                 [V1]
volt diff <v1> <v2>          Anlamsal fark                   [V1]
volt migrate <dosya.v>       Verilog → Volt                  [V1]
```

---

## 2. Çıkış Kodları

**Kritik:** CI bu kodlara güveniyor.

```
KOD  ANLAM                          NE ZAMAN
────────────────────────────────────────────────────────────
0    Başarı                         Hata yok (uyarı olabilir)
1    Derleme hatası                 E-kodu üretildi
2    Kullanım hatası                Geçersiz argüman/bayrak
3    G/Ç hatası                     Dosya bulunamadı, yazma hatası
4    Yapılandırma hatası            Volt.toml bozuk/eksik
5    Test başarısızlığı             Testler çalıştı, bazıları kaldı
6    Doğrulama başarısızlığı        Formal karşı örnek buldu
7    Kanıtlanamadı (ADR-0075)       verify --mode prove: tümevarım tamamlanamadı (sby UNKNOWN)
8    Zaman aşımı (ADR-0075)         verify --timeout doldu (sby TIMEOUT)
101  İç hata (panic)                Derleyici hatası — bug report
130  Kesildi (ADR-0095)             volt test --watch Ctrl-C ile durduruldu
────────────────────────────────────────────────────────────

Uyarılar çıkış kodunu ETKİLEMEZ (--deny-warnings hariç).
Eksik dış araç (Verilator, sby) 3'tür: `volt test`/`run`/`verify` ve
`volt doctor --strict` (ADR-0084 §3). Docker köprüsünün hataları da 3'tür
(daemon kapalı, imaj indirilemedi, konteyner belleği yetmedi); geçersiz
`VOLT_TOOL_BACKEND` değeri 2'dir (ADR-0094, §8b).
`volt verify`'da birden çok görev farklı sonuçla biterse öncelik
6 > 3 > 8 > 7 (ADR-0075: en kesin ve en eyleme dönük sonuç baskın).
Proje kipinde (§4a) Volt.toml'un bulunamaması, kaynak olmaması ve üst
modülün belirlenememesi (aday yok / birden fazla / tanımsız ad) 2'dir.
Hiç test koşmayan `volt test` (test dosyası yok, dosyalarda test bloğu
yok, ad süzgeci hiçbir teste uymuyor) 2'dir (ADR-0160, §8).
Bulunan Volt.toml'un okunamaması (geçersiz TOML, UTF-8 olmayan dosya,
yanlış tip, tanınmayan değer, bilinmeyen anahtar ya da bölüm W0025, var
olmayan `[test] paths` girdisi) projeyi okuyan her komutta, dosya kipi
dahil, 4'tür (ADR-0161, §4a).
```

```rust
#[repr(i32)]
pub enum ExitCode {
    Success       = 0,
    CompileError  = 1,
    UsageError    = 2,
    IoError       = 3,
    ConfigError   = 4,
    TestFailure   = 5,
    VerifyFailure = 6,
    VerifyUnknown = 7,   // ADR-0075
    VerifyTimeout = 8,   // ADR-0075
    InternalError = 101,
    Interrupted   = 130, // ADR-0095: volt test --watch, Ctrl-C
}
```

---

## 3. Genel Bayraklar

Tüm komutlarda geçerli:

```
-h, --help              Yardım göster
-V, --version           Sürüm bilgisi
-v, --verbose           Ayrıntılı çıktı (-vv daha ayrıntılı)
-q, --quiet             Sadece hatalar
    --format=<f>        Çıktı formatı: human | json | short
    --lang=<l>          Tanı dili: en | tr (öncelik: bayrak > VOLT_LANG > Volt.toml [ui] lang > en)
    --color=<c>         Renk: auto | always | never
    --no-color          --color=never kısayolu
-j, --jobs=<N|auto>     Paralel iş sayısı (varsayılan: auto = CPU sayısı; bugün `verify`, ADR-0055)
    --manifest=<yol>    Volt.toml konumu
    --target-dir=<yol>  Çıktı dizini (varsayılan: build/)
```

### Renk Davranışı

```
--color=auto (varsayılan):
  stdout terminal ise → renkli
  boru/dosya ise      → renksiz
  NO_COLOR ortam değişkeni varsa → renksiz
  CI=true ise         → renksiz
```

---

## 4. Çıktı Dizini Yapısı

```
build/
├── rtl/
│   ├── counter.sv
│   └── uart.sv
├── sim/                          [F4]
│   ├── counter.vcd
│   └── counter_tb
├── formal/                       [F4]
│   ├── counter.sby
│   └── counter.sva
├── constraints/                  ADR-0054 (uygulandı): --emit=sdc,xdc
│   ├── VgaTop.sdc                modül başına (create_clock, senkronizör kısıtları; ADR-0065)
│   └── VgaTop.xdc                Vivado lehçesi (+ ASYNC_REG)
├── sw/                           ADR-0053 (uygulandı): --emit=rust,c,regmap
│                                 (her dosya regmap-hash imzalı, ADR-0063)
│   ├── gpio.rs                   no_std Rust sürücüsü (@mmio modülü başına)
│   ├── gpio.h                    C başlığı
│   └── gpio.json                 volt-regmap/1 register haritası
├── docs/                         ADR-0053 (uygulandı): --emit=regmap-md
│   └── gpio.md                   register haritası tabloları
└── .volt-cache/                  artımlı derleme
```

`--target-dir` ile değiştirilebilir. `.gitignore`'a eklenmeli.

---

## 4a. Proje kipi — dosyasız `check`, `build`, `run`, `verify` (ADR-0095)

Dosya argümanı verilmezse komut, çalışma dizininden yukarı ilk
`Volt.toml`'un (ADR-0061 araması ve tavanı) projesinde çalışır. Dosya
verilen her çağrı değişmez.

```toml
[package]
name = "demo"
src = "."
top = "Counter"          # ya da top = ["SocA", "SocB"]
```

- **Kaynaklar:** `src` altındaki `*.volt`, `*_test.volt` hariç; atlama
  kuralları test keşfiyle aynı (§8, ADR-0089).
- **Üst modül:** `top` yazılmışsa o; yoksa projede hiç örneklenmemiş,
  generic olmayan TEK modül. Birden fazla aday, aday yok, tanımsız ya da
  iki dosyada tanımlı ad: kullanım hatası (2), adaylar/modüller listelenir,
  `top = "..."` ve dosya argümanı önerilir. Sessiz seçim yoktur.

| Komut | Proje kipinde |
|---|---|
| `volt check` | her kaynak bir kez; `use` ile yüklenen dosya yükleyenin biriminde denetlenir (tanı tekrarı yok). Tek "Finished/Result"; `--format json` dosya başına bir zarf (ardışık JSON değerleri) |
| `volt build` | üst modül(ler)in dosyaları, sırayla; en kötü çıkış kodu |
| `volt run` | tek üst modül (`--top` projede aranır); listede birden fazlaysa 2 ve `volt run --top <ad>` önerisi |
| `volt verify` | tek üst modülün dosyası; listede birden fazlaysa 2 ve dosya önerisi |

"Next:" satırları proje kipinde dosya adı yazmaz (`Next: volt build`).

**Volt.toml'un okunması (ADR-0161).** Volt.toml tek okuyucuyla, gerçek
bir TOML ayrıştırıcısıyla okunur; geçerli TOML'un her yazımı (tek
tırnaklı dize, çok satırlı dizi, boşluklu başlık, noktalı anahtar,
satır içi tablo) aynı anlamı taşır. Okunan anahtarlar:

| Bölüm | Anahtar | Değer |
|---|---|---|
| `[package]` | `name` | dize |
| `[package]` | `src` | dize (varsayılan `"src"`) |
| `[package]` | `top` | dize ya da boş olmayan dize listesi |
| `[test]` | `paths` | boş olmayan dize listesi (§8) |
| `[lint]` | `unenforced_attributes` | `"allow"` ya da `"warn"` (varsayılan) |
| `[ui]` | `lang` | `"en"` ya da `"tr"` |

Projeyi okuyan komut (`check`, `build`, `run`, `verify`, `test`,
`check-regmap`; dosya kipinde dosyanın dizininden aranan Volt.toml dahil)
okuyamadığı dosyada çıkış kodu 4 ile, hiçbir şey derlemeden durur.
Okunamayan dosya: geçerli TOML değil; UTF-8 değil (UTF-16 adıyla
söylenir; UTF-8 BOM'u kabul edilir); bilinen anahtarın tipi yanlış; liste
boş ya da boş dize içeriyor; değer tanınmıyor; Volt'un okumadığı anahtar
ya da bölüm var (W0025, hata şiddetinde; bölüm dışı anahtar,
`[dependencies]` ve alt tablo dahil). Sessiz varsayılan yoktur. İleti
Volt.toml'daki yeri gösterir; kodsuz hatalar kodlu tanının düzenindedir,
`= for more:` satırı olmadan:

```
$ volt build
error: 'paths' in [test] of Volt.toml must be a list of strings, not a string
  ┌─ Volt.toml:6:9
  │
6 │ paths = "tests"
  │         ^^^^^^^ this is a string
  │
  = reason: Volt does not guess what a value of another type means
  = help: write it as paths = ["tests"]
```

`--format json`'da W0025 zarftadır (`success: false`); kodsuz hatalar
stderr'e insan düzeninde yazılır. Volt.toml'u yalnız `[ui] lang` için
okuyan komutlar (`explain`, `doctor`, `new`, `init`, `lsp`) okunamayan
dosyada İngilizceye düşer, hata vermez.

Volt.toml yoksa:

```
$ volt check
error: 'volt check' needs a file or a project, and no Volt.toml was found here or above
  = help: give a file: volt check design.volt
  = help: or create a project: volt new <name> (then run 'volt check' inside it)
```

---

## 5. `volt build`

> ADR-0024 + ADR-0042 (uygulandı): girdi dosyasının `use` bağımlılıkları
> otomatik yüklenir; çıktı **modül başına** `build/rtl/<Modül>.sv`'dir
> (başlıkta `// Module:` ve modülün kendi kaynak dosyası). `--single-file`
> aşağıdaki `build/rtl/<kaynak>.sv` düzenini korur. Bu bölümdeki örnekler
> `--single-file` çıktısını gösterir.
>
> **Çıktı kümesi (ADR-0042 Ek):** yalnız ana dosyanın modülleri ve onların
> örnekleme kapanışı yazılır; `use` ile yüklenen dosyanın örneklenmeyen
> modülleri (ve onların `.sva`, SDC/XDC, `@mmio` sürücüleri) çıktıya
> girmez. Modülsüz birim (yalnız fn/const/tip — kütüphane) SV üretmez:
> çıkış 0, `0 SV file(s)`, JSON `artifacts: []`, insan çıktısında
> `Note no module in '<dosya>' — no SystemVerilog written`.

```bash
volt build [SEÇENEKLER] [DOSYA]
```

```
SEÇENEKLER:
    --release             Deterministik build + volt.lock
    --emit=<tür,...>      sva | rust | c | regmap | regmap-md   (uygulandı)
                          sdc | xdc                           (uygulandı, ADR-0054)
                          json-ast | json-hir | none          [V1]
    --check-regmap        Üretilen sürücü ↔ üretilen RTL adres çözümlemesi
                          (uygulandı, ADR-0063; bkz. §6a)
    --sdc-style=<stil>    targeted (varsayılan) | clock-groups — alanlar
                          arası kısıtlar (uygulandı, ADR-0065 §4.3)
    --target=<hedef>      generic | fpga-xilinx | fpga-intel |
                          asic-generic | asic-sky130
    --optimize=<seviye>   structure | aggressive
    --out=<dosya>         Tek dosya çıktısı
    --deny-warnings       Uyarıları hata say
```

### Yazılım çıktıları — `--emit=rust,c,regmap,regmap-md` (ADR-0053)

> ADR-0053 (uygulandı). Birimdeki her `@mmio` modülü (ADR-0044) için
> register haritasından yazılım tarafı üretilir; dosya adı modül adının
> snake_case halidir (`GpioRegs` → `gpio_regs`).

| `--emit` | Dosya | İçerik |
|---|---|---|
| `rust` | `build/sw/<modül>.rs` | `no_std` Rust sürücüsü: `struct <Modül> { base: *mut u32 }`, `BASE`/`*_OFFSET`/`*_MASK` sabitleri, `read_volatile`/`write_volatile` erişimciler; ReadOnly alana setter, WriteOnly alana getter ÜRETİLMEZ; `@self_clearing` → `trigger_*`, `@w1c` → `clear_*` |
| `c` | `build/sw/<modül>.h` | `#define <MOD>_BASE`, `<MOD>_<REG>`, `_OFFSET`, `_MASK`, alan başına `_SHIFT`/`_MASK`; `static inline <mod>_get_/_set_/_trigger_/_clear_<reg>_<alan>()` |
| `regmap` | `build/sw/<modül>.json` | `volt-regmap/1` şeması (ADR-0053 §5): `name`, `base`, `bus`, `registers[{name, offset, address, access: rw\|ro\|wo, volatile, fields[{name, lsb, width, type, reserved, self_clearing, w1c, doc}]}]` |
| `regmap-md` | `build/docs/<modül>.md` | `\| Offset \| Name \| Access \| Description \|` özet tablosu + register başına bit alanı tablosu; açıklamalar Volt `///` doc yorumlarından |

Kurallar:

- Değerler virgülle birleşir (`--emit=sva,rust,c`); yinelenen tür bir
  kez yazılır. Yazılan yollar JSON zarfının `artifacts` listesine RTL
  ve SVA dosyalarından SONRA girer; insan biçiminde `Output` satırı.
- Derleme hatası varsa yazılım çıktısı da üretilmez (RTL ile aynı kural).
- Birimde `@mmio` modülü yoksa dosya üretilmez; çıkış kodu 0, insan
  biçiminde `Note: no @mmio module in the unit; --emit=... produced nothing`.
- Birimde generic bir `@mmio` modülü varsa (örneklenmiş ya da değil)
  `--emit=rust,c,regmap,regmap-md` ve `--check-regmap` **E0003** ile durur
  (#516): hiçbir çıktı yazılmaz, çıkış kodu 1'dir (§2), yukarıdaki not
  çıkmaz. İleti modülün adını ve #516'yı anar. `volt check`, `volt build`
  ve `--emit=sva` etkilenmez: register bloğu her örneğin SV'sine yazılır.
- Doc yorumları (`///`) modül, register ve alan seviyesinde dört çıktıya
  aktarılır.
- ADR-0063: `.h` ve `.rs` ilk iki satırı imzadır —
  `// Generated by Volt <sürüm> from <kaynak>` ve `// regmap-hash: <16 hex>`;
  JSON'da `regmap_hash` anahtarı. Register başına reset sabiti (C
  `<MOD>_<REG>_RESET`, Rust `<REG>_RESET`, JSON `reset`); Rust'ta alan
  başına `<REG>_<ALAN>_SHIFT`/`_MASK`. Hash yalnız denetlenen olgulardan
  hesaplanır (doc yorumu, kaynak adı, sürüm ve sıra girmez).
- `--check-regmap`: her `@mmio` modülü için istenen sürücü türleri
  (hiçbiri istenmediyse `c`, `rust`, `regmap` bellekte) yeniden okunur ve
  modülün SV'sindeki adres çözümlemesiyle (`mmio_whit`/`mmio_rhit`,
  `case (ar_addr)`/`case (aw_addr)`, okuma maskesi, W1C biti, reset)
  karşılaştırılır. Ayrışma derleyici hatasıdır: E9003, çıkış 1. Uyumda
  insan biçiminde `Regmap drivers match the RTL address decode (N @mmio
  module(s))`; `@mmio` modülü yoksa `Note: ... --check-regmap checked nothing`.

### Zamanlama kısıtları — `--emit=sdc,xdc` (ADR-0054, ADR-0065)

> ADR-0054 (uygulandı). Saat portu olan her modül için, modül üst modül
> kabul edilerek `build/constraints/<Modül>.sdc` (Synopsys/Quartus/
> OpenSTA) ve/veya `.xdc` (Vivado) yazılır; dosya adı ADR-0024 ile aynı
> (modül adı). Alt modül örnekleri `örnek/` önekiyle düzleştirilir.
>
> ADR-0065 (uygulandı): varsayılan `--sdc-style=targeted` saat grubu
> YAZMAZ; yalnız üretilen senkronizörlerin ilk aşamasına giden yol ve ham
> reset portunun etkinleşme yolu kısıtlanır. Alanlar arası başka her yol
> zamanlanır (senkronizörsüz geçiş zamanlama aracında ihlal olarak
> görünür), reset bırakma yolları recovery/removal olarak analiz edilir.
> `--sdc-style=clock-groups` ADR-0054 çıktısını üretir ve başlığa
> `# Style: clock-groups — paths between domains are NOT timed; see ADR-0065`
> yazar.

| Kaynak | Üretilen satır (`targeted`) |
|---|---|
| `domain D { frequency = 100.mhz }` + `in clk : clock @D` | `create_clock -name clk -period 10.000 [get_ports clk]` |
| modülün saat çıkış portu `out co : clock` (ADR-0159) | `create_clock` YOK: saat onu süren saattir; modülün içinde `co` alanının giriş saatine eşlenir (`co = ci` için `ci`); `@timing(co = F)` E0017 |
| bir çocuğun saat portuna bağlı örnek saat çıkışı `p.c0` (alanı `D`, frekanslı; çocuk `extern` ya da Volt modülü) | `create_clock` YOK; yorum `# p.c0: domain 'D', <Hz> Hz -- instance clock output p/c0, no create_clock here (W0022)`; periyodu `p.c0` ile çalışan köprülerin `T_kaynak`'ıdır |
| iki+ farklı alan | `set_clock_groups` YOK; açıklayıcı yorum (`clock-groups` stilinde `set_clock_groups -asynchronous -group [get_clocks {a}] -group [get_clocks {b}]`) |
| `sync()` / `sync3()`, `HandshakeSync` req/ack, `PulseSync` toggle | `.sdc`: `set_false_path -from ... -to [get_cells {<ilk aşama>_reg*}]`; `.xdc`: `set_max_delay -datapath_only <T_kaynak> -from ... -to ...` |
| `AsyncFifo` gray işaretçiler | `.sdc`: `set_max_delay -ignore_clock_latency <T_kaynak>`; `.xdc`: `set_max_delay -datapath_only <T_kaynak>` + `set_bus_skew <T_kaynak>` |
| `AsyncFifo` / `AsyncDualPortRam` belleği, `HandshakeSync` verisi | `set_false_path` (iki lehçe) |
| ham reset portu `in r : reset(...)` | `set_false_path -from [get_ports r]`; zincir `rst_sync_<saat>_stage<i>` yorumla listelenir |
| XDC, her senkronizör ve reset zinciri | `set_property ASYNC_REG TRUE [get_cells {..._reg*}]` |
| `@timing(clk = F)` / `@timing(clk >= F)` | alan frekansı yoksa `create_clock` kaynağı; varsa tutarlılık denetimi (E0017) |
| `@timing(max_delay(a, b) <= 5.ns)` / `min_delay(a, b) >= 1.ns` | `set_max_delay 5.000 -from ... -to ...` / `set_min_delay` |
| `@false_path(from = a, to = b)` (modül, port, `reg`) | `set_false_path -from ... -to ...` |
| struct tipli port ucu (`in cfg : Cfg`, ADR-0190) | her alan portu: `[get_ports {cfg_a cfg_b}]`; alt modülde `-through [get_pins {u/cfg_a u/cfg_b}]`; `struct port` bundle'ına `@false_path`/`@multicycle` E0017 |
| `@multicycle(from = a, to = b, cycles = N)` / `reg` üstünde `@multicycle(N)` | `set_multicycle_path N -setup` + `N-1 -hold` |

Kurallar:

- Dosya başlığı `# Generated by Volt <sürüm>` / `# Source: <dosya>` /
  `# DO NOT EDIT` / `# Module: <Modül>`; çıktı deterministiktir.
- Frekansı bildirilmemiş alan **W0022** (alan başına bir kez, yalnız
  `--emit=sdc,xdc` istendiğinde) — `create_clock` üretilmez, yorum satırı
  yazılır; o saat `set_clock_groups`'a girmez. `T_kaynak` geçişin kaynak
  saatinin periyodudur (AsyncFifo okuma işaretçisi ve HandshakeSync ack
  için hedef saat); kaynak saatin frekansı yoksa `set_false_path` yazılır
  ve bir yorum satırı nedenini söyler; kaynak saat yoksa (alansız giriş
  portu) `set_false_path` doğru kısıttır.
- Bir örneğin saat çıkışı (`p.c0`, domain-inference.md K8c) bir çocuğun
  saat portuna bağlıysa alanı alan çıkarımından okunur. Alan modülün bir
  saat portunun alanıysa (saat tamponu, `out o : clock @i`) saat o
  porttur. Değilse ebeveynin kısıt dosyasında `create_clock` almaz (pin
  üstünde saat yazılmaz); alanın frekansı varsa o saatle çalışan köprülerin
  `T_kaynak`'ıdır ve **W0022** saati adıyla söyler (ilk bağlaması başına
  bir kez, yalnız `--emit=sdc,xdc` istendiğinde): ebeveynin dosyasında o
  saatin register'ları zamanlanmaz; onları saat portuna bağlandığı çocuğun
  dosyası ya da kullanıcının pine yazdığı saat zamanlar. Kaynağı
  `-from [get_clocks ...]` gerektiren köprü (`let` kaynaklı `sync()`) o
  saati adlandıramaz: `set_false_path` ve nedenini söyleyen bir yorum
  satırı. Örnek saati `set_clock_groups`'a girmez. Frekanssız alanda yeni
  uyarı yoktur: bağlandığı çocuk saat portunun alanının W0022'si söyler
  (ADR-0157).
- Otomatik reset portu (`rst`/`rst_n`) hiçbir kısıt almaz; zincir çıkışından
  register temizleme pinlerine giden yollar hiçbir stilde kapatılmaz.
- Tek alanlı modülün çıktısı iki stilde aynıdır (yalnız `# Style:` satırı).
- Desteklenmeyen nitelik biçimi ya da alan frekansıyla çelişki **E0017**
  (her zaman, `volt check` dâhil); hata varsa kısıt dosyası yazılmaz.
- Bir niteliğin ya da bir `sync()` senkronizörünün aşamalarının
  `<ad>_reg*` deseni modülün başka bir flop'unun hücresini de seçiyorsa
  (register, struct alanı, üretilen senkronizör ya da reset zinciri
  register'ı, yerleşik primitif örneği; ör. `slow` ve `slow_reg`) **E0017**:
  kısıt o flop'a da uygulanırdı. Adı ötekini `_reg` olmadan uzatan register
  (`slower`) seçilmez (ADR-0154). Aynı kural yerleşik CDC primitifinin
  geçiş `-to` ve ASYNC_REG desenlerine (`fifo_wgray_s0_reg*`), ham reset
  zincirinin ASYNC_REG desenine (`rst_sync_clk_stage0_reg*`) ve kullanıcı
  modülü ile `extern` örneklerinin hücrelerine (`slow_reg_u`) uygulanır;
  primitifin `-from` deseni denetlenmez (ADR-0189).
- Yollar JSON `artifacts` listesine RTL ve SVA'dan sonra girer; saat
  portlu modül yoksa `Note: no module with a clock port in the unit;
  --emit=sdc produced nothing`, çıkış 0.
- Register hücre adları Vivado / Design Compiler geleneğiyle
  `get_cells {ad_reg*}`; Quartus kullanıcısı deseni uyarlar. `ad` üretilen
  SV'deki sinyalin adıdır: struct register alan başına bir desen alır,
  `get_cells {p_a_reg* p_b_reg*}` (iç içe alan `p_i_x_reg*`; sv-mapping §3,
  ADR-0154).

### İnsan Çıktısı — Başarı

```
$ volt build counter.volt
   Derleniyor counter.volt
    Tamamlandı 0.12s
     Çıktı build/rtl/counter.sv (34 satır)
```

### İnsan Çıktısı — Hata

```
$ volt build design.volt
   Derleniyor design.volt

error[E3001]: iki farklı saat alanı doğrudan bağlanamaz
  ┌─ design.volt:12:14
   │
12 │     result = data
   │              ^^^^ 'data' → fast_clk alanında (satır 4)
   │     ^^^^^^ 'result' → slow_clk alanında (satır 5)
   │
   = neden: sinyal kararsız bir anda yakalanabilir
   = çözüm: result = sync(data, slow_clk)
   = daha fazla: volt explain E3001

warning[W1001]: kullanılmayan sinyal: 'temp'
  ┌─ design.volt:8:9
   │
 8 │     let temp = a + b
   │         ^^^^
   │
   = çözüm: '_temp' olarak yeniden adlandırın

     Hata: 1 hata, 1 uyarı nedeniyle derleme başarısız
```

Çıkış kodu: 1

### JSON Çıktısı

```bash
volt build --format=json design.volt
```

```json
{
  "version": "1",
  "command": "build",
  "success": false,
  "diagnostics": [
    {
      "code": "E3001",
      "severity": "error",
      "message": "iki farklı saat alanı doğrudan bağlanamaz",
      "spans": [
        {
          "file": "design.volt",
          "start": { "line": 12, "col": 14, "byte": 245 },
          "end":   { "line": 12, "col": 18, "byte": 249 },
          "label": "'data' → fast_clk alanında",
          "primary": true
        },
        {
          "file": "design.volt",
          "start": { "line": 12, "col": 5, "byte": 236 },
          "end":   { "line": 12, "col": 11, "byte": 242 },
          "label": "'result' → slow_clk alanında",
          "primary": false
        }
      ],
      "notes": [
        { "kind": "reason", "text": "sinyal kararsız bir anda yakalanabilir" }
      ],
      "help": "result = sync(data, slow_clk)",
      "suggestions": [
        {
          "span": {
            "file": "design.volt",
            "start": { "line": 12, "col": 14, "byte": 245 },
            "end":   { "line": 12, "col": 18, "byte": 249 }
          },
          "replacement": "sync(data, slow_clk)",
          "applicability": "machine-applicable"
        }
      ],
      "explain_url": "https://volthdl.org/errors/E3001"
    }
  ],
  "summary": { "errors": 1, "warnings": 1 },
  "artifacts": [],
  "duration_ms": 118
}
```

**`applicability` değerleri:**
```
machine-applicable  → otomatik uygulanabilir (LSP quick-fix)
maybe-incorrect     → öneri, kullanıcı kontrol etmeli
has-placeholders    → şablon, doldurulması gerekiyor
unspecified         → sadece bilgi
```

### Short Format

CI logları için tek satır:

```bash
volt build --format=short design.volt
```
```
design.volt:12:14: error[E3001]: iki farklı saat alanı doğrudan bağlanamaz
design.volt:8:9: warning[W1001]: kullanılmayan sinyal: 'temp'
```

---

## 6. `volt check`

Çıktı üretmeden sadece doğrulama. `build`'den hızlı.

```bash
$ volt check design.volt
    Kontrol design.volt
    Tamamlandı 0.08s
       Sonuç 0 hata, 2 uyarı

  todo! bulundu (2):
    design.volt:14  "LRU mu FIFO mu?"       [tip: bits<3>]
    design.volt:22  "politika belirlenecek" [kontrat]
```

**`todo!` listesi burada gösteriliyor** — `build --release`
bunları hata sayıyor (E9001).

Dosyasız `volt check` projenin her kaynağını denetler (§4a, ADR-0095).

## 6a. `volt check-regmap` — sürücü ↔ register haritası (ADR-0063)

> ADR-0063 (uygulandı). Daha önce Volt'un ürettiği bir sürücü dosyasını
> (bayat olabilir, elle düzenlenmiş olabilir) tasarımın BUGÜNKÜ `@mmio`
> haritasıyla karşılaştırır. Firmware deposundaki başlığın CI denetimi
> içindir.

```bash
volt check-regmap [SEÇENEKLER] <DOSYA.volt> --against <sürücü> [--against <sürücü> ...]
```

```
SEÇENEKLER:
    --against <dosya>   .h (--emit=c) | .rs (--emit=rust) | .json (--emit=regmap);
                        tekrarlanabilir, en az bir tane zorunlu
    --format <f>        human | json | short
```

Karşılaştırılanlar: taban adres; register adı, offset, erişim, bit
maskesi, reset değeri; alan adı, bit konumu, genişlik/maske, davranış
(`normal` | `W1C` | `self-clearing`); eksik (RTL'de var, dosyada yok) ve
fazla (dosyada var, RTL'de yok) register/alan. Erişim erişimci
fonksiyonlarının varlığından okunur. **Yorum, boşluk ve bildirim sırası
ayrışma değildir.** Aynı Volt sürümünün ürettiği dosyada erişimci kodu
da yorumsuz belirteç belirteç karşılaştırılır.

Önce içerikten yeniden hesaplanan `regmap-hash`'e bakılır: tasarımınkine
eşitse ayrıntılı fark listesi atlanır (hızlı yol). Beyan edilen hash
yalnız nedeni sınıflandırır (bayat / üretildikten sonra düzenlenmiş).

```
$ volt check-regmap gpio.volt --against firmware/gpio.h
    Checking gpio.volt against 1 file(s)
error[E9003]: register map drift in firmware/gpio.h
  ┌─ firmware/gpio.h:2:1
  │
2 │ // regmap-hash: 5a1c09e2b7d34f60
  │ ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ the design's regmap-hash is 0c9e41d7a2b3f815
  │
  = note: GPIO_DIR offset: file 0x0C, RTL 0x04
  = note: missing in file: GPIO_DATA_IN (0x08)
  = reason: the file is stale: it was generated from an older register map (its regmap-hash matches its own content)
  = help: regenerate with volt build --emit=c gpio.volt
  = for more: volt explain E9003

    Finished 0.01s
      Result 0 of 1 file(s) match the register map
```

Uyumlu dosya için insan biçiminde `Match <yol> (regmap-hash <h>, hash match)`.

Volt'un üretmediği dosya (uzantı `.h`/`.rs`/`.json` değil, imza yok,
imzadan önceki Volt sürümü, imzalı ama zorunlu bildirimi silinmiş) sessizce
geçmez: **E9004**. Elle yazılmış başlıklar ayrıştırılmaz.

Çıkış kodları (§2):

| Kod | Durum |
|---|---|
| 0 | Tüm `--against` dosyaları uyumlu |
| 1 | En az bir E9003/E9004, ya da tasarımda derleme hatası |
| 2 | `--against` verilmedi, ya da tasarımda `@mmio` modülü yok |
| 3 | Tasarım ya da `--against` dosyası okunamadı |

`--format=json`: §5 zarfı (`"command": "check-regmap"`) + `regmap_check`:

```json
"regmap_check": {
  "design_hashes": { "Gpio": "0c9e41d7a2b3f815" },
  "files": [
    { "path": "firmware/gpio.h", "format": "c", "status": "drift",
      "module": "GPIO", "declared_hash": "5a1c09e2b7d34f60",
      "content_hash": "5a1c09e2b7d34f60", "design_hash": "0c9e41d7a2b3f815",
      "generator_version": "0.1.0", "fast_path": false, "code_compared": false,
      "cause": "stale",
      "drift": [ { "kind": "offset", "subject": "GPIO_DIR", "file": "0x0C", "rtl": "0x04" } ] }
  ]
}
```

- `status`: `match | drift | unsupported` (`unsupported` → `reason`:
  `extension | not_volt | old_volt | malformed`).
- `drift[].kind`: `module | base | offset | access | mask | reset |
  missing_register | extra_register | missing_field | extra_field |
  field_lsb | field_mask | field_access | inconsistent | code`.
- `cause`: `stale | edited | stale_and_edited | null`.

---

## 7. `volt run`

```bash
$ volt run counter.volt
   Derleniyor counter.volt
   Simüle ediliyor (100 döngü)

   döngü  enable  count
   -----  ------  -----
       0       0      0
       1       1      1
       2       1      2
       ...

    Tamamlandı 0.34s
```

```
SEÇENEKLER:
    --cycles=<N>      Simülasyon döngü sayısı (varsayılan: 100)
    --vcd=<dosya>     Dalga formu kaydet
    --top=<modül>     Üst modül (varsayılan: tek modül; proje kipinde Volt.toml top)
    --contracts       Kontratları izleyici olarak çalıştır (ADR-0064)
```

Dosyasız `volt run` projenin üst modülünü simüle eder (§4a, ADR-0095).
64 bitten geniş (Verilator `VlWide`) ya da genişliği derleme zamanında
çözülemeyen portlar tabloda `0x` + onaltılık yazılır (32 bitlik sözcük
başına 8 basamak), duman uyarıcısı onlara da 1 yazar (ADR-0095 §5).

`--contracts` (ADR-0064) varsayılan KAPALIDIR: duman uyarıcısı (saat
dışı girişler 1) tasarımın varsayımlarını gözetmez. Açıkken koşu durmaz;
tablodan sonra her ihlal ve cover özeti basılır (biçim §8). Kontrat
ihlali çıkış kodu 5'tir; `requires`/`assume` ihlali yalnız raporlanır.

`extern module` (ADR-0076): örneklenen her extern'ün SV gövdesi
`@source("yol")` ile bilinmelidir; `run`, `test` ve `verify` bu dosyaları
aracın çalışma dizinine kopyalar ve dosyanın uzantısına göre verir
(ADR-0164). `.sv`, `.v` ve tanınmayan her uzantı `extern_<ad>` olarak
kopyalanır ve üretilen SV'den ÖNCE derlenir. Başlık (`.svh`, `.vh`) ve
veri dosyası (`.hex`, `.mem`, `.dat`, `.bin`, `.txt`) derlenmez: kendi
adıyla, extern'in `@source`'undaki bütün dosyaları tutan dizine göre
yoluyla kopyalanır (`@source("rtl/rom.sv", "rtl/data/rom.hex")` →
`data/rom.hex`); kopyaların kök dışındaki dizinleri include dizinidir
(Verilator `-I`, Yosys `read_verilog -I`). `.vlt` yalnız Verilator'a,
derlenen dosyalardan önce verilir; `verify` onu kopyalamaz. Kaynağı
olmayan örneklenmiş extern ve aynı yere düşecek iki ayrı dosya
(büyük/küçük harf duyarsız) E1012'dir (çıkış 1); `build`/`check` kaynak
istemez, dosya kopyalamaz.

---

## 8. `volt test`

```bash
$ volt test
   Derleniyor 12 test dosyası

running 39 tests
test ui::pass::01_minimal_module ... ok
test ui::pass::02_register_basic ... ok
test ui::fail::01_cdc_violation ... ok
test ui::fail::02_width_mismatch ... FAILED

failures:

---- ui::fail::02_width_mismatch ----
  beklenen: E2001
  alınan:   E2003
  konum:    tests/ui/fail/02_width_mismatch.volt:10

test result: FAILED. 38 passed; 1 failed
```

Çıkış kodu: 5

**Beklenmedik bitiş (ADR-0130).** Testbench her testin sonucunu yazar ve
hiçbir test kalmadıysa 0, biri kaldıysa 1 ile çıkar. Başka her bitiş
(`$fatal`, `$error`, `$stop`, başarısız `assert`, çökme) benzetimin koşuyu
kestiğini gösterir: sonucunu yazmadan kesilen test `FAILED` olur ve
ayrıntısında çıkış kodu ile simülatörün iletileri yazılır; hiç başlamayan
testler `test <ad> ... not run` satırıyla ve özetten önce ayrı bir listeyle
raporlanır, geçti sayılmaz; özet `test result: FAILED. P passed; F failed;
N not run` olur (`; N not run` yalnız N > 0 iken). Çıkış kodu 5'tir.
Olağan koşunun raporu bu kuraldan etkilenmez.

**`$finish` (ADR-0162).** Tasarım bir testin içinde `$finish` çağırırsa
(`extern` gövdesi ya da `initial` blok) testbench testi o adımda
durdurur: testin kalan adımları koşmaz, test `FAILED` olur ve
ayrıntısında `$finish`'in yeri (extern'in adı, kullanıcının dosyası ve
satırı) ile simülatörün iletileri yazılır. Sonraki testler kendi
bağlamlarıyla koşar; koşu olağan biter ve 5 ile çıkar. `volt run` bu
kuraldan etkilenmez.

**Bulunamayan `$readmem` dosyası (ADR-0164).** Simülatör bir testin
içinde `$readmemh` ya da `$readmemb`'in dosyasını bulamadığını yazarsa
(Verilator: `%Warning: <dosya>:0: $readmem file not found`) test
`FAILED` olur: bellek dosyanın değerleri yerine boş kaldı. Ayrıntısında
dosyanın adı, onu okuyan extern ile kullanıcının dosyası ve satırı
(dosya adı gövdede tırnak içinde yazılıysa) ve simülatörün satırı
yazılır; testin kendi onay hatası ardından gelir. Sonraki testler koşar;
koşu olağan biter ve 5 ile çıkar. `volt run` bu kuraldan etkilenmez.

**Test dosyası keşfi (ADR-0089):** argümansız `volt test`, çalışma
dizininden yukarı ilk `Volt.toml`'u (ADR-0061) bulur ve proje kökünden
ÖZYİNELEMELİ olarak `*_test.volt` arar — alt dizinden çalıştırmak da
bütün projeyi koşar. Atlananlar: `.` ile başlayan dizinler, `build/` ve
`target/` (her düzeyde), kendi `Volt.toml`'u olan alt dizin (iç içe
proje), kökteki `.gitignore`'un düz dizin girdileri (joker ve `!`
satırları yok sayılır). `Volt.toml` `[test] paths = ["tests", "rtl"]`
taramayı bu dizinlere (kökten göreli) daraltır; her girdi var olmalı,
dosyaysa adı `_test.volt` ile bitmeli, değilse `volt test` ve argümansız
`volt check` çıkış 4 ile durur ve ileti girdiyi Volt.toml'da gösterir
(ADR-0161). Proje yoksa yalnız
çalışma dizini (özyinelemesiz). Kardeş kuralı her dizinde aynı:
`X_test.volt` AYNI dizindeki `X.volt`'u görür; başka dizindeki tasarım
`use` ile gelir. Aynı adlı iki alt dizin testi ayrı çıktı dizinine
yazılır: `build/sim/<göreli yol>/<ad>_test/`.

**Hiç test koşmazsa (ADR-0160).** Test dosyası bulunamadıysa, bulunan
dosyalarda test bloğu yoksa ya da ad süzgeci hiçbir testin adında
geçmiyorsa `volt test` başarı demez: `running 0 tests` satırından sonra
nedeni söyleyen hata gelir ve çıkış kodu 2'dir. `--watch` döngüsü
durmaz.

```
$ volt test
running 0 tests
error: no test ran: no *_test.volt file was found in this project
 = reason: a test run that runs no test checks nothing, so it does not pass
 = help: write the tests in a file whose name ends in _test.volt, for example counter_test.volt next to counter.volt
```

Öteki biçimler: `no test ran: 2 *_test.volt files in this project, none
with a test block`, `no test ran: tests/m_test.volt has no test block`
(dosya verildiyse), `no test matches 'uart' (3 tests in this project)`
(ad süzgeci). Projesiz keşifte yer `in this folder`, `[test] paths`
varsa `in tests (the [test] paths of Volt.toml)` olur.

```
SEÇENEKLER:
    --filter=<desen>   Sadece eşleşen testler
    --update-snapshots Snapshot güncelle (dikkatli!)
    --nocapture        Test çıktısını göster
    --no-contracts     Kontrat izleyicilerini kapat (ADR-0064)
    --waves            Her testin dalga formunu kaydet (ADR-0095)
    --no-waves         Dalga formu kaydetme (--waves ile birlikte: 2)
    --watch            Proje dosyası değişince yeniden koş (Ctrl-C: 130)
```

### Dalga formu (ADR-0095)

Varsayılan: testler izsiz koşar; bir grupta test düşerse YALNIZ düşen
testler `--trace` ile ayrı bir yürütülebilirde bir kez daha koşar
(simülasyon deterministiktir; geçen koşunun ek maliyeti yoktur). Kayıt
`build/sim/<test dosyası>/waves/<Modül>-<test>.vcd`; yanına GTKWave oturumu
(`.gtkw`: sınanan modülün portları + ADR-0092 enum/Trit çevirileri).
Düşen testin bloğu açma satırıyla biter (ana makine yolu, Docker'da da):

```
---- counts_while_enabled ----
  assert_eq failed at counter_test.volt:13
    left:  3
    right: 4
  Waveform gtkwave build/sim/counter_test/waves/Counter-counts_while_enabled.vcd build/sim/counter_test/waves/Counter-counts_while_enabled.gtkw
```

Yeniden koşudan önce stderr'e `Recording waveform of N failed test(s) of
<Modül>` basılır. Geçen testlerde çıktı değişmez. `--waves` ilk koşuda her
testi izler (grup başına `Waveforms N test(s) of <Modül> in <dizin>`);
`--no-waves` hiçbir şey kaydetmez. Yeniden koşuda test geçerse ya da iz
derlemesi düşerse uyarı basılır, test sonucu ve çıkış kodu değişmez.

### İzleme — `--watch` (ADR-0095)

Proje kökünden (Volt.toml; yoksa çalışma dizini, özyinelemesiz) gizli
olmayan bütün dosyalar izlenir: `.volt`, test veri dosyaları, `Volt.toml`.
Keşfin atlama kuralları geçerlidir; `--target-dir` proje içindeyse o da
izlenmez. Değişiklik 300 ms yoklamayla bulunur; küme 250 ms sabit kalınca
tek koşu başlar (art arda kayıtlar birleşir). Her koşu stderr'de ayırıcı +
UTC saatle başlar ve özetle biter:

```
── volt test --watch · run 2 · 18:41:19 UTC ────────────────
...
     Watched tests passed in 4.4s; waiting for changes in 4 file(s) (Ctrl-C to stop)
```

Ctrl-C: `Stopped watching`, çıkış 130. Docker'da (§8b) bu kipte
konteynerler `volt-watch-<pid>-<sıra>` adını taşır ve her koşu sonunda ve
kesmede `docker rm -f` ile süpürülür — geride konteyner kalmaz.

### Kontratlar simülasyonda (ADR-0064)

Tasarımın kontratları (`invariant`, `assert`, `ensures`, `requires`,
`assume`, `cover`; `Handshake<T>`, `@mmio` ve stdlib primitiflerinin
otomatik kontratları, alt modül örnekleri dahil) varsayılan olarak her
saat kenarında, reset dışında denetlenir. `prev(x)` reset sonrası ilk
döngüde 0'dır (formal ile aynı, ADR-0040). İlk ihlal testi o döngüde
düşürür; sonraki testler koşmaya devam eder:

```
---- counts_past_limit ----
  contract violated: invariant (uart_tx.volt:18)
    invariant: !busy -> tx == true
  at cycle 47
  in instance: dut.tx_unit
  loop: i = 3
```

`requires`/`assume` ihlali de testi düşürür ama ayrı sınıflanır:
`assumption violated by test stimulus: assume (<dosya>:<satır>)` + not
(uyarıcıyı düzelt, tasarımı değil). `cover` hata değildir; test
sonunda kimlik başına toplam basılır, hiç tetiklenmeyen `NEVER HIT`
olarak listelenir ve çıkış kodunu etkilemez:

```
cover summary:
  UartTx.cov_0 (uart_tx.volt:24)  hit 12 times
  UartTx.cov_1 (uart_tx.volt:25)  NEVER HIT
```

Alt örneğin `requires`/`assume`'u uyarıcıya değil onu süren üst
modüle yüklenir: `contract violated`. İfadesi SystemVerilog'a inemeyen
kontrat (E0003) testi derlenemez kılmaz: **W5001** ile atlanır, diğer
kontratlar izlenir.

`--no-contracts` ile izleyici üretilmez; üretilen SV ve testbench
kontratsız çıktının aynısıdır. `volt build` ve `volt verify` çıktıları
bu özellikten etkilenmez.

---

## 8a. `volt verify` — paralel formal doğrulama (ADR-0055)

> ADR-0055 (uygulandı). Ana dosyadan erişilebilen (ADR-0042 Ek; §5)
> kontratlı her modül bir SymbiYosys GÖREVİDİR: tek `build/formal/<iş>.sby` dosyası `[tasks]` bölümüyle
> üretilir (`<iş>` = girdi dosyasının kök adı), tek `sby -j N -f <iş>.sby`
> süreci görevleri kendi görev döngüsünde paralel koşturur. Paralellik
> birimi MODÜLDÜR, kontrat değil: bir modülün tüm kontratları tek BMC
> koşusunda birlikte denetlenir (gerekçe ve ölçüm ADR-0055).

```bash
$ volt verify -j 8 examples/soc/top.volt
   Verifying examples/soc/top.volt
     [1/8] UartTx (7 properties) ... ok (0.40s)
     [2/8] BusDecoder (24 properties) ... ok (0.78s)
     ...
     [8/8] SocTop (19 properties) ... ok (10.87s)
    Finished 12.25s
      Result 137 properties verified in 12.3s (8 jobs; bmc, depth 12)
```

```
SEÇENEKLER:
    -j, --jobs=<N|auto>  Paralel sby işi (varsayılan auto = CPU sayısı; 1 = sıralı)
        --fail-fast      İlk karşı örnekte dur (varsayılan: her görev tamamlanır)
        --mode=<m>       bmc | prove | cover           (varsayılan: bmc)
        --depth=<N>      Arama derinliği               (varsayılan: 20)
        --engine=<e>     boolector | bitwuzla | yices | z3
                                                       (varsayılan: boolector; ADR-0082)
        --timeout=<sn>   Görev başına süre sınırı      (varsayılan: yok; ADR-0075)
```

Çıktı dizini (`--target-dir`, §4):

```
build/formal/
├── <iş>.sv               tüm birimin SV'si (SVA gömülü, tek dosya)
├── <iş>.sby              [tasks] = kontratlı modüller, kaynak sırasında
├── <iş>_<görev>/         sby çalışma dizini (görev = küçük harf modül adı)
├── <görev>_cex.vcd       karşı örnek izi (yalnız FAIL'de; koşudan önce silinir, ADR-0165)
├── <görev>_induct.vcd    tümevarım izi (yalnız prove UNKNOWN'da, ADR-0075; koşudan önce silinir)
├── extern_<ad>.sv        extern gövdeleri (`@source`, ADR-0076; [script]'te önce okunur)
├── <yol>                 extern başlıkları ve veri dosyaları (`@source`, ADR-0164; [files]'ta, okunmaz)
└── .volt-extern-files    önceki koşunun yerleştirdiği başlık ve veri dosyaları (sonraki koşu siler)
```

Tek görevi elle yinelemek: `sby -f <iş>.sby <görev>` (`build/formal/` içinde).

Koşulacak her görevin önceki koşudan kalan `<görev>_cex.vcd`'si ve
`<görev>_induct.vcd`'si, Volt'un bunlar için yazdığı GTKWave oturumuyla
(ADR-0092) birlikte sby başlamadan silinir (ADR-0165, #108): klasördeki
iz her zaman bu koşunundur. Kullanıcının kendi `.gtkw` dosyası kalır;
bu koşuda görevi olmayan modülün izi silinmez.

**Motor (ADR-0082):** `.sby`'nin `[engines]` bölümü tek satırdır:
`smtbmc <çözücü>`. Varsayılan boolector (ölçüm: z3'ün 2-4 katı hızlı ve
apt / hdlc/formal / OSS CAD Suite'in hepsinde var). Seçilen çözücü sby'nin
çalıştığı yerde kurulu değilse görev araç hatasıdır (çıkış 3) ve volt
çözücüyü adlandırır: `= reason: the SMT solver '<ad>' is not installed
where sby runs` + `--engine` önerisi. Çok motorlu sby portföyü (birden çok
`smtbmc` satırı) KULLANILMAZ: sby'nin iş sunucusu `-j` < görev×motor
iken askıda kalır (ADR-0082 ölçümü).

### İlerleme ve determinizm

- İlerleme satırları `[ k/N] <Modül> (<n> properties) ... ok|FAIL|unknown|timeout|error (<süre>)`
  TAMAMLANMA sırasında akar; `k` tamamlanan görev sayısıdır. `-j 1` ile
  sıra kaynak sırasına eşittir.
- RAPOR her zaman KAYNAK SIRASINDADIR: E5001 tanıları, `Failures:`
  listesi, JSON `modules`/`properties`. Tamamlanma sırası raporu
  değiştirmez; aynı girdi → aynı rapor (yalnız süre alanları değişir).
  `-j 1` ve `-j N` aynı sonucu verir (testle doğrulanır).

### Hata durumu

- Bir modülün karşı örneği DİĞER görevleri durdurmaz; tüm başarısızlıklar
  sonda kaynak sırasında listelenir; çıkış kodu 6.
- `--fail-fast`: ilk `DONE (FAIL)` satırında sby süreci sonlandırılır,
  bitmemiş görevler `skipped` olur; çıkış kodu 6.
- sby'nin beş görev durumu ayrı raporlanır (ADR-0075):

  | sby durumu | Anlam | Rapor | Çıkış |
  |---|---|---|---|
  | `PASS` | tüm kontratlar doğrulandı | `ok` | 0 |
  | `FAIL` | karşı örnek | E5001 + `<görev>_cex.vcd` | 6 |
  | `UNKNOWN` | prove: temel durum geçti, tümevarım adımı başarısız (kontrat tümevarımsal değil) | E5002 + `<görev>_induct.vcd`; yardım "try a larger --depth, or add an invariant that makes the property inductive" | 7 |
  | `TIMEOUT` | `--timeout` doldu, sonuç yok | "timed out" iletisi | 8 |
  | `ERROR` ya da `DONE` yok | aracın kendisi başarısız | "tool error" + Yosys'in `ERROR:` satırları + `sby -f <iş>.sby <görev>` ipucu | 3 |

  Birden çok durum varsa çıkış kodu önceliği 6 > 3 > 8 > 7.
- Araç hatası (ADR-0165, #572): görev günlüğünün `ERROR:` satırları,
  sby'nin `SBY hh:mm:ss [görev] <adım>: ` öneki atılarak, ilk görüldükleri
  sırada ve tekrarsız `tool error` başlığının altında `    yosys: `
  önekiyle yazılır; en çok beşi, kalanı `... N more error line(s) in
  '<logfile.txt>'`. Satırın başındaki `extern_<ad>.sv` kopya adı
  kullanıcının dosyasına çevrilir ve extern adlandırılır (`rtl/ext.sv:2:
  ERROR: ... (extern Ext)`); eşlenemeyen satır olduğu gibi kalır. Bütün
  görevler araç hatasıyla bittiyse özet `Result: no property was checked
  (tool error)` der; bir bölümü bittiyse denetlenmeyen sayı eklenir
  (`Result 1 of 2 properties verified, 1 not checked (tool error)`,
  `Result 1 of 4 properties failed, 1 not checked (tool error)`).
- `-j 0` ya da sayı/`auto` dışı değer kullanım hatasıdır (çıkış 2).

### Başlangıç durumu (ADR-0086, ADR-0163, ADR-0166, ADR-0169)

Formal düzenek tek saat portlu her kontratlı modülde saatin alanının
reset koşulunu başlangıçta varsayar (`initial assume (<reset koşulu>)`); ham reset
portuyla beslenen alanda bu koşul bırakma zincirinin çıkışıdır
(sv-mapping.md §7.1). Bir ham reset portu bir örneğin bağlamasında
okunuyorsa (extern ya da Volt modülü; örnek portu senkronizörsüz alır),
düzenek o portu beslediği her saatin ilk kenarına dek portun kendi
polaritesiyle basılı varsayar:

```systemverilog
    logic volt_reset_hold_clk;
    initial volt_reset_hold_clk = 1'b1;
    always @(posedge clk) volt_reset_hold_clk <= 1'b0;
    always @* if (volt_reset_hold_clk) assume (rst);
```

Birden çok saat besleyen ham port için her saatin bir bayrağı vardır ve
varsayım herhangi biri birken sürer. Yalnız register'ları besleyen ham
port bu varsayımı almaz. Bu kural yalnız `volt verify`'ın düzeneği
içindir; `--sva inline|separate` çıktısı onu taşımaz.

İki ya da daha çok saat portu olan modülün görevi `multiclock on` ile
koşar: saatler serbest girdidir, 0. adım bir kenar değildir ve senkron
reset ancak bir kenarda etkilidir. Böyle bir modülde yukarıdaki
`initial assume` yazılmaz (çift saatli primitiflerin 0. adım
varsayımları kalır). Düzenek reset'li her saate bir tutma bayrağı verir
(başta 1, o saatin ilk flop kenarında 0) ve her saatin alan reset koşulunu
bayraklardan biri 1 iken basılı varsayar. Bütün saatler ilk kenarını
görene dek her reset basılıdır; bir saatte örneklenen kontrat, başka
saatin register'ını reset'ten ulaşılamayan bir değerle okumaz:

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

Ham portla beslenen alanda koşul yine zincirin çıkışıdır; bir örneğe
giden ham port aynı bayrakları kullanır. Aynı koşulu paylaşan saatler
için varsayım bir kez yazılır; `reset = none` alanın bayrağı yoktur.
Çift saatli yerleşik primitiflerin "iz ortasında reset yok" varsayımı
(`always @(<kenar> <saat>) assume (!<reset>)`) bütün bayraklar 0
olunca başlar. Kontratları yalnız yerleşik primitiflerden gelen modül de
aynı düzeneği alır. Tek saatli modülün düzeneği, aşağıdaki primitif
varsayımı dışında, değişmez.

Çift saatli yerleşik primitifin iki saat portu aynı saate bağlıysa
modülün tek saat portu vardır ve görev `multiclock off` ile koşar: her
adım bir kenardır. Primitifin "iz ortasında reset yok" varsayımı o
saatin tutma bayrağıyla kapılıdır; bayrak yalnız 0. adımda 1'dir, bu
yüzden varsayım 0. adımın `initial assume`'uyla çelişmez; 1. adımdan
başlayarak hiçbir kenarda reset basılı değildir:

```systemverilog
    // formal: no reset after the first edge of 'clk'
    logic volt_reset_hold_clk;
    initial volt_reset_hold_clk = 1'b1;
    always @(posedge clk) volt_reset_hold_clk <= 1'b0;
    always @(posedge clk) if (!(volt_reset_hold_clk)) assume (!(rst)); // formal: no mid-trace reset
```

Ham portla beslenen alanda koşul zincirin çıkışıdır
(`rst_sync_clk_stage1`); bir örneğe giden ham port aynı bayrağı
kullanır. Bu varsayım `--sva inline|separate` çıktısında yoktur.

### Cover kipinde otomatik cover'lar (ADR-0086)

`--mode cover`'da sby'nin bütün "Unreached cover" satırları okunur.
Ulaşılmayan KULLANICI cover'ı E5001'dir; karşı örnek değildir ve öyle
yazılmaz (ADR-0165, #107): ileti `cover not reached`, etiket `not
reached within depth N`, `Failures:` satırı `<Modül>.<ad>  E5001 cover
not reached within depth N`; iz yazılmaz, çıkış 6. Cover kipinde bozulan
bir `assert`/`invariant` "contract violated" kalır. Ulaşılmayan OTOMATİK cover
(ADR-0066) yalnız derleyici onun resetten hiçbir yoldan ulaşılamadığını
kanıtladıysa (FSM durum grafiği) E5001'dir — tanıya "structurally
unreachable" notu eklenir. Diğerleri başarısızlık değil, nottur:

```
        Note VgaTiming.cov_3: auto cover 'h_cnt_r == H_TOTAL - 1' (wrap check on h_cnt_r) needs --depth 802 or more; unreachable at depth 12 by construction, not a design error
        Note UartTx.cov_5: auto cover '...' (...) not reached within depth 12; not proven unreachable, so not an error (ADR-0086) — try a deeper run or 'volt test'
      Result 10 of 12 properties verified, 2 auto cover(s) not reached at this depth in 1.1s (1 job; cover, depth 12)
```

Yalnız not varsa görev `ok`, çıkış 0; `--fail-fast` ve ilerleme satırı
düzeltilmiş sonucu görür.

Cover kipinde sby durmaz, her cover'ın sonucunu bildirir (ADR-0170,
#611). Bu ayrımdan sonra ulaşılmayan her cover (kullanıcı cover'ı ya da
yapısal olarak ölü otomatik cover) kendi E5001'ini ve kendi `Failures:`
satırını alır, üretilen SV'deki sırasıyla; bir modülde birden çok
ulaşılmayan cover birden çok tanıdır. Özetin `Result F of N properties
failed` satırında F başarısız ÖZELLİK sayısıdır: karşı örnekli görev bir,
ulaşılmayan her cover bir. `--depth` önerisi yapısal alt sınırdır (sayaç:
sınır − başlangıç; + koşum ofseti 3; kontratın saatinin ham reset'i
basılı tutuluyorsa + bırakma zincirinin 2 aşaması).

### Yosys'in port boyutlandırma uyarısı (ADR-0165, #573)

Görev günlüğünde Yosys'in `Warning: Resizing cell port` satırı varsa
(bir `extern` bildirimi ile SystemVerilog modülü bir porta farklı
genişlik verir), görevin sonucu ne olursa olsun stderr'e yazılır;
kodsuzdur, çıkış kodunu değiştirmez, aynı satır bir kez yazılır:

```
warning: Yosys resized a port of an instance in module 'Top': the SystemVerilog module and its extern declaration give the port different widths
    yosys: Warning: Resizing cell port Top.e.y from 8 bits to 4 bits.
  = note: the proof uses the IEEE 1800 connection (an input is truncated, an output is zero-extended); volt test rejects the same mismatch
  = help: make the port widths of the extern declaration match the SystemVerilog module
```

### JSON (`--format=json`)

Zarfın `success`'i sürecin çıkış kodu 0 iken `true`, başka her kodda
`false`'tur (ADR-0165): araç hatası (3) ve zaman aşımı (8) tanı
üretmese de başarı değildir.

§5 zarfına `verify` nesnesi eklenir:

```json
"verify": {
  "mode": "bmc", "depth": 12, "engine": "boolector", "jobs": 8, "fail_fast": false,
  "modules": [
    { "module": "SocTop", "task": "soctop", "status": "pass",
      "properties": 19, "duration_ms": 11614 }
  ],
  "properties": [
    { "module": "SocTop", "name": "inv_0", "keyword": "invariant",
      "status": "pass", "duration_ms": 11614 }
  ]
}
```

- `modules[].status`: `pass | fail | unknown | timeout | error | skipped`
  (`unknown`/`timeout` ADR-0075).
- `properties[].status`: `pass | fail | unknown | unproven | timeout |
  error | skipped | needs-depth | not-reached`; `unproven` = aynı modülde
  başka bir kontrat ihlal edildi ya da tümevarımsal çıkmadı, bu kontrat
  kanıtlanmış sayılmaz; cover kipinde sby her cover'ı bildirir: aynı
  görevde ulaşılan cover `pass`, ulaşılmayan cover `fail`'dir, `unproven`
  yalnız sby'nin sonuç bildirmediği kontrattır (ADR-0170); `unknown` = tümevarım izinde bozulan kontrat
  (E5002); `needs-depth` (+ `min_depth`) / `not-reached` = cover kipinde
  ulaşılmayan, ölü olduğu kanıtlanmamış otomatik cover (ADR-0086).
- `duration_ms`: kontratın ait olduğu GÖREVİN süresi (modülün kontratları
  tek koşuda birlikte kanıtlanır); `skipped` ve `DONE` basmayan `error`
  görevlerde `null`.

---

## 8b. Docker köprüsü — `test`, `run`, `verify` (ADR-0094)

Verilator (`test`, `run`) ya da sby (`verify`) yerelde bulunamazsa (§10
araması) ve Docker daemon'u çalışıyorsa araç sabitlenmiş imajda koşar.
Yerel araç bulunduğunda hiçbir şey değişmez: çıktı bayt bayt aynıdır.

| Komut | İmaj (özetiyle sabit) | İçerik | İndirme |
|---|---|---|---|
| test, run | `verilator/verilator:v5.054` | Verilator 5.054, g++ 13.3, make | ~250 MB |
| verify | `hdlc/formal:all` | Yosys 0.66, SBY 0.69, boolector, yices, z3 (bitwuzla yok) | ~404 MB |

**Tek satırlık bilgi (stderr, sessiz geçiş yok):**

```
note: Verilator not found locally; running it in Docker (verilator/verilator:v5.054)
note: SymbiYosys not found locally; running it in Docker (hdlc/formal:all)
note: VOLT_TOOL_BACKEND=docker; running Verilator in Docker (verilator/verilator:v5.054)
```

Komut başına bir kez basılır (`volt test`'in bütün grupları için bir).
İmaj yerelde yoksa önce boyut, sonra süre:

```
note: downloading verilator/verilator:v5.054 (~250 MB, first use only; this can take several minutes)
note: downloaded verilator/verilator:v5.054 in 8m 37s
```

**Seçim** — `VOLT_TOOL_BACKEND`:

| Değer | Davranış |
|---|---|
| `auto` (varsayılan, boş) | yerel araç, yoksa Docker |
| `local` | yalnız yerel araç; Docker hiç çağrılmaz |
| `docker` | yerel araç kurulu olsa da Docker |
| başka | kullanım hatası, çıkış 2 |

**Ne konteynerde koşar:** yalnız araç — Verilator derlemesi ve üretilen
simülasyon (`test`/`run`, grup başına iki kısa konteyner, sırayla), `sby -j
N` (`verify`, TEK konteyner, işler onun içinde). Derleme, testbench/SV/sby
dosyalarının yazımı, sonuçların yorumu ve GTKWave oturumu ana makinededir.
Aynı anda en fazla bir konteyner çalışır. `--fail-fast` sby'yi keserken
konteyneri de durdurur (`docker rm -f`); `volt test --watch`'ta Ctrl-C
koşan konteyneri kaldırır (§8, ADR-0095). Konteyner ağsızdır
(`--network none`).

**Yollar:** konteynere yalnız aracın çalışma dizini bağlanır (`build/sim/
<ad>/` ya da `build/formal/`; `run --vcd` için VCD'nin dizini de). Unix'te
konteyner yolu ana makine yoluyla aynıdır; Windows'ta `C:\x\y` →
`/volt/c/x/y`. Tanılarda, araç günlüğü satırlarında, `Waveform` satırında,
karşı örnek ve oturum dosyalarında görünen her yol ana makine yoludur;
konteyner yolu kullanıcıya sızmaz. Yeniden koşturma ipucu Docker'da
günlük dosyasını gösterir (`build/sim/<ad>/verilator.log`,
`build/formal/<iş>_<görev>/logfile.txt`; sby'nin bu günlükleri de ana
makine yoluna çevrilir).

**Sahiplik:** Linux'ta konteyner, Volt'un oluşturduğu çıktı dizininin
sahibiyle (`--user uid:gid`) koşar; üretilen dosyalar kök'e değil
kullanıcıya aittir. Windows/macOS Docker Desktop bağlı dosyaları zaten
kullanıcıya yazar.

**Hatalar** (hepsi çıkış 3):

| Durum | İleti |
|---|---|
| docker yok (`auto`) | eski "Verilator/SymbiYosys not found" kurulum yardımı (Windows satırı Docker Desktop'ı önerir) |
| docker yok (`docker`) | `error: VOLT_TOOL_BACKEND=docker, but docker was not found` |
| daemon kapalı / yanıtsız (10 sn) | `error: Verilator not found locally, and Docker is installed but its daemon is not running` + "start Docker Desktop" |
| imaj indirilemedi | `error: could not download the Docker image <ad>` + Docker'ın son satırı + `docker pull <başvuru>` |
| bellek yetmedi (137) | `error: the Docker container ran out of memory (exit code 137)` + Docker Desktop bellek ayarı / `-j` |
| konteyner başlamadı (125) | `error: docker could not start the container (exit code 125; ...)` |

---

## 9. `volt explain`

UX Anayasası'nın "= daha fazla" satırının hedefi:

```bash
$ volt explain E3001
```

```
E3001: Saat Alanı Geçişi (CDC) İhlali

İki farklı saat alanındaki sinyaller doğrudan bağlanamaz.

NEDEN SORUN

Hedef flip-flop, kaynak sinyali kurulum (setup) veya tutma
(hold) penceresi içinde yakalarsa metastabil duruma girer.
Çıkış bir süre kararsız kalır ve sonra rastgele 0 veya 1'e
yerleşir.

Bu hata Verilog'da sessizce derlenir ve genellikle silisyumda
ortaya çıkar — hata ayıklaması en pahalı noktada.

ÖRNEK

  domain Fast { clock = posedge }
  domain Slow { clock = posedge }

  module Bad {
      in  data   : u8 @Fast
      out result : u8 @Slow

      result = data          // ✗ E3001
  }

ÇÖZÜM

  result = sync(data, slow_clk)    // ✓ iki flip-flop

ÇOK BİTLİ VERİ

sync() her biti bağımsız senkronize eder. 8-bit veri için
bitler farklı saat kenarlarında yakalanabilir:

  0b11111111 → 0b11110000 (geçersiz ara değer)

Çok bitli veri için:
  - Gray kodlama (sayaçlar için)
  - AsyncFifo (veri akışı için)
  - Handshake protokolü (kontrol için)

DAHA FAZLA
  https://volthdl.org/errors/E3001
  https://volthdl.org/guide/cdc
```

---

## 9a. `volt doctor` — kurulum teşhisi (ADR-0084)

Hangi komutun bu makinede çalışacağını ve eksik için ne kurulacağını
söyler. Rapor araç listesi değil yetenek listesidir. Araçlar `volt test`,
`volt verify` ve CI testleriyle AYNI aramayla bulunur (§10).

```
volt doctor [--format human|json] [--strict] [--timeout <sn>]
```

| Yetenek | Komutlar | Zorunlu | İsteğe bağlı |
|---|---|---|---|
| core | build, check, explain | — | — |
| simulation | test, run | Verilator ≥ 5.0, C++ derleyicisi, make | — |
| verify | verify | sby, Yosys, bir çözücü (boolector varsayılan) | bitwuzla, yices, z3 |
| timing | — | — | OpenSTA (`sta`) |
| driver checks | — | — | cc, rustc |
| docker | — | — | docker + çalışan daemon |

Docker köprüsü (ADR-0094, §8b): birincil araç (Verilator, sby) yerelde
yoksa (ya da `VOLT_TOOL_BACKEND=docker`) ve daemon çalışıyorsa yetenek
Docker üzerinden TAMDIR (`✓`, `--strict` 0) ve satır hangi imajla
çalışacağını söyler; imaj henüz yoksa ilk kullanımdaki indirme boyutu
alt satırdadır. `VOLT_TOOL_BACKEND=local` bu yolu kapatır:

```
✓ test, run — via Docker (verilator/verilator:v5.054: Verilator 5.054, g++ 13.3)
    image not downloaded yet: ~250 MB on first use
✓ verify — via Docker (hdlc/formal:all: Yosys 0.66, SBY 0.69, boolector 3.2.4, yices 2.7.0, z3 4.15.0)
    (bitwuzla is not in this image; --engine boolector|yices|z3, ADR-0082)
```

JSON'da her yeteneğe `backend` (`"local"`, `"docker"` ya da eksikse
`null`; köprüsüz yetenekte `null`), `image` (başvuru `ad@sha256:…` ya da
`null`) ve `image_present` (`true`/`false`/`null`) eklenir.

Ek olarak proje bağlamı: `Volt.toml` kökü (ADR-0061 araması) ve WSL'de
`/mnt/<sürücü>` altında çalışma uyarısı.

İnsan çıktısı (stdout, `--lang` izler; Windows, araçsız, Docker açık):

```
volt 0.1.0 (windows-x86_64)

✓ build, check, explain — no external tools needed
✗ test, run — Verilator, C++ compiler, make not found
    install (Windows): use WSL or Docker (no native binaries are distributed)
    see: volt explain simulation-setup
✗ verify — sby, Yosys not found; no SMT solver found (boolector, bitwuzla, yices, z3)
    install (Windows): use WSL or Docker (no native binaries are distributed)
    see: volt explain verify-setup
- timing (optional) — OpenSTA not found; checks generated .sdc files (ADR-0065)
- driver checks (optional) — C compiler not found (found: rustc 1.95.0); compiles drivers from --emit=c,rust (ADR-0053)
✓ docker — 29.7.2, daemon running
- project — no Volt.toml (search stopped at the git root C:\Dev\volthdl); single .volt files still work
```

İşaretler: `✓` tam, `!` çalışır ama eksikle (eski sürüm, varsayılan
çözücü yok → `--engine <ad>` önerisi, daemon kapalı, WSL `/mnt`), `✗`
zorunlu yetenek eksik, `-` isteğe bağlı olan yok. Kurulum satırları
`volt explain simulation-setup`/`verify-setup` konusunun INSTALL
bölümünden, bu işletim sisteminin paragrafıdır (metin kopyalanmaz).

Her sürüm sorgusu paralel ve zaman sınırlıdır (`--timeout`, varsayılan
5 sn, 1–60); süresi dolan araç öldürülür ve `unresponsive` raporlanır.

**Çıkış kodu:** 0 — rapor üretildi (eksik araç yalnız bildirilir; Volt
tek başına build/check/explain yapar). `--strict`: zorunlu yetenek
(simulation, verify) tam değilse 3 (§2; `volt test`/`verify`'ın eksik
araç kodu). İsteğe bağlı yetenekler `--strict`'i etkilemez.

**JSON** (`--format=json`, `schema: "volt-doctor/1"`, metin içermez):

```json
{
  "schema": "volt-doctor/1",
  "volt_version": "0.1.0", "os": "windows", "arch": "x86_64",
  "timeout_secs": 5,
  "required_ok": false,
  "capabilities": [
    {"id": "simulation", "commands": ["test", "run"], "optional": false,
     "status": "missing", "tools": ["verilator", "cxx", "make"],
     "setup_topic": "simulation-setup"}
  ],
  "solver": null,
  "tools": [
    {"name": "verilator", "status": "missing", "path": null,
     "version": null, "min_version": "5.0"}
  ],
  "docker_daemon": {"status": "running", "version": "29.7.2"},
  "project": {"manifest_dir": null, "search_stop": "git_root",
              "stop_dir": "C:\Dev\volthdl", "wsl_mount": false}
}
```

`status`: yetenekte `ok | degraded | missing`; araçta `ok | missing |
unresponsive | broken | too_old`. `search_stop`: `override | git_root |
home | exhausted` (manifest bulunduysa `null`).

---

## 9b. `volt new` / `volt init` — proje başlatma (ADR-0084)

```
volt new <ad> [--template <t>]          <ad>/ dizinini oluşturur
volt init [--template <t>] [--name <ad>] çalışma dizinine yazar (ad: dizin adı)
volt new --list                          şablonları listeler
```

Şablonlar: `minimal` (varsayılan; sayaç + test + kontrat), `cdc` (iki
saat alanı, `sync()`), `fifo` (`SyncFifo` üstünde paket tamponu),
`mmio` (`@mmio` register haritası + sürücü üretimi). Şablonlar ikiliye
gömülüdür (kurulumdan bağımsız) ve her biri CI'da üretilip `check`,
`build`, çıktı doğrulama ağı (ADR-0079), `test` ve `verify`'dan geçer.

Düzen düzdür (ADR-0084; `volt test` artık alt dizinleri de tarar —
ADR-0089 — ama başlangıç projesi düz kalır):

```
<ad>/
  Volt.toml          [package] name = "<ad>", src = ".", top = "<Modül>" (ADR-0095)
  counter.volt       (şablona göre ana dosya)
  counter_test.volt
  README.md
  .gitignore         build/
```

- **Ad:** geçerli Volt tanımlayıcısı (`[A-Za-z_][A-Za-z0-9_]*`, Volt
  anahtar sözcüğü değil), ADR-0078 tablosunda ayrılmış değil (SV, Rust,
  C/C++). Aksi 2; tire için `_` önerilir.
- **Üzerine yazma YOK, `--force` YOK:** `volt new` dizini varsa ve boş
  değilse 2. `volt init`, `Volt.toml` ya da yazılacak bir dosya zaten
  varsa 2 ve çakışan dosyaları listeler; başka dosyaya dokunmaz.
- Çıkış kodları: 0 başarı, 2 ad/şablon/dizin/çakışma, 3 yazma hatası.

İnsan çıktısı (stderr, §11):

```
$ volt new blinky
    Created minimal project 'blinky' in blinky
             Volt.toml, counter.volt, counter_test.volt, README.md, .gitignore
       Next: cd blinky
             volt check
             volt test
```

Proje içindeki komutlar dosya adı almaz (§4a, ADR-0095); README ve
"Next:" satırları argümansız biçimi gösterir.

---

## 10. Ortam Değişkenleri

```
VOLT_LOG=<seviye>       error | warn | info | debug | trace
VOLT_BACKTRACE=1        Panik durumunda yığın izi
VOLT_TARGET_DIR=<yol>   Varsayılan çıktı dizini
VOLT_COLOR=<mod>        --color varsayılanı
NO_COLOR=1              Renk kapalı (standart)
CI=true                 CI modu: renksiz, ilerleme çubuğu yok
VOLT_VERILATOR=<yol|ad> Verilator (test, run, doctor) — PATH'ten önce
VOLT_SBY=<yol|ad>       sby (verify, doctor) — PATH'ten önce
VOLT_DOCKER=<yol|ad>    docker (test, run, verify, doctor) — PATH'ten önce (ADR-0094)
VOLT_TOOL_BACKEND=<k>   auto | local | docker — araç nerede koşar (§8b, ADR-0094)
CC / CXX                C / C++ derleyicisi (doctor)
VOLT_REQUIRE_TOOLS=<l>  Araç bağımlı testlerde listedeki araç yoksa DÜŞ (ADR-0079 §3)
```

Araç keşfi tek kaynaktır (`volt-tools`, ADR-0084 §1): değişken dosya
yolu ya da PATH'teki ad olabilir; bulunamayan yol PATH aramasına düşer;
PATH'te `""`, `.exe`, `.bat`, `.cmd` ekleri denenir.

---

## 11. stdout / stderr Ayrımı

```
stdout:
  Üretilen veri (--emit=json-ast çıktısı)
  Test sonuç özeti
  volt explain metni
  --out=- ile SV çıktısı

stderr:
  Tanılar (hata + uyarı)
  İlerleme mesajları
  "Derleniyor...", "Tamamlandı"

Neden:
  volt build --emit=json-ast x.volt | jq '.items'
  → Tanılar boruyu kirletmiyor
```

---

## 12. İç Hata (Panic) Davranışı

```
thread 'main' panicked at crates/volt-hir/src/ty.rs:142

Volt'ta bir iç hata oluştu. Bu bir derleyici hatasıdır.

Lütfen bildirin: https://github.com/volt-hdl/volt/issues/new

Bilgi:
  volt sürümü: 0.1.0 (a3f2b1c 2026-08-31)
  platform:    x86_64-unknown-linux-gnu
  komut:       volt build design.volt
  girdi:       design.volt (1.2 KB)

Yığın izi için: VOLT_BACKTRACE=1 ile tekrar çalıştırın
```

Çıkış kodu: 101

---

## 13. CI Entegrasyonu

```yaml
# .github/workflows/ci.yml
- name: Volt kontrol
  run: |
    volt check --format=short --deny-warnings

- name: Volt derleme
  run: |
    volt build --release
    verilator --lint-only -Wall build/rtl/*.sv

- name: Volt testleri
  run: |
    volt test --format=json > test-results.json
```

**`--deny-warnings`:** Uyarıları hata sayar, çıkış kodu 1 olur.

---

## 14. Yardım Metni

```
$ volt --help

Volt HDL — saat alanı güvenli donanım tanımlama dili

KULLANIM:
    volt <KOMUT> [SEÇENEKLER]

KOMUTLAR:
    new       Yeni proje oluştur
    init      Mevcut dizinde proje başlat
    doctor    Kurulum teşhisi
    build     Derle ve SystemVerilog üret
    check     Hızlı kontrol (çıktı üretmez)
    run       Derle ve simüle et
    test      Testleri çalıştır
    fmt       Kaynak kodu biçimlendir
    explain   Hata kodunu açıkla

SEÇENEKLER:
    -h, --help          Bu yardımı göster
    -V, --version       Sürüm bilgisi
    -v, --verbose       Ayrıntılı çıktı
    -q, --quiet         Sadece hatalar
        --format=<f>    human | json | short
        --color=<c>     auto | always | never

ÖRNEKLER:
    volt new my_design
    volt build counter.volt
    volt run counter.volt --cycles=50
    volt explain E3001

Daha fazla: https://volthdl.org
```

---

## 15. Uygulama Sırası

```
F0 (2 gün):
  build, check komutları
  Çıkış kodları 0/1/2/3
  --format=human ve --format=json
  --color desteği

F1 (1 gün):
  explain komutu (5 hata kodu ile başla)
  --verbose / --quiet

F4 (2 gün):
  run, test, sim komutları
  Çıkış kodu 5, 6

F5 (2 gün):
  fmt, doc, new
  Tam yardım metinleri
```

---

## 16. Test Vektörleri

```
KOMUT                                  ÇIKIŞ  ÇIKTI
──────────────────────────────────────────────────────────
volt build counter.volt                0      counter.sv
volt build cdc_violation.volt          1      E3001
volt build --bad-flag                  2      kullanım hatası
volt build yok.volt                    3      dosya yok
volt build (Volt.toml bozuk)           4      config hatası
volt test (1 test kaldı)               5      test raporu
volt verify (karşı örnek)              6      counter-example
volt verify -j 0 x.volt                2      kullanım hatası (ADR-0055)
volt check --deny-warnings (uyarı var) 1      uyarı → hata
volt explain E3001                     0      açıklama metni
volt explain E9999                     2      bilinmeyen kod
──────────────────────────────────────────────────────────
volt build --format=json | jq .success  → false
volt build --format=short               → tek satır/tanı
NO_COLOR=1 volt build                   → ANSI kodu yok
```

---

## 17. Ek Hata Kodları (Bütçe, Sürüm, Yapı)

> Taşındı: Bu kodlar önceden `docs/design/Volt-Dil-Spesifikasyonu-v3.md`
> içinde tanımlıydı; bağlayıcı tanım artık burasıdır.

```
E5xxx  Davranışsal Kontratlar
  E5001  Kontrat ihlali — formal doğrulama karşı örnek buldu (çıkış kodu 6)
  E5004  Kontrat ifadesi Bool değil

E6xxx  Bütçe ve Zamanlama
  E6001  Kaynak bütçesi aşıldı
  E6003  @false_path kanıtlanamadı (yol gerçekten var)
  E6004  @multicycle pipeline derinliğiyle uyuşmuyor

E7xxx  Sürüm
  E7001  SemVer ihlali: kırıcı değişiklik ama MAJOR bump yok
  E7002  abi_version değişmeden arayüz değişti

E9xxx  Yapı
  E9001  todo! ile release build yapılamaz
  E9002  Determinizm ihlali
  E9003  Sürücü dosyası ile RTL arasında register haritası ayrışması (ADR-0063, §6a)
  E9004  Volt'un üretmediği register haritası dosyası (ADR-0063, §6a)
```
