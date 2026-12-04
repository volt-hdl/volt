# ADR-0164: `@source` Dosyaları Araçlara Uzantılarıyla Gider — Başlık ve Veri Dosyası Kendi Adıyla, `.vlt` Yalnız Verilator'a, Bulunamayan `$readmem` Dosyası Testi Düşürür (#568, #569, #571)

> Statü: Uygulandı — 2026-12-04
> İlgili: ADR-0076 (extern kaynakları: `@source` dosyalarının araca verilişi uzantıya göre genişler; `extern_<ad>` adı derlenen dosyalarda ve `.vlt`'de sürer), ADR-0162 (`$finish`'in yolu: bulunamayan `$readmem` dosyası aynı ayrıştırmada testi düşürür, rapor aynı düzende), ADR-0160 (hataya kapalı araçlar: okunmayan dosyayla koşan teste başarı denmez), ADR-0130 (uzlaştırmanın beklediği çıkış kodu testbench'in kendi test sonuçlarından hesaplanır)
> Issue: #568, #569, #571
> Tarih: 2026-12-03
> Etkilenen: `crates/volt-hir/src/extern_source.rs` (`ExternSourceFile`'a `written`, `span`, `kind`, `place`; YENİ: `SourceKind`, `source_kind`, `HEADER_EXTENSIONS`, `DATA_EXTENSIONS`, `placement_conflicts`; `resolve_extern_sources` yeri hesaplar), `crates/volt-driver/src/extern_stage.rs` (`compile_for_tool` çakışmayı E1012 verir; `stage_extern_sources` YENİ `StagedExterns` döndürür; önceki koşunun dosyaları `.volt-extern-files` listesinden silinir), `crates/volt-driver/src/sim/verilator.rs` (`VerilateJob::include_dirs`), `crates/volt-driver/src/sim/test_cmd.rs`, `crates/volt-driver/src/sim/run_cmd.rs`, `crates/volt-driver/src/sim/test_waves.rs`, `crates/volt-driver/src/sim/tb_output.rs` (YENİ: `MissingFile`, `missing_files_of`, `locate_missing_file`; `parse_tb_output`, `reconcile`), `crates/volt-driver/src/sim/report.rs` (YENİ: `missing_file_lines`; `outcome_lines`), `crates/volt-driver/src/verify.rs`, `crates/volt-sv-emit/src/sby.rs` (YENİ: `SbyExterns`; `sby_config_tasks`), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E1012'nin başlığı ve açıklaması), `crates/volt-driver/tests/extern_files_tests.rs` (YENİ), `crates/volt-driver/tests/seeded_bugs/mod.rs` (ADR-0113 derlemi `.vlt`'yi de kopyalar), `crates/volt-driver/tests/seeded_bug_tests.rs` (`EXCLUDED_DESIGNS`: tanınmayan uzantılı iki fikstür), `crates/volt-driver/tests/output_net_tests.rs` (çıktı ağı `@source`'un bütün yollarını okur ve sınıflamayı `volt_hir::source_kind`'dan alır: derlenen dosya kaynak, `.vlt` yalnız Verilator'a, başlıkların dizinleri `-I`), `.github/workflows/ci.yml` (`sweep.py --expect-excluded 9`: `unknown_data` `NET-SKIP`), `tests/fixtures/extern_files/` (YENİ), `tests/real_bugs/568_extern_readmem/` (YENİ), `CHANGELOG.md`, `book/src/cookbook/existing-project.md`; spec `cli-contract.md` §7 ve §8 için yama bakımcıda
> DOKUNULMADI: `docs/spec/`, `volt build` ve `volt check` (dosya kopyalamazlar), testbench üreticisi (`volt-sv-emit/src/sim.rs`)

## Sorun

ADR-0076 `@source`'un bütün dosyalarını aracın çalışma dizinine
`extern_<ad>` adıyla kopyalar ve hepsini kaynak olarak verir. Bu üç
yerde yanlıştır (ölçüm: `main` 0dba07f, Docker'da Verilator 5.054 ve
sby; extern kontratı ölçümünün denemeleri):

1. **Veri dosyası (#568, sessiz yanlış).** Gövde `$readmemh("rom.hex", m)`
   ile bir dosya okur. Dosya `@source`'ta değilse çalışma dizinine
   gelmez; Verilator `%Warning: rom.hex:0: $readmem file not found`
   yazar, belleği 0 bırakır ve test koşar. Onayı boş bellekle tutan test
   `ok` olur, koşu 0 ile çıkar (`probes/min_readmem`). Dosya `@source`'a
   yazılırsa `extern_rom.hex` adıyla kaynak olarak verilir: Verilator
   `%Error: extern_rom.hex:1:1: syntax error`, çıkış 3
   (`sv/d11_readmem_listed`). Doğru bir yol yoktu.
2. **Başlık dosyası (#569).** `` `include "fifo_defs.svh" `` olan gövde
   derlenmez: başlık `@source`'ta değilse kopyalanmaz, `@source`'taysa
   `extern_fifo_defs.svh` adıyla kaynak olarak verilir ve include onu adıyla
   bulamaz (`Cannot find include file`, çıkış 3; `probes/inc1`,
   `fifo/ok`'un include'lu özgün dosyası). `volt verify`'da Yosys aynı
   nedenle `Can't open include file` der.
3. **Verilator yapılandırması (#571).** `.vlt` dosyası `@source`'ta
   olunca `volt test` onu Verilator'a verir ve çalışır; `volt verify` onu
   Yosys'e kaynak olarak verir: `ERROR: Unimplemented compiler directive
   ... verilator_config`, çıkış 3 (`probes/vlt`).

## Karar

Bakımcının kararı (2026-12-03): `@source` dosyaları araçlara uzantılarına
göre gider; yeni sözdizimi, nitelik ya da `Volt.toml` anahtarı yoktur
(onlar v0.2.0'ın işidir). Bu ADR kuralın ayrıntısını yazar.

### 1. Sınıflama: uzantıya göre, tek yerde

`volt_hir::source_kind` (büyük/küçük harf duyarsız):

| Uzantı | Tür | Verilator | Yosys (`volt verify`) |
|---|---|---|---|
| `.sv`, `.v` | derlenen | kaynak | `read_verilog -sv -noassert -noassume` |
| `.svh`, `.vh` | başlık | kopya, kaynak değil | kopya, kaynak değil |
| `.hex`, `.mem`, `.dat`, `.bin`, `.txt` | veri | kopya, kaynak değil | kopya, kaynak değil |
| `.vlt` | Verilator yapılandırması | kaynak (derlenenlerden önce) | verilmez |
| başka her uzantı | derlenen | kaynak | `read_verilog` |

`volt test`, `volt run` ve `volt verify` aynı listeyi okur
(`StagedExterns`): sınıflama, yer ve include dizinleri bir kez hesaplanır
(ADR-0137). `volt build` ve `volt check` dosya kopyalamaz; çıktıları
değişmez.

### 2. Bilinmeyen uzantı derlenir (hataya kapalı)

Seçenekler: (a) derlenir, (b) veri sayılır, (c) E1012 ile reddedilir.
**Karar (a).**

- Yanlış sınıflanan dosya yüksek sesle düşmelidir. Derlenen sayılan bir
  veri dosyası derleyiciyi durdurur (Verilator sözdizimi hatası, Yosys
  hatası; çıkış 3): kullanıcı görür ve dosyanın adını bilinen bir veri
  uzantısına çevirir. Ölçüldü: `unknown_data` fikstürü, `rom.init`.
- Veri sayılan bir kaynak dosyası sessiz kalabilir: tasarımın örneklediği
  bir modülse "modül yok" hatası verir, ama yalnız `bind` ile bağlanan
  bir denetleyici (`.sva`) ya da bir `.vlt` gibi isteğe bağlı bir girdi
  hiç okunmadan test geçer. (b) bu yüzden reddedildi.
- (c) bugün çalışan tasarımları (`.vg`, `.sva`, `.vo` gibi uzantılarla
  verilen kaynaklar) kırar ve yeni bir tanı kuralı ister; (a) bugünkü
  davranışı korur: bu dosyalar zaten kaynak olarak veriliyordu.

### 3. Yer: derlenen dosya ve `.vlt` `extern_<ad>`, başlık ve veri kendi yolunda

- **Derlenen dosya ve `.vlt`** ADR-0076'daki gibi `extern_<ad>` (alınmışsa
  `extern_<k>_<ad>`) adıyla kopyalanır. Önek kalır: çalışma dizini
  üretilen dosyaları da tutar (`<Modül>.sv`, `tb_<Modül>.cpp`,
  `load_<M>.vlt`, `<iş>.sv`, `<iş>.sby`) ve kullanıcının `Top.sv`'si
  üretilen `Top.sv`'nin üzerine yazılmamalıdır. Bu adlar yalnız komut
  satırında ve sby betiğinde geçer; kullanıcının SystemVerilog'u onları
  anmaz.
- **Başlık ve veri dosyası** kendi adıyla, extern'in `@source`'undaki
  bütün dosyaları tutan en derin dizine göre yoluyla kopyalanır:
  `@source("rtl/rom.sv", "rtl/rom.hex")` → `rom.hex`;
  `@source("rtl/rom.sv", "rtl/data/rom.hex")` → `data/rom.hex`. Gövde
  dosyayı bu yolla okur ya da include eder (`$readmemh("data/rom.hex")`,
  `` `include "include/defs.svh" ``); Verilator ve Yosys çalışma
  dizininden çözer. Kök her extern için ayrıdır: iki extern'in dosyaları
  aynı dizine düşebilir, bu yüzden 4. madde.
- Aynı dosya aynı yere bir kez kopyalanır; iki extern aynı başlığı farklı
  yerlerden okuyorsa iki yere kopyalanır.

### 4. Aynı yere düşen iki ayrı dosya E1012'dir

`@source("a/rom.sv", "a/rom.hex")` ve `@source("b/rom.sv", "b/rom.hex")`
olan iki extern ikisi de `rom.hex`'i okur ve iki dosya `rom.hex`'e düşer.
Biri ötekinin yerine geçerse bir extern ötekinin verisiyle koşar: sessiz
yanlış. Bu yüzden iki ayrı dosyanın aynı yere düşmesi (büyük/küçük harf
duyarsız; ya da bir yerin ötekinin dizini olması) **E1012**'dir, çıkış 1,
gövdeyi isteyen komutlarda (`run`, `test`, `verify`; ADR-0076'nın "kullanım"
ailesi). Kod yeni değildir: E1012 "extern kaynağı araca verilemez"in
kodudur (yok, proje dışında, ya da yerine kopyalanamıyor); `volt explain
E1012`'nin başlığı ve metni (en, tr) bu durumu açıkça adlandıracak
biçimde genişledi. İleti iki dosyayı, extern'leri ve yeri adlandırır;
`help:` bir dosyanın adını değiştirmeyi önerir. Makine önerisi yoktur
(hangi dosyanın adının değişeceği kullanıcının seçimidir).

Çakışmadan kaçınmanın yolu, dosyaları `@source`'taki göreli yollarıyla
kopyalamak olurdu (`rtl/rom.hex` → `rtl/rom.hex`; aynı yol yalnız aynı
dosyada çıkar). Bu seçenek ölçüldü ve reddedildi (bkz. Reddedilenler):
Verilator `$readmem`'in dosyasını yalnız çalışma dizinine göre çözer,
gövdenin dizinine bakmaz. Çakışma ise tek çalışma dizininin doğal
sonucudur: iki gövde de `"rom.hex"` okuyorsa iki dosya için tek bir
`rom.hex` vardır; hangisi konursa öteki extern yanlış veriyle koşar.

### 5. Include dizinleri

Kopyalanan dosyaların kök dışındaki her dizini include dizinidir:
Verilator `-I<dizin>`, Yosys `read_verilog -I<dizin>`. Kök için gerek
yoktur: Verilator ve Yosys çalışma dizinine bakar. Böylece
`@source("rtl/masked.sv", "rtl/mask.svh", "rtl/include/offset.svh")`'te
`` `include "offset.svh" `` da bulunur. Kaynak dosyanın kendi dizini
include dizini olarak verilmez: kopyası kökte, `extern_<ad>` adıyla
durur.

### 6. Önceki koşunun kopyaları silinir

`@source`'tan çıkarılan bir veri dosyası önceki koşudan çalışma dizininde
kalırsa simülatör onu bulur: test eski veriyle koşar. Yerleştirme her
koşuda yerleştirdiği dosyaları `.volt-extern-files` listesine yazar ve
sonraki koşu yerleştirmeden önce o dosyaları siler (yalnız listedekileri;
mutlak ya da `..` içeren satır yok sayılır). Hiçbir dosya yerleştirilmezse
liste silinir.

### 7. `volt test`: bulunamayan `$readmem` dosyası testi düşürür

Kural `parse_tb_output`'tadır (ADR-0162'nin `$finish` kuralının yanında):
testin `VOLT-TEST-BEGIN`/`END` arasındaki satırlarında simülatörün
`%Warning: <dosya>:<n>: $readmem file not found` satırı varsa test
geçmez. Verilator `$readmemh` ve `$readmemb` için aynı satırı yazar.
Testbench her test için modeli yeniden kurar; dosyayı `initial`'da okuyan
gövde her testte uyarır ve her test düşer.

Testbench bu testi `ok` bitirir; koşu 0 ile çıkar. ADR-0130'un
uzlaştırması beklenen çıkış kodunu sürücünün sonucundan değil
testbench'in kendi `VOLT-TEST-END ... fail` satırlarından hesaplar; yoksa
koşu "beklenmedik bitiş" sayılırdı.

Rapor (ADR-0125: ne oldu, neden, ne yapabilirsin):

```text
test address_0_reads_zero ... FAILED
  the simulator did not find 'rom.hex', which the design reads with $readmem (extern Rom, rom.sv:3), so the memory it fills stayed empty
    simulator: %Warning: rom.hex:0: $readmem file not found
  reason: the test ran with that memory empty instead of the file's contents, so its result says nothing about the design
  help: list the file in the @source of the extern that reads it; the files of an @source keep their paths below the folder that holds them all, and the simulator looks for the file there
```

Verilator satır vermez (`:0`). Yer, extern'lerin derlenen ve başlık
dosyalarında dosyanın adını tırnak içinde anan ilk `$readmem` satırıdır
(`//` ile başlayan satır sayılmaz), kullanıcının dosyasının yoluyla
(`locate_missing_file`). Ad hesaplanıyorsa (parametre, makro) yer
yazılmaz. Testin kendi onay hatası da ardından yazılır. Tanı kodu yoktur:
ADR-0162'nin `$finish`'i gibi bu bir test sonucudur.

### 8. `volt verify`

sby'nin `[files]`'ı derlenen dosyaları, başlıkları ve veri dosyalarını
alır; dizinli dosya iki girdili biçimle (`data/rom.hex data/rom.hex`)
yolunu korur, böylece Yosys'in çalıştığı `src/` dizininde gövdenin yolu
çözülür. `[script]` yalnız derlenen dosyaları okur, include dizinleri
`-I` ile. `.vlt` sby'ye hiç verilmez. Dosya yoksa Yosys durur (araç
hatası, çıkış 3; hataya kapalı); bu hatanın raporda nasıl gösterileceği
bu ADR'nin kapsamında değildir. Bu ADR dosyanın sby'ye ulaştığını ölçer.

### 9. `volt run`

Aynı yerleştirmeyi kullanır (dosyalar ve include dizinleri gelir); raporu
değişmez.

### 10. Sürüm (ADR-0100)

Sessiz yanlışın düzeltmesi son haneye girer. Önce kabul edilen girdi
reddedilebilir: bulunamayan `$readmem` dosyasıyla geçen test artık
düşer; `@source`'taki `.hex`, `.svh` artık kaynak olarak verilmez (bugün
zaten derlenmiyordu, çıkış 3); aynı yere düşen iki veri dosyası artık
E1012'dir (bugün ikisi de `extern_` önekli ayrı adlarla kaynak olarak
veriliyor ve derlenmiyordu).

