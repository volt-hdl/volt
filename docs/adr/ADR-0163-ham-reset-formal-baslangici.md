# ADR-0163: Formal Düzenek Bir Örneğe Giden Ham Reset'i İlk Kenara Dek Basılı Tutar; E3003'ün Help'i Extern'in Reset'ini Korur (#563, #570)

> Statü: Uygulandı — 2026-12-04
> İlgili: ADR-0086 (F4b düzeneğini genişletir: ham reset varsayımı; cover derinlik alt sınırına zincirin aşamaları eklenir), ADR-0103 (W3011'in extern bağlaması kuralı E3003'ün help'iyle ortak okunur; extern ham portu almaya devam eder), ADR-0071 (extern örneklemesinin SV'si değişmez; formal başlangıç düzelir), ADR-0166 (çok saatli modülde her reset bütün saatlerin ilk kenarına dek tutulur; aynı tutma bayraklarını kullanır, "Sınırlar"daki çok saatli maddeyi kapatır)
> Issue: #563, #570
> Tarih: 2026-12-03
> Etkilenen: `crates/volt-sv-emit/src/sva.rs` (YENİ: `harness_steps`, `raw_reset_hold`, `RawResetHold`; `sva_immediate`, `sva_properties`, `contract_prop`'un son parametresi), `crates/volt-sv-emit/src/reset_sync.rs` (YENİ: `chain_raw`, `raw_asserted`, `reaches_instance`; `synchronizer_block` onları kullanır), `crates/volt-sv-emit/src/sim_contract.rs` (`fresh_helper` görünürlüğü, `contract_prop` çağrısı), `crates/volt-hir/src/domain/rdc/binding.rs` (`err_kind_mismatch`; YENİ: `extern_domain_fix`, `free_domain_name`, `item_name`), `crates/volt-hir/src/domain/rdc/extern_reset.rs` (YENİ: `extern_bindings_reading`; W3011 onu okur), `crates/volt-hir/src/domain/rdc/facts.rs` (YENİ: `spec_words`), `crates/volt-sv-emit/tests/raw_reset_formal_tests.rs` (YENİ), `crates/volt-driver/tests/verify_extern_reset_tests.rs` (YENİ), `crates/volt-hir/tests/rdc_tests.rs`, `tests/real_bugs/563_extern_raw_reset_formal/` (YENİ), `tests/suggestions/e3003_extern_raw_reset.volt` (YENİ), `CHANGELOG.md`; spec `cli-contract.md` §8a için yama bakımcıda
> DOKUNULMADI: üretilen SV (`volt build`), `--sva inline|separate` çıktısı, yerleşik primitiflerin düzeneği, `docs/spec/`

## Sorun

### #563: extern sıfırlanmamış bir durumdan başlar

Ham reset portu (`in rst : reset(sync, active_high)`) beslediği her saate
iki aşamalı bir bırakma zinciri üretir (`rst_sync_<saat>_stage0/1`,
ADR-0065 §2); modülün register'ları zincirin çıkışıyla sıfırlanır.
`volt verify`'ın düzeneği (F4b, ADR-0086 "Kalibrasyon") başlangıçta
alanın reset koşulunu varsayar: ham portlu alanda bu koşul zincirin
çıkışıdır, `initial assume (rst_sync_clk_stage1)`. Aynı port bir extern
örneğine bağlanınca extern portun kendisini alır (ADR-0071, ADR-0103).
Zincirin flop'ları serbest başlar, ham port hiçbir adımda basılmak
zorunda değildir: çözücü extern'i reset'ten ulaşılamayan bir durumda
başlatabilir.

Ölçüm (main `0dba07ff`, Volt 0.1.12, `hdlc/formal@sha256:d0852c89…`,
`volt verify` Docker arka ucuyla; tasarımlar bakımcının ölçüm belgesinin
`probes/`, `fifo/`, `uart/`, `hs/` dizinlerinin kopyaları):

| Tasarım | Kip | 0.1.12 | Doğru sonuç (elle) |
|---|---|---|---|
| `min_cover`: extern sayaç `0, 1, 2`'de durur; `cover: q == 3` | cover | 1 verified, çıkış 0 | E5001, çıkış 6 |
| `min_cover_inv`: aynı sayaç, `invariant: q != 3` | bmc | E5001 cycle 2, çıkış 6 | geçer, çıkış 0 |
| `cover7`: FIFO, `cover: count == 7` (derinlik 4) | cover | 6 verified, çıkış 0 | `cov_1` E5001 |
| `fifo/ok` | bmc, prove | E5001 cycle 2 (`inv_0`) | geçer |
| `fifo/bug` | bmc | E5001 cycle 2 | E5001 (hata reset'ten ulaşılır) |
| `uart/ok` | bmc, prove | E5001 cycle 2 (+W3011) | bmc geçer; prove E5002 (değişmez tümevarımsal değil) |
| `uart/bug` | bmc | E5001 cycle 2 | E5001 |
| `hs/ok` | bmc, prove, cover | geçer | geçer |
| `hs/bug` | bmc | E5001 cycle 3 | E5001 |

Doğru ve hatalı sürüm aynı E5001'i aynı döngüde veriyordu; ulaşılamaz
cover'lar "verified" sayılıyordu. Karşı örneklerde `rst` hiç
basılmıyordu. Sessiz yanlış (ADR-0100).

Aynı kökten, ölçüm belgesinde olmayan bir biçim: ham reset portu olan ve
kontratı olmayan bir Volt çocuğu (`module Child { in rst : reset(...) }`)
kontratlı bir ebeveynin altında kendi senkronizörünü serbest başlatır;
ebeveynin düzeneği yalnız kendi zincirini varsayar. 0.1.12'de
ulaşılamaz `cover: q == 3` "verified", çıkış 0. Çocuğun otomatik
kontratı varsa çocuk kendi görevini ve düzeneğini alır, doğru sonuç
verir.

### #570 (N2): E3003'ün help'i extern'in reset'ini değiştirtir

Ham port extern'e giderken türü, SystemVerilog modülünün beklediği
reset'tir. Saat örtük alandaysa (`in clk : clock`, senkron, aktif yüksek)
ve port `reset(async, active_low)` ise E3003'ün help'i "make the port
match the domain: in rst_n : reset(sync, active_high)" diyordu. Uygulanınca
derleme geçer, ama extern'e artık başka bir reset bildirilmiş olur: Volt
`rst_n`'i senkron, aktif yüksek bir reset gibi senkronlar ve dokümante
eder, SV modülü onu asenkron, aktif düşük okur.

## Karar

### 1. Ham reset varsayımı (yalnız `volt verify`, Immediate SVA)

Bir modülün kontrat düzeneğinde, bir ham reset portu bir örneğin
bağlamasında okunuyorsa (extern ya da Volt modülü, `rst: rst`) o port
beslediği her saatin ilk kenarına dek basılı varsayılır. Biçim (tek saat):

```systemverilog
    // formal: 'rst' reaches an instance without the reset synchronizer;
    // hold it asserted until the first edge of 'clk'
    logic volt_reset_hold_clk;
    initial volt_reset_hold_clk = 1'b1;
    always @(posedge clk) volt_reset_hold_clk <= 1'b0;
    always @* if (volt_reset_hold_clk) assume (rst);
```

- **Hangi port:** ham portun bir zinciri vardır (`chain_raw`: beslediği,
  kenarı olan bir saat) ve modülün gövdesindeki bir örnek bağlaması onu
  okur (`reaches_instance`). Yalnız register'ları besleyen ham port
  varsayım almaz: o register'lar zincirle sıfırlanır ve F4b'nin varsayımı
  onları zaten reset'ten başlatır. Böylece extern'siz, örneksiz
  tasarımların formal SV'si değişmez (aşağıda ölçüm).
- **Polarite:** portun kendi polaritesi (`raw_asserted`), alanınki değil:
  aktif düşük port `assume (!rst_n)`. Zincir de aynı ifadeyle etkinleşir;
  iki yer tek fonksiyonu okur.
- **Süre:** beslediği her saatin ilk kenarına dek; birden çok saat
  beslerse her saatin bir tutma bayrağı vardır ve varsayım herhangi biri
  birken sürer (`always @* if (volt_reset_hold_clk_a ||
  volt_reset_hold_clk_b) assume (rst);`). Kenar, saatin flop kenarıdır
  (`negedge` alanda `negedge`).
- **Ad:** `volt_reset_hold_<saat>`, birimdeki adlarla çakışırsa
  `fresh_helper` sonuna `_2`, `_3`, … ekler.
- **Kapsam:** yalnız Immediate SVA (`volt verify`). `--sva inline` ve
  `--sva separate` (ticari araçlar için) değişmez; bkz. Sınırlar.

### 2. Cover derinlik alt sınırı

ADR-0086'nın ofseti (`COVER_HARNESS_STEPS = 3`) değişmez. Kontratın
saatinin ham reset'i bu düzenekte tutuluyorsa ofsete zincirin aşamaları
eklenir (`RESET_SYNC_STAGES = 2`): basılı ham port zinciri de asenkron
basar ve register'lar zincirin iki aşaması kadar geç bırakılır. Bu bilgi
tek yerde hesaplanır, `harness_steps(clock, held)` (ADR-0137): üç çağıran
(`sva_properties`, `sva_immediate`, `sim_contract`) onu okur;
`contract_prop` artık bir boolean değil, bu adım sayısını alır (`None`:
reset'siz alan, alt sınır bilinmez). Yalnız Immediate düzenekte `held`
doğru olabilir; diğer iki çağıran `false` verir.

### 3. E3003'ün help'i, ham port extern'e giderken (#570)

Ham portun türü yazılmışsa (`reset(async, active_low)`), türü alanınkine
uymuyorsa (E3003, tür biçimi), saat portunun alan anotasyonu yoksa (örtük
alan, domain-inference.md K2, `posedge`) ve bir extern örneğinin
bağlaması ham portu okuyorsa (W3011'in kuralı, `extern_bindings_reading`;
ikisi aynı fonksiyonu okur), help portun türünü korur ve saati o reset'li
bir alana koyar:

```text
error[E3003]: raw reset 'rst_n' is reset(async, active_low) but the domain of 'clk' expects reset(sync, active_high)
   ...
   = help: 'rst_n' goes to extern instance 'f' as it is, so keep its kind and put 'clk' in a domain with that reset:
         domain Clk { clock = posedge, reset = async active_low }
         in clk : clock @Clk
```

Makine önerisi help'in kodunu yazar (ADR-0125 §4): modül öğesinin
(belge yorumu dahil) üstüne alan bildirimi, saat portunun tipinin sonuna
` @Clk`. Alan adı saat adının PascalCase biçimidir (`clk` → `Clk`,
`sys_clk` → `SysClk`); birimde o adda bir öğe varsa sonuna 2, 3, …
eklenir. Öneri `MaybeIncorrect`'tir ve gidiş-dönüş testinden geçer
(ADR-0099). Saat bildirilmiş bir alandaysa ya da port anotasyonluysa help
değişmez: bildirilmiş bir alanın reset'ini değiştirmek onu kullanan her
yeri değiştirir. Yeni tanı kodu, sözdizimi ya da seçenek yok (ADR-0100).

## Gerekçe

### Biçim ve süre — ölçüm

Ölçüm aynı imajda, elle yamanmış formal SV ile (sby'yi doğrudan koşarak)
ve sonra dalın ikilisiyle yapıldı.

- **Tek saat (`multiclock off`, her adım bir kenar).** `initial assume
  (rst)` yeter: `min_cover` Unreached, `min_cover_inv` bmc ve prove
  (temel durum ve tümevarım) geçer. Tutma bayrağı yalnız 0. adımda
  birdir; tutma biçimi aynı sonuçları verir.
- **İki saat (`multiclock on`, saatler serbest girdi).** `initial assume
  (rst)` yetmez: `rst` 0. adımda basılı, 1. adımda bırakılabilir; senkron
  reset'li extern'in saati o arada hiç kenar görmez ve sayaç serbest
  değeriyle başlar. Ölçüm (`clk_a` ve `clk_b` iki alan, ham `rst` ikisini
  de besler, extern `clk_a`'da): ulaşılamaz `cover: q == 3` 6. adımda
  "reached". Tutma biçimiyle Unreached; ulaşılabilir `q == 2` 7. adımda
  ulaşılır (varsayım tasarımı boş bırakmaz). Yalnız `clk_a`'yı tutmak da
  bu örnekte yeter, ama hangi saatin extern'e gittiği bağlamadan her
  zaman çıkmaz (extern saati bir ifade ya da çocuğun içinden geçebilir):
  beslenen her saatin kenarını beklemek güvenli olan alt sınırdır.
- **Neden "ilk kenara dek":** senkron reset ancak bir kenarda etkilidir.
  Asenkron reset (`always_ff @(posedge clk or negedge rst_n)`) 0. adımda
  zaten etkilidir; tutmak ona zarar vermez (ölçüm: async aktif düşük
  sayaç, cover Unreached, invariant bmc ve prove geçer).

### Volt'un kendi register'larına etkisi — ölçüm

- Ham port yalnız register'lara gidiyorsa varsayım eklenmez (Karar 1):
  çıktı değişmez.
- Ham port bir örneğe de gidiyorsa varsayım modülün register'larını da
  etkiler: basılı ham port zinciri asenkron basar. Ölçüm (0 → 5 sayan
  Volt sayacı, ham reset, senkron ve async aktif düşük): ilk ulaşılan
  cover adımı 7'den 9'a kayar (`RESET_SYNC_STAGES` = 2 adım). Bu bir
  sonuç değişikliği değildir: zincir reset'ten sonra iki kenarda bırakır,
  ölçülen gecikme gerçek tasarımınkidir; Karar 2 cover derinlik notunu
  buna göre düzeltir. Varsayım yalnız başlangıcı kısıtlar: ilk kenardan
  sonra `rst` serbesttir, reset'ten ulaşılan her durum ulaşılır kalır.
  Kaybolan izler, ham portun hiç basılmadığı, reset'ten ulaşılamayan
  izlerdir.

### Neden ham portu alan örnek, neden yalnız extern değil

Volt çocuğu da ham portu olduğu gibi alır ve zincirini kendi içinde
üretir; çocuğun kontratı yoksa onun düzeneği yoktur, ebeveynin düzeneği
onun zincirini varsaymaz. Ölçüm (yukarıdaki `Child`): ebeveyn ham portu
tutunca ulaşılamaz cover Unreached, ulaşılabilir olanı ulaşılır. Kural
"ham port bir örneğe gidiyor" olunca iki biçim tek kuraldır.

### ADR-0071, ADR-0103 ve #93 ile ilişki

Extern ham portu almaya devam eder; üretilen SV (`volt build`) değişmez.
#93'ün sorusu (extern'e senkronize kopyanın verilmesi) açık kalır; bu ADR
yalnız formal başlangıcı düzeltir. #93 extern'e senkronize kopyayı
verirse `reaches_instance` o extern için tetiklenmez, zincirin çıkışı
F4b'nin varsayımıyla zaten reset'tedir.

## Doğrulama

- **Önce düşen, sonra geçen:**
  - `raw_reset_formal_tests` (üretici, 14 test): 9'u main'de düşer
    (tutma bloğu, polarite, `negedge`, iki saat, iki ham port, Volt
    çocuğu, ad çakışması, cover alt sınırı `MinDepth(5 + 3 + 2)`); 5
    negatif test (yalnız register'lar, otomatik reset, `reset = none`,
    kontratsız modül, diğer SVA kipleri) main'de de geçer ve geçer.
    SV metni karşılaştırması bu ADR'nin Karar 1'de tanımladığı biçim
    içindir.
  - `verify_extern_reset_tests` (sby, araç işinde zorunlu): `real_bugs/563`
    cover → E5001; doğru sayaç invariant bmc ve prove 0; ulaşılabilir
    cover 0; yanlış sayaç bmc 6 ve cover 0; async aktif düşük cover 6,
    invariant bmc ve prove 0; iki saat `q == 3` 6, `q == 2` 0; Volt çocuğu
    `q == 3` 6, `q == 2` 0. Beklenenler SV gövdelerinden elle.
  - `rdc_tests`: `e3003_for_a_raw_reset_to_an_extern_leads_with_a_domain`,
    `the_suggested_domain_takes_a_free_name`,
    `the_domain_goes_above_the_doc_comment_of_the_module`,
    `the_domain_goes_above_the_module_that_has_the_error` main'de düşer;
    `e3003_keeps_the_port_help_when_no_extern_reads_the_raw_reset`,
    `e3003_keeps_the_port_help_for_a_clock_in_a_declared_domain` ve
    `e3003_keeps_the_port_help_for_a_clock_annotated_with_another_clock`
    (`in clk : clock @clk0`) iki yanda geçer.
  - `suggestion_roundtrip_tests`: yeni fikstür
    `tests/suggestions/e3003_extern_raw_reset.volt` main'de iki testi
    düşürür (öneri yok), dalda geçer.
- **Belgenin modülleri, dalın ikilisiyle** (Docker, aynı imaj):

  | Tasarım | Kip | Sonuç |
  |---|---|---|
  | `min_cover` | cover | `cov_0` E5001, çıkış 6 |
  | `min_cover_inv` | bmc | geçer, 0 |
  | `cover7` | cover | `cov_1` (`count == 7`) E5001, 6 |
  | `fifo/ok` | bmc, prove, cover | 0, 0, 0 |
  | `fifo/bug` | bmc / cover | E5001 cycle 7, 6 / 0 |
  | `uart/ok` | bmc, prove, cover | 0, E5002 (7), 0 |
  | `uart/bug` | bmc / cover | E5001 cycle 13, 6 / 0 |
  | `hs/ok` | bmc, prove, cover | 0, 0, 0 |
  | `hs/bug` | bmc | E5001 cycle 5, 6 |

  Belgenin "#563 elle düzeltilmiş" sütunlarıyla aynı.
- **Çıktı karşılaştırması (ADR-0147'nin yöntemi):** main ve dalın
  ikilileri 548 girdide (örnekler proje kökünden 44, şablonlar 8,
  `tests/ui/pass` 162, `tests/fixtures` 238, `tests/real_bugs` 65,
  kitabın 31 `volt` bloğu `check_book`'un sırasıyla): `volt check` çıkışı
  ve tanı kodları, `volt build --single-file --emit=sva,sdc` dosyaları,
  `volt verify --mode bmc` ve `--mode cover`'ın yazdığı formal SV ve
  `.sby` (107 girdide formal SV var). Tek fark `real_bugs/563`'ün formal
  SV'sidir. RDC kodu taşıyan 35 test dosyasında `volt check`'in tam
  çıktısı da karşılaştırıldı: tek fark yeni öneri fikstürü.

## Sınırlar

- **`--sva inline` ve `--sva separate`** (ticari araçlar için üretilen
  SVA) ham reset varsayımını almaz; orada da F4b'nin `initial assume`'u
  yalnız zincirin çıkışınadır. Ayrı bir iş.
- **Çok saatli koşumda F4b yalnız ilk saatin reset'ini varsayar**
  (önceden de böyleydi): ikinci saatin zinciri serbest başlar. Bu ADR'nin
  varsayımı ham portu bir örneğe giden her saati kapsar; yalnız
  register'ları besleyen ikinci saat değişmez.
- **Yerleşik primitiflerin düzeneği** değişmez (ham port almazlar).
