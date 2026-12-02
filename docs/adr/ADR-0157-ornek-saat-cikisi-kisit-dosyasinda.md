# ADR-0157: Örnek Saat Çıkışı Ebeveynin Kısıt Dosyasında — Köprüler Periyodunu Alır, `create_clock` Yazılamayan Saat W0022 ile Adlandırılır

> Statü: Uygulandı — 2026-12-01
> İlgili: ADR-0054 (kısıt modeli; saat listesine örnek saat çıkışları girer, `create_clock` almadan), ADR-0065 (§4.2'nin `T_src`'si örnek saatinde alanın periyodudur), ADR-0137 (örnek saatinin alanı K8'in sonucundan okunur; kısıt modeli onu yeniden hesaplamaz), ADR-0150 ("Sınırlar"daki "SDC/XDC'de PLL saati yok" satırının köprü yarısı kapanır; `create_clock` yarısı #494'te kalır), ADR-0153 ("Sınırlar"daki "#514 kapanmaz" satırının köprü yarısı kapanır; a16'nın `osc -> ?` yorumu saati adlandırır), ADR-0159 (Volt modülünün saat çıkışı ebeveynin dosyasında extern'inki gibi bir örnek saat çıkışıdır; modülün kendi dosyasında çıkış saat portu `create_clock` almaz)
> Issue: #514
> Tarih: 2026-12-01
> Etkilenen: `crates/volt-hir/src/constraints/mod.rs` (YENİ: `ClockConstraint::instance`, `InstanceClock`, `ClockConstraint::creates_clock`, W0022'nin örnek saati kolu `instance_clock`; `defined_clocks`, `async_groups`, `missing_frequency_warnings`), `crates/volt-hir/src/constraints/walk.rs` (YENİ: `Collector::bound_clock`, `domain_decl`, `Collector::inst_clocks`; `collect_module`, `user_instance`, `builtin_bridge`), `crates/volt-hir/src/lib.rs`, `crates/volt-sdc-emit/src/render.rs` (`clocks_section`, `groups_section`, `crossing_rule`), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (W0022), `crates/volt-driver/tests/instance_clock_constraints_tests.rs` (YENİ), `crates/volt-hir/tests/constraints_tests.rs`, `crates/volt-sdc-emit/tests/render_tests.rs`, `crates/volt-driver/tests/seeded_bug_tests.rs` (bir beklenti, İlke denetimi 3), `tests/real_bugs/514_instance_clock_bridge.volt` (YENİ), `examples/sample_link/clocked_top.volt` (Core 100 MHz, Io 25 MHz; yorum), `examples/README.md`, `book/src/limitations.md`, `CHANGELOG.md`; spec yaması (`cli-contract.md` kısıt kuralları) bakımcıda

## Sorun

Bir `extern` PLL'in saat çıkışı bildirilmiş bir alandaysa ve alanın
frekansı varsa (`out c0 : clock @Core`, `domain Core { frequency =
100.mhz }`), PLL'i örnekleyen modülün `.sdc` ve `.xdc` dosyaları bu saati
bilmiyordu (#514). O saatle çalışan her köprü yorumda `? -> ?` alıyordu ve
`set_false_path`'e düşüyordu; `AsyncFifo`'nun `set_bus_skew`'i kayboluyordu;
tanı yoktu. Aynı tasarımda çocuğun (`Fabric`) kendi dosyası doğruydu:
`create_clock` üç saat, gray işaretçiler `set_max_delay -datapath_only
10.000/40.000` + `set_bus_skew`, `done_r` 10.000.

Kök (PR #523'ün ölçümü): kısıt modeli bir örneğin saat çıkışını saat
saymıyordu.

- `collect_module` modülün saat listesine yalnız saat portlarını koyuyordu.
- `user_instance` çocuğun saat portunu yalnız ebeveynin bir saat portuna
  bağlıysa eşliyordu; `core_clk: pll.core_clk` eşlenmiyordu.
- `builtin_bridge` aynı kuralı kendi kopyasıyla uyguluyordu (yerleşik
  örnek saati zaten E0003).

Alan çıkarımı örnek saat çıkışlarının alanını biliyor
(`DomainResult::instance_clocks`, ADR-0150 Karar 2); RDC onu okuyor
(`rdc::facts::inst_clock_facts`). Kısıt modeli okumuyordu.

Aynı kökten ikinci tetikleyici (a06b): kaynağı bir saat tamponunun
çıkışında olan köprü (`out o : clock @i`, çıkış girişinin alanında). Saat
`osc` ile aynıdır ve `create_clock` alır, ama köprü `? -> cclk` ve
`set_false_path` alıyordu. Known issues'daki #514 satırı bu biçimi
kapsamıyordu.

Karar belgesi üç seçenek ölçtü (OpenSTA, PLL gövdesi yerine kapı düzeyi
taslak). Pin üstünde `create_clock` (A) ve `create_generated_clock` (B)
ebeveyndeki zamanlanmayan uç sayısını 340'tan 35'e indirir ama yeni bir
kısıt biçimi getirir ve #494'ün "ilişkili saat" kararıyla aynı sorudur.
Bakımcı kararı (2026-12-01): v0.1.10'da C, A ve B #494 ile v0.2.0'da.

## Karar

### 1. Saat eşlemesi tek kural (A1)

Bir saat portuna bağlanan değerin ebeveyndeki saati tek fonksiyondadır
(`walk.rs` `Collector::bound_clock`); çocuk modül örneği (`user_instance`)
ve yerleşik köprü (`builtin_bridge`) onu çağırır.

- Değer modülün bir saat portuysa saat o porttur (adıyla eşlenir; aynı
  alanda iki saat portu iki saattir, #79'un biçimi).
- Değer bir örneğin saat çıkışıysa (`p.c0`) alanı
  `DomainResult::instance_clocks`'tan okunur (ADR-0137: K8'in sonucu, ikinci
  hesap yok).
  - Alan modülün bir saat portunun alanıysa saat o porttur
    (`Scope::clock_of`, ADR-0153'ün `sync()` kaynağı için kullandığı kural).
    Saat tamponu (`@i`) ve çıkışına ebeveyn portuyla aynı alan yazılmış
    PLL buraya girer; yeni satır yoktur. a06b bununla kapanır.
  - Değilse saat örnek saatinin kendisidir: ebeveyndeki adı `p.c0` (alt
    örnekte önekle, `fab/p.c0`).

### 2. Örnek saati kısıt modelinde, `create_clock` almadan (C)

Bir çocuk saat portuna bağlanan örnek saati modülün saat listesine girer
(`ClockConstraint::instance`, `InstanceClock`: pin `p/c0`, örneği bildiren
modüldeki adı, modül, bağlandığı ilk çocuk). Alanın frekansı varsa periyodu
bilinir.

- `create_clock` almaz (`ClockConstraint::creates_clock` yanlış): pin
  üstünde saat yazılmaz (A/B, #494).
- Köprülerin periyot araması onu bulur: hücreden çıkan geçişler (register,
  yakalama register'ı, gray işaretçi) ADR-0065 §4.2'nin satırlarını alır
  (`.xdc`: `set_max_delay -datapath_only T` + gray'de `set_bus_skew T`;
  `.sdc`: gray'de `-ignore_clock_latency T`, 1 bitlik `sync()` false path).
- `-from [get_clocks …]` gerektiren köprü (`let` kaynaklı `sync()`) saati
  adlandıramaz; `-datapath_only` bir `-from` ister. `set_false_path` kalır,
  önünde nedenini söyleyen yorum:
  `# source clock 'p.c0' gets no create_clock here (W0022) -- set_false_path instead of set_max_delay`.
- `set_clock_groups`'a girmez (`async_groups` yalnız `create_clock` almış
  saatleri sayar); `clock-groups` stilinde grup bölümü yalnız saat
  portlarını sayar.
- Saat bölümünde bir yorum satırı:
  `# p.c0: domain 'Core', 100000000 Hz -- instance clock output p/c0, no create_clock here (W0022)`;
  frekanssız alanda port biçimindeki yorum
  (`# p.c0: domain 'Core' has no frequency -- no create_clock (W0022)`).
- Örnek saati yeni bir alan sayılır: modülde iki ya da daha çok alan olunca
  hedefli stilin açıklama yorumu (ADR-0065 §4) yazılır.

### 3. W0022 örnek saatini adlandırır

Frekanslı bir örnek saati ebeveynin dosyasında `create_clock` alamadığı
için **W0022** (var olan kod, yeni tetikleyici) onu adıyla söyler, ilk
bağlaması başına bir kez, yalnız `--emit=sdc,xdc` istendiğinde:

```text
warning[W0022]: instance clock 'pll.core_clk' gets no create_clock in the constraint files of 'ClockedTop'
    │         board_clk: osc, core_clk: pll.core_clk, io_clk: pll.io_clk,
    │                                   ^^^^^^^^^^^^ clock of domain 'Core' (100000000 Hz); bridges clocked by it get its period
    = reason: a register without a defined clock is not timed; in the files of 'ClockedTop' the timing tool leaves the paths between registers on 'pll.core_clk' unconstrained
    = help: Volt has no way to do this today: it writes create_clock on ports, not on the pin of an instance. Time the registers on 'pll.core_clk' with the constraint files of 'Fabric', where it is a clock port, or add a create_clock on pin 'pll/core_clk' to a constraint file of your own
```

- ADR-0125: ileti ne olduğunu, neden satırı kuralı, help (c) durumunu
  ("Volt'ta bunun bugün bir yolu yok") ve kullanıcının yapabileceği iki şeyi
  söyler. İkincil etiket alanın frekans bildirimidir. ADR numarası yok.
- Ad örneği bildiren modüldeki addır (`p.c0`): alt örnekte saat hem o
  modülün hem üst modülün dosyasında listelenir, uyarı bir kez ve hangi
  dosyadan gelirse gelsin aynıdır.
- Frekanssız alanlı örnek saati yeni uyarı almaz: bağlandığı çocuk saat
  portunun alanı frekanssızdır ve onun W0022'si (`domain 'Core' has no
  frequency; no create_clock emitted for 'clk'`) bugünkü gibi söyler.
- `volt explain W0022` bu kullanımı bir paragrafla anlatır.

### 4. Testler

- `tests/real_bugs/514_instance_clock_bridge.volt`: sample_link'in küçük
  biçimi (PLL'in iki frekanslı çıkışı, çocukta `AsyncFifo` ve `sync()`).
  `//~ PASS`: real-bug koşucusu `volt check`'in kodlarını okur ve W0022
  yalnız kısıt dosyası istendiğinde verilir (ADR-0054); başlık köprü
  satırlarını ve W0022'yi koruyan testi adlandırır (#511'in biçimi).
- `crates/volt-driver/tests/instance_clock_constraints_tests.rs` (yedi
  test, main'de yedisi düşer): ebeveynin `.xdc`'sindeki köprü satırları
  çocuğun kendi dosyasındaki satırların `fab/` önekli biçimidir; `.sdc`
  gray işaretçileri; `create_clock` yalnız `osc`; W0022'nin iletisi,
  etiketi, nedeni ve help'i; `clock-groups` stili; frekanssız alan (false
  path ve alanın W0022'si); `let` kaynağı; saat tamponu (a06b, `osc ->
  cclk`, 20.000); alt örnekteki PLL.
- `constraints_tests.rs` (model) ve `render_tests.rs` (metin): örnek
  saatinin alanları, `creates_clock`, `defined_clocks`, `async_groups`,
  W0022'nin tekilliği, saat bölümünün yorum satırı, `clock-groups`
  stilinin saat sayımı.

## İlke denetimi

1. **SV değişmez.** Depo taramasında (aşağıda) 911 girdinin hiçbirinin SV'si
   değişmedi; değişiklik `volt-hir`'in kısıt modelinde ve `volt-sdc-emit`'te.
2. **Kısıt dosyaları değişir:** sessiz yanlış düzeltmesi (ADR-0100 §4).
   Frekanslı örnek saatiyle çalışan köprüler `set_false_path` yerine
   ADR-0065 §4.2'nin sınırlarını alır; yorumlar saatleri adlandırır.
   CHANGELOG'da "**Davranış değişikliği.**".
3. **Yeni uyarı gelebilir:** W0022, frekanslı alanlı bir örnek saati bir
   çocuk saat portuna bağlıyken ve kısıt dosyası istendiğinde. Depoda iki
   girdi: `tests/ui/pass/168` (Fast 200 MHz) ve `tests/ui/fail/384`
   (derlemesi başka bir hatayla düşer); `examples/sample_link`'te iki
   (frekans bu PR'da verildi; önce frekanssız alanların iki W0022'si
   vardı, sayı aynı). Depo girdilerinde `volt check`'in çıktısı
   değişmez.
   **Yeni E0017 gelebilir:** çocuğun `@timing(clk = F)` / `@timing(clk >=
   F)` gereksinimi ADR-0054'e göre üst modülün saatine karşı denetlenir.
   Bir saat tamponu çıkışı ya da bir saat portunun alanında bildirilmiş
   bir örnek saati artık o porta eşlendiği için (Karar 1) gereksinim o
   portun frekansıyla karşılaştırılır; çocuğu doğrudan o porta bağlamakla
   aynı sonuç. Önce eşleme yoktu ve denetim atlanıyordu. Depo taramasında
   bu biçim yok; tohumlanmış hata korpusunda bir mutant
   (`cdc.extern-domain-merge | examples/sample_link | ClkWiz: @Core ->
   @Board`: `pll.core_clk` osc'nin 50 MHz'lik alanına geçer, Scaler
   `>= 80 MHz` ister) beklentisi elle `E0017` olarak düzeltildi.
4. **Yeni kısıt biçimi yok:** yazılan komutlar (`set_max_delay
   -datapath_only`, `-ignore_clock_latency`, `set_bus_skew`,
   `set_false_path`) ve hedefler (`get_cells`) var olan biçimlerdir; pin
   üstünde saat (`get_pins` hedefli `create_clock`) ve
   `create_generated_clock` yazılmaz. Yeni tanı kodu, seçenek, JSON alanı
   yok.
5. **Niyet tahmini yok:** örnek saatinin alanı kullanıcının bildirdiği
   alandır (ADR-0150); periyot o alanın `frequency`'sidir.
6. **Metamorfik yeniden yazım:** uygulanmaz.

## Doğrulama

Ölçümler `main` `ef4b8c99` (`volt 0.1.9 (ef4b8c9)`) ve bu dalın debug
ikilileriyle.

- **Karar belgesinin ölçümleri yeniden koşuldu** (a01 sample_link frekanslı
  biçimi, a02–a07, a06b): #532'den sonra kısıt dosyaları ve tanılar
  belgeyle aynı (yalnız sürüm satırı).
- **OpenSTA** (`opensta:pinned` 3.1.0, Yosys 0.66; PLL gövdesi kapı düzeyi
  taslak; XDC'nin OpenSTA yaklaşığında `-datapath_only` düşer, `set_bus_skew`
  sayılır):

  | Durum | Zamanlanmayan uç | `fifo_wgray → s0` | `fifo_rgray → s0` | `done_r → stage0` (XDC) | `set_bus_skew` |
  |---|---|---|---|---|---|
  | ClockedTop, main | 340 | yol yok (false path) | yol yok | yol yok | 0 |
  | ClockedTop, dal | 340 | 9.90 | 39.90 | 9.90 | 2 |
  | Fabric üst modülken (karşılaştırma) | 35 | 9.90 | 39.90 | 9.90 | 2 |
  | a06b (tampon girişini izleyen taslak), main | 2 | `c/sync_r_stage0` INF | | | |
  | a06b, dal | 2 | `c/sync_r_stage0` 19.90 | | | |

  340 uç: PLL saatleriyle çalışan register'lar ebeveynin dosyasında
  zamanlanmaz (o saatin `create_clock`'u yok); 35'i port uçlarıdır (giriş
  ve çıkış gecikmesi yazılmaz). C bunu değiştirmez, W0022 söyler; A/B
  340 → 35 (#494, v0.2.0).
- **Çıktı karşılaştırması** (ADR-0147'nin yöntemi): main ile dalın
  ikilileri 911 girdide (`tests/ui/pass`, `tests/ui/fail`,
  `tests/real_bugs`, `tests/fixtures`, `examples`, `templates`, kitabın
  `volt` blokları; OpenSTA süpürmesinin dosyaları bunların içinde),
  `volt build --emit=sdc,xdc` iki stilde (`targeted`, `clock-groups`).
  905 girdide çıkış kodu, üretilen dosyalar (sürüm satırı dışında) ve
  tanılar aynı; hiçbir girdinin SV'si değişmedi. Farklar:
  - `tests/ui/pass/168`: Top'un dosyalarında yorumlar (`osc -> p.c0`, saat
    satırı, hedefli stil açıklaması) ve bir W0022 (`p.c0`, Fast 200 MHz);
    kısıt komutu değişmez (köprünün kaynağı `osc`).
  - `tests/ui/fail/371`: Top'un dosyalarında yorumlar (frekanssız `p.c0`).
  - `tests/ui/fail/384`: bir W0022 (derlemesi başka bir hatayla düşer).
  - `examples/sample_link/clocked_top.volt`: girdisi değişti (Core 100 MHz,
    Io 25 MHz). `ClockedTop`'un köprüleri `Fabric`'inkilerle aynı;
    `Fabric`, `Ramp`, `FrameTx` dosyaları `core_clk`/`io_clk` için
    `create_clock` aldı; iki frekanssız alan W0022'sinin yerine iki örnek
    saati W0022'si. Frekans verilmeden önce aynı girdide fark yalnız
    yorumlardı (komut satırı değişmedi).
  - Yeni `tests/real_bugs/514`; kitabın bir bloğunun satır numarası
    `limitations.md`'de silinen satır yüzünden kaydı (içerik ve sonuç aynı).

## Sınırlar

- **Ebeveynde örnek saatinin flop'ları zamanlanmaz.** `create_clock` yok;
  OpenSTA'da ClockedTop'ta 340 uç sınırsız kalır. W0022 bunu söyler; çocuğun
  kendi dosyası o saati portunda tanımlar. Pin üstünde saat ya da türetilmiş
  saat #494 ile (v0.2.0). Vivado MMCM çıkışlarını kendisi türetebilir; bu
  ölçülmedi.
- **Örnek saat çıkışının kimliği üç yerde hesaplanır.** Alan çıkarımı
  (`domain/instance.rs` `open_instance_clocks`, `DomainResult::instance_clocks`)
  kaynaktır; kısıt modeli (`bound_clock`) ve RDC (`rdc::facts::inst_clock_facts`)
  onu okur. sv-emit'in çocuk reset denetimi (`volt-sv-emit/src/instance.rs`
  `parent_clock_id`) `p.c0`'ın kimliğini açıklama zincirinden sözdizimsel
  çözer: K8c'nin ikinci kopyası. sv-emit volt-hir'e bağlı değildir
  (ADR-0136); kopya RTL IR'le kalkar (v0.2.0). R6'nın `clock_net`'i `p.c0`'ı
  bilerek ağ olarak tanır (ADR-0150).
- **Üst modülde `let` kaynağı.** Bir `sync()`'in kaynağı ebeveyndeki bir
  `let` ise ve alanı yalnız bir örnek saatinin alanıysa (saat portu yok),
  kaynak saati `Scope::clock_of` bulamaz: köprü yine `set_false_path`, yorum
  `? -> osc` der. Kısıt satırı C ile aynıdır (saat adlandırılamaz); yalnız
  yorum eksiktir.
- **Aynı alan, farklı seviye.** Alt örnekteki bir PLL'in çıkışı üst modülün
  bir saat portunun alanındaysa üst modülün dosyasında ayrı bir saat
  (`mid/p.c0`) olarak listelenir; kısıt satırları aynı periyodu alır.
- **#495:** saat çıkışlı Volt sarmalayıcısı örneklenemez (yanlış E4011);
  iki seviyeli sarmalayıcı biçimi bu ADR'de ölçülmedi. Kural Volt modülü
  örneklerini de kapsar (`instance_clocks` extern ve Volt modülü için aynı).

## Reddedilenler

- **A: pin üstünde `create_clock`** (`create_clock -name pll_core_clk
  -period 10.000 [get_pins {pll/core_clk}]`). OpenSTA'da 340 → 35; ama yeni
  bir hedef biçimi (`get_pins`) ve Vivado'da aracın türettiği saatin üstüne
  yazma riski (ölçülmedi). #494 ile v0.2.0.
- **B: `create_generated_clock`.** İki saati ilişkili ilan eder; Volt'un
  bugünkü modeli (PLL çıkışları ilişkisiz, ADR-0150) ile çelişir, oran tam
  sayı değilse çift gerekir, giriş saati frekanssızsa yazılamaz. #494 ile
  v0.2.0; Vivado'da ölçülmedi.
- **Yalnız köprülere periyot vermek, uyarı vermemek.** Köprüler düzelir ama
  PLL saatli flop'ların ebeveynde zamanlanmadığı yine sessiz kalır: #514'ün
  "tanı yok" yarısı açık kalırdı.
- **Yalnız uyarı (D).** Köprüler `set_false_path` kalırdı; görünürlük,
  düzeltme değil.