## Spec

`docs/spec/cli-contract.md` §7'nin extern paragrafı (kopyaların adı ve
sırası), §7'nin formal dizin ağacı (`extern_<ad>.sv` satırı) ve §8 (test
sonucunun kuralları) bu ADR'yi izlemeli. Yama bakımcıdadır.

## Doğrulama

- Önce kırmızı: `tests/real_bugs/568_extern_readmem/` (`//~ FAILS
  address_0_reads_zero`); `extern_files_tests.rs`'in testleri `main`
  ikilisiyle Docker'da koşturuldu, sonuçlar PR raporunda.
- Birim: `extern_source.rs` (sınıflama, yer, tekrar, çakışma),
  `extern_stage.rs` (türlere göre girdiler, önceki koşunun silinmesi),
  `verilator.rs` (`-I` girdilerden önce), `sby.rs` (başlık ve veri
  kopyalanır, okunmaz), `tb_output.rs` (kural, uzlaştırma, yer),
  `report.rs` (rapor satırları).
- Uçtan uca (`extern_files_tests.rs`, araç işinde `VOLT_REQUIRE_TOOLS`):
  `$readmemh` ve `$readmemb`, alt dizindeki veri dosyası, aynı adlı iki
  dosya, aynı yere düşen iki dosya (E1012), bulunamayan dosya, include'lu
  gövde (`test` ve `verify`), `.vlt` (`test` kullanır, `verify` okumaz),
  bilinmeyen uzantı (derlenen kaynak ve derlenen veri dosyası), `verify`'da
  veri dosyası (kökte ve alt dizinde), `@source`'tan çıkarılan dosya.
