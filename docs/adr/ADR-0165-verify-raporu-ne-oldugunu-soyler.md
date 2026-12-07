# ADR-0165: `volt verify` Raporu Ne Olduğunu Söyler — Ulaşılmayan Cover, Eski Karşı Örnek, Araç Hatasının Yosys Satırı, Port Boyutlandırma Uyarısı, JSON `success` Çıkış Koduyla (#107, #108, #572, #573)

> Statü: Uygulandı — 2026-12-04
> İlgili: ADR-0075 (sby'nin beş durumu ve çıkış kodları değişmez; FAIL'in cover kipindeki sözleri, ERROR'un raporu ve özeti genişler), ADR-0086 (ulaşılmayan kullanıcı cover'ı E5001 kalır; bu ADR yalnız sözlerini değiştirir), ADR-0160 (hataya kapalı: denetlenmeyen özellik "0 failed" sayılmaz, eski iz bu koşunun sonucu gibi görünmez, araç hatası JSON'da başarı değildir), ADR-0162 (`extern_<ad>.sv` kopya adının kullanıcının dosyasına çevrilmesi aynı eşlemeyle Yosys satırlarına uygulanır), ADR-0170 (cover kipinde ulaşılmayan her cover aynı sözlerle kendi E5001'ini alır, ulaşılan cover JSON'da `pass`; #611)
> Issue: #107, #108, #572, #573
> Tarih: 2026-12-03
> Etkilenen: `crates/volt-driver/src/verify.rs` (görev döngüsü; YENİ: `SbyFailure::is_unreached_cover`, `YosysMessages`, `yosys_messages`, `tool_text`, `map_copy_name`, `unreached_cover_diagnostic`, `print_resized_ports`, `verify_exit_status`; `print_tool_error`'a Yosys satırları), `crates/volt-driver/src/verify_report.rs` (`ModuleOutcome::not_reached`, `summary_block`), `crates/volt-driver/src/extern_stage.rs` (YENİ: `copy_source`), `crates/volt-driver/src/sim/tb_output.rs` (`locate_finish` `copy_source`'u kullanır), `crates/volt-driver/src/waves.rs` (YENİ: `remove_trace`), `crates/volt-driver/tests/verify_report_tests.rs` (YENİ), `CHANGELOG.md`, `book/src/limitations.md`, `book/src/tutorial/contracts-formal.md`; spec `cli-contract.md` §8a için yama bakımcıda
> DOKUNULMADI: sby görev dosyası (`.sby`) ve SVA, görev durumunun okunması (`interpret_sby_output`), çıkış kodları ve öncelikleri (6 > 3 > 8 > 7), JSON `verify` nesnesinin alanları, `docs/spec/`

## Sorun

`volt verify`'ın raporu dört durumda olanı söylemiyordu; beşincisi
JSON'u okuyan bir CI'ı yanıltıyordu. Hepsi 0.1.12'de, Docker'daki
`hdlc/formal:all` (Yosys 0.66, SBY 0.69) ile ölçüldü.

1. **Cover kipinde ulaşılmayan cover "ihlal" diye yazılıyordu (#107).**
   `requires: !push` ile kitabın `Occupancy` modülü `--mode cover`'da
   `error[E5001]: contract violated`, `violated at cycle 19`, `does not
   hold for every reachable state` ve "open the counterexample" yazıyordu;
   karşı örnek yoktu, döngü aranan son döngüydü. Çıkış 6 doğruydu.
2. **Eski karşı örnek kalıyordu (#108).** Başarısız bir koşunun
   `build/formal/occupancy_cex.vcd`'si, tasarım düzeltilip koşu geçtikten
   sonra da klasördeydi; klasöre bakan, düzeltilmiş tasarımın karşı
   örneği varmış gibi görüyordu.
3. **Araç hatasının nedeni gösterilmiyordu (#572).** Yosys bir `extern`
   gövdesini okuyamadığında (`inside`, yapı deseni, `package`, `iff`,
   bulunamayan `$readmemh` dosyası, `` `include ``, eksik port, tanımsız
   alt modül, boş gövde) rapor yalnız `tool error` diyordu; Yosys'in
   `ERROR:` satırı `logfile.txt`'teydi ve satırdaki dosya adı Volt'un
   kopyasıydı (`extern_ext.sv:2`). Özet `Result 0 of 3 properties
   failed` diyordu: hiçbir özellik denetlenmemişken "hiçbiri kalmadı"
   okunuyordu.
4. **Port boyutlandırma uyarısı görünmüyordu (#573).** `extern`
   bildirimi ile SystemVerilog modülü bir porta farklı genişlik verince
   Yosys portu IEEE 1800 kuralıyla bağlar (`Warning: Resizing cell port
   Top.e.y from 8 bits to 4 bits.`), kanıt geçer, çıkış 0; uyarı yalnız
   günlükteydi. `volt test` aynı uyuşmazlığı reddeder.
5. **JSON `success` araç hatasında ve zaman aşımında `true`'ydu.**
   Zarfın `success`'i derleyicinin hata sayısından okunuyordu; araç hatası
   (çıkış 3) ve zaman aşımı (çıkış 8) tanı üretmediği için `"success":
   true` ile 3 ya da 8 dönüyordu. `success`'e bakan bir CI düşen koşuyu
   başarı sayıyordu (sessiz yanlış).

## Karar

### 1. Ulaşılmayan cover ulaşılmadı diye yazılır (#107)

Cover kipinde sby'nin FAIL'i, ilk başarısız satırı sby'nin "Unreached
cover statement" satırlarından biriyse ve o satırın kontratı bir
`cover` ise, karşı örnek değil ulaşılmayan cover'dır. Tanı ADR-0086'nın
dediği gibi E5001'dir (yeni kod yok), çıkış 6'dır; sözleri değişir
(ADR-0125: ne oldu, neden, ne yapabilirsin):

```text
error[E5001]: cover not reached
   ┌─ occupancy.volt:33:5
   │
33 │     cover: full
   │     ^^^^^^^^^^^ not reached within depth 20
   │
   = reason: no input sequence that keeps the 'requires' and 'assume' contracts reaches this condition within --depth 20
   = help: check the 'requires' and 'assume' contracts, or try a larger --depth
```

`Failures:` satırı `Occupancy.cov_0  E5001 cover not reached within
depth 20`, `Next:` satırı `volt explain E5001   (what a cover that is
not reached means)` olur. İz kopyalanmaz (yoktur), yardım dosya
adlandırmaz. JSON'da tanının `message` ve etiketi aynı sözleri taşır;
kontratın `properties[].status`'ü `fail` kalır (`not-reached` ADR-0086'da
başarısızlık olmayan otomatik cover'ındır). Cover kipinde bozulan bir
`assert`/`invariant` eskisi gibi "contract violated" yazılır.

### 2. Bir görevin eski izi koşudan önce silinir (#108)

Koşulacak her görev için `build/formal/<görev>_cex.vcd` ve
`<görev>_induct.vcd`, sby başlamadan silinir; Volt'un o iz için yazdığı
GTKWave oturumu (`<görev>_cex.gtkw` ve filtreleri, ADR-0092) da silinir,
kullanıcının kendi yazdığı oturum dosyası kalır (dosyanın Volt imzası
denetlenir). Böylece klasördeki iz her zaman bu koşunundur. Silme
başarısız olursa koşu var olan yazma hatası yoluyla (`OutputError`,
`error: cannot write '<yol>'`) çıkış 3 ile durur.

### 3. Araç hatası Yosys'in satırını gösterir, özet denetlenmediğini söyler (#572)

- Görev günlüğündeki `ERROR:` satırları, sby'nin `SBY hh:mm:ss [görev]
  <adım>: ` öneki atılarak, ilk görüldükleri sırada ve tekrarsız
  `tool error` başlığının altında `    yosys: ` önekiyle yazılır; en çok
  beşi, kalanı `    ... N more error line(s) in '<logfile.txt>'`.
- Satır bir kopya adıyla başlıyorsa (`extern_ext.sv:2: ERROR: ...`),
  ADR-0162'nin `$finish` için kullandığı eşlemeyle kullanıcının dosyasına
  çevrilir ve extern adlandırılır: `rtl\ext.sv:2: ERROR: syntax error,
  unexpected TOK_ID (extern Ext)`. Eşlenemeyen satır olduğu gibi
  gösterilir; uydurulmaz.
- Bütün görevler araç hatasıyla bittiyse özet `Result: no property was
  checked (tool error) in ...` olur. Bir bölümü bittiyse denetlenmeyen
  sayı eklenir: `Result 1 of 2 properties verified, 1 not checked (tool
  error)` ya da `Result 1 of 4 properties failed, 1 not checked (tool
  error)`. Çıkış kodu 3 kalır.

### 4. Port boyutlandırma uyarısı gösterilir (#573)

Görev günlüğünde Yosys'in `Warning: Resizing cell port` satırı varsa,
görevin sonucu ne olursa olsun stderr'e yazılır:

```text
warning: Yosys resized a port of an instance in module 'Top': the SystemVerilog module and its extern declaration give the port different widths
    yosys: Warning: Resizing cell port Top.e.y from 8 bits to 4 bits.
  = note: the proof uses the IEEE 1800 connection (an input is truncated, an output is zero-extended); volt test rejects the same mismatch
  = help: make the port widths of the extern declaration match the SystemVerilog module
```

Aynı satır bir kez yazılır. Uyarı kodsuzdur (yeni tanı kodu yok,
ADR-0100) ve çıkış kodunu değiştirmez. `--deny-warnings` cli-contract
§13'te tanımlı ama sürücüde uygulanmamıştır; kodsuz bu uyarının ona
sayılıp sayılmayacağı o seçenek uygulanırken karara bağlanır (bu ADR
saymaz).

### 5. JSON `success` çıkış koduyla aynıdır

`volt verify --format json`'ın zarfında `success`, sürecin çıkış kodu 0
iken `true`, başka her kodda `false`'tur. Çıkış kodu tek yerde
(`verify_exit_status`) hesaplanır, zarf ve süreç aynı sayıyı okur. Öteki
komutlar ölçüldü (aşağıda); onlarda `success` zaten çıkış koduyla
uyumludur ve değişmez.

### 6. Tek kaynak (ADR-0137)

Görevin durumu sby çıktısından eskisi gibi tek yerde okunur
(`interpret_sby_output`). Yosys satırları, ulaşılmayan cover'ın
sınıflaması ve özet aynı görev sonucundan (`report.tasks[idx]`), raporu
kuran tek döngüde türetilir; insan, kısa ve JSON biçimleri aynı
`ModuleOutcome`'dan yazılır.

### 7. Sürüm (ADR-0100)

Hepsi raporun düzeltmesidir; çıkış kodları değişmez. JSON `success`'in
3 ve 8'de `false` olması bir sessiz yanlışın düzeltmesidir; CHANGELOG'un
"Behavior changes" bölümünde yazılır. Başarılı koşuların raporu
değişmez (uyarı satırı yalnız Yosys portu yeniden boyutlandırdığında
eklenir).

## Spec

`docs/spec/cli-contract.md` §8a'ya yama bakımcıdadır: çıktı dizininde
izlerin her koşuda silinmesi, durum tablosunun `ERROR` satırında Yosys
satırları ve özet, "Cover kipinde otomatik cover'lar" bölümünde
kullanıcı cover'ının sözleri, port boyutlandırma uyarısı ve JSON
bölümünde `success`'in kuralı.

## Doğrulama

Ölçüm ortamı: Docker köprüsü (`hdlc/formal:all`, Yosys 0.66, SBY 0.69),
`VOLT_TOOL_BACKEND=docker`. Aynı girdiler ana dalın ve bu kararın
ikilisiyle koşuldu.

- **Ulaşılmayan kullanıcı cover'ı.** Kitaptaki `occupancy.volt`
  örneği `requires: !push` ile, `--mode cover`: ana dal `contract
  violated` / `violated at cycle 19` ve karşı örnek önerisi yazıyordu;
  bu kararla `cover not reached` / `not reached within depth 20`, ipucu
  `requires` ve `assume` sözleşmelerine ya da `--depth`'e gidiyor, iz
  kopyalanmıyor; çıkış kodu iki dalda da 6.
- **Eski karşı örnek.** Aynı dizinde önce başarısız, sonra geçen iki
  koşu: ana dal ikinci koşudan sonra `occupancy_cex.vcd` dosyasını
  bırakıyordu; bu kararla `build/formal` içinde `.vcd` kalmıyor.
- **Araç hatası.** Dokuz SystemVerilog yoklaması (`inside`, yapı
  kalıbı, paket, `iff`, `$readmemh`, fazla port, tanımsız alt modül,
  boş gövde, `` `include ``): ana dal `Result 0 of N properties
  failed` yazıyor, Yosys satırını göstermiyordu. Bu kararla Yosys'in
  `ERROR` satırı görünüyor; dosya ve satır taşıyan beş yoklamada
  `extern_<ad>` kopyası kullanıcının dosyasına çevrildi (ör. `ext.sv:2:
  ERROR: syntax error, unexpected TOK_ID (extern Ext)`), dosya
  taşımayan dördünde satır olduğu gibi kaldı; özet `Result: no property
  was checked (tool error)`, çıkış 3; JSON'da `success: false` (ana
  dal aynı koşuda, çıkış 3 ile, `success: true` yazıyordu).
- **Port boyutlandırma.** Genişliği uyuşmayan bir extern: uyarı, iki
  `yosys:` satırı (her port bir kez), not ve ipucu; sonuç ve çıkış kodu
  değişmedi (0, JSON'da `success: true`).
- **Ana dalda kırmızı, bu kararla yeşil** (`crates/volt-driver/tests/
  verify_report_tests.rs`, sahte `sby` ile): `unreached_user_cover_says_not_reached_not_violated`,
  `unreached_user_cover_json_carries_the_same_words`,
  `a_passing_run_removes_the_traces_of_an_earlier_failure`,
  `removing_a_stale_trace_keeps_the_users_own_session`,
  `tool_error_shows_the_yosys_error_in_the_users_file`,
  `tool_error_lines_are_deduplicated_limited_and_never_invented`,
  `partial_tool_error_counts_the_unchecked_properties`,
  `port_resizing_warning_is_shown_once_and_keeps_exit_0`,
  `json_success_follows_the_exit_code`. Assert'in cover kipinde ihlal
  olarak kalması iki dalda da yeşil bir korumadır; dört `real_sby_*`
  testi araç ister (ADR-0079).
- **Ana dal ile karşılaştırma.** `examples/` (proje olarak ve dosya
  dosya), `templates/`, `tests/fixtures/`, `tests/real_bugs/` ve
  kitabın `verify=` blokları; BMC insan ve JSON, `cover:` satırı olan
  girdilerde cover: 707 koşu, 689'u bayt bayt aynı (süre, iş sayısı ve
  hedef dizin normalleştirildi). 18 farkın 11'i ulaşılmayan kullanıcı
  cover'ının yeni adı (cover kipi, çıkış 6, iki dalda aynı); kalan
  7'si (5'i başarılı koşu) yalnızca paralel görevlerin ilerleme
  satırlarının sırası: satırlar bitiş sırasıyla basılır, kümeleri iki
  dalda aynıdır. Çıkış kodu hiçbir koşuda değişmedi.
- **Öteki komutların JSON zarfı.** `volt check` ve `volt build`'de
  `success` çıkış koduyla aynı (hata 1/`false`, yalnızca uyarı
  0/`true`); kodsuz hatalar (eksik dosya, geçersiz `Volt.toml`,
  yazılamayan hedef) zarf basmaz. `volt test`'in `--format` seçeneği,
  `volt doctor` JSON'unun `success` alanı yok. Sapma yok.

## Sınırlar

- **Bu koşuda görevi olmayan modülün izi silinmez.** Silme, koşulacak
  görevlerin adlarıyla yapılır; kontratı kaldırılan ya da artık ana
  dosyadan erişilemeyen bir modülün eski `<görev>_cex.vcd`'si kalır.
  Klasörün bütününü silmek kullanıcının o klasöre koyduğu dosyalara
  dokunurdu.
- **Yosys'in yalnız `ERROR:` ve `Resizing cell port` satırları**
  gösterilir; öteki uyarılar günlükte kalır.
- **Kopya adı çevirisi satırın başındadır.** Satırın ortasında geçen
  kopya adı (ör. bir `` `include `` zincirinde) çevrilmez.
- Rapor yolu Windows'ta `rtl\ext.sv` biçimindedir (işletim sisteminin
  ayırıcısı).

## Reddedilenler

- **Ulaşılmayan cover için yeni bir tanı kodu.** ADR-0100 bu sürümde yeni
  kod istemez; E5001'in `volt explain` metni iki kipi zaten anlatır.
- **#108'de silmek yerine eskiliği söylemek.** Rapor dosyayı
  adlandırmadığında klasöre bakan uyarıyı görmez; silmek ADR-0160'ın
  "geçmiş sonuç bu koşunun gibi görünmez" kuralını dosya düzeyinde
  sağlar.
- **`build/formal/`'ı her koşuda bütünüyle silmek.** Kullanıcının oraya
  koyduğu dosyalara (kendi `.gtkw`'si) dokunurdu.
- **Yosys satırını JSON'a yeni bir alanla koymak.** Yeni alan ADR-0100'ün
  dışında; satırlar her biçimde stderr'e yazılır, JSON'da modülün
  `status: "error"`'u denetlenmediğini söyler.
- **Port boyutlandırmasını hata saymak.** Kanıt IEEE 1800'ün bağlantısıyla
  geçerlidir; hata saymak bugün geçen koşuları düşürürdü (davranış
  değişikliği, yeni kural). Kural `volt test` ile hizalanırken ayrıca
  karara bağlanır.