- Çıktı karşılaştırması (Docker): `main` (0dba07f) ve dal ikilileriyle
  örnekler, şablonlar, `tests/ui/pass`, `tests/fixtures` ve
  `tests/real_bugs`'taki 128 `volt test`/`volt verify` koşusu: 111'i aynı
  çıktı ve çıkış kodu, 6'sı yalnız paralel formal görevlerinin bitiş
  sırasıyla farklı (sonuç ve çıkış kodu aynı), 11'i farklı ve hepsi
  beklenen yerde: `tests/fixtures/extern_files/` ve
  `tests/real_bugs/568_extern_readmem/`. Var olan `@source`'lu girdiler
  (`tests/ui/pass`'ta 9, `tests/fixtures/extern_source`, `real_bugs/382`,
  `examples/sample_link`) aynı.

## Sınırlar

- **`.vlt`'nin `-file` deseni.** Derlenen dosyanın kopyası `extern_<ad>`
  adını taşır: `lint_off -file "rtl/limit.sv"` eşleşmez,
  `-file "*limit.sv"` eşleşir.
- **Derlenen dosyayı `` `include `` eden gövde.** `.sv` include edilirse
  kendi adıyla bulunmaz (kopyası `extern_<ad>`); dosya `.svh` olarak
  adlandırılmalı.
- **Hesaplanan dosya adı.** `$readmemh(FILE, m)` gibi bir parametre ya da
  makroyla verilen ad için raporda yer yazılmaz; kural yine işler.
- **Verilator'ın C++ girdileri.** `.c`, `.cpp`, `.a`, `.so`, `.o` gibi
  uzantıları Verilator C++ derlemesine verir; bunlar bilinmeyen uzantı
  olarak derlenen sayılır ve Verilator'ın kuralına kalır. Yosys onları
  okuyamaz (çıkış 3).
- **Proje köküne göre yazılmış yol.** Gövde dosyayı kendi dizinine göre
  değil proje köküne göre okuyorsa (`rtl/rom.sv`'de
  `$readmemh("rtl/rom.hex")`, kullanıcının kendi akışı kökten koşuyorsa)
  kopya `rom.hex` adını alır ve bulunmaz: test bu ADR'nin kuralıyla düşer,
  rapor dosyayı adlandırır (sessiz değil). Gövdenin yolu gövdenin
  dizinine göre yazılmalı.
- **Büyük/küçük harf.** Çakışma denetimi Windows'un kuralını her
  platformda uygular: Linux'ta ayrı olabilecek `ROM.hex` ve `rom.hex` da
  E1012'dir.

## Reddedilenler

- **Dosyaları `@source`'taki göreli yollarıyla kopyalamak (E1012'siz).**
  Ölçüm (2026-12-03, Docker; gövde `rtl/rom.sv`'de
  `$readmemh("rom.hex", m)`, `rtl/mask.svh` ve `rtl/include/offset.svh`
  include edilir; araçlar çalışma dizininde koşar):

  | Yerleşim | Verilator 5.054 (`volt test`) | Yosys (`volt verify`) | `` `include `` |
  |---|---|---|---|
  | bu ADR: ortak dizine göre (`rom.hex`, `include/offset.svh`) | `y=11` | `assign y = 8'h11;` | bulunur (`z=58`) |
  | `@source` yolu korunur (`rtl/rom.hex`), `-Irtl -Irtl/include` | `%Warning: rom.hex:0: $readmem file not found`, `y=00` | `assign y = 8'h11;` | bulunur (`z=58`) |

  Yosys gövdenin dizinine de bakar, Verilator bakmaz: yolları korumak
  en yaygın düzende (`rtl/rom.sv` yanında `rtl/rom.hex`) `volt test`'te
  #568'i geri getirirdi (bu ADR'nin kuralıyla artık testi düşürürdü, ama
  doğru kurulmuş bir proje koşamazdı).

- **Her `@source` dosyasının dizinini include dizini yapmak, dosyaları
  kopyalamamak.** Docker sarmalayıcısı yalnız çalışma dizinini bağlar;
  mutlak Windows yolu konteynerde yoktur (ADR-0076).
- **Önekleri kaldırmak.** Kullanıcının `Top.sv`'si üretilen `Top.sv` ile
  çakışırdı; çakışmayı yeni bir tanıyla yakalamak bugün çalışan
  tasarımları kırardı.
- **Veri dosyasını `Volt.toml`'da ya da yeni bir nitelikle (`@data`)
  bildirmek.** Yeni sözdizimi v0.2.0'ın işidir; uzantı bugünkü `@source`
  ile yeter.
