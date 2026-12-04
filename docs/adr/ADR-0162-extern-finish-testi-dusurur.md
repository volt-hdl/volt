# ADR-0162: Tasarımın `$finish`'i Testi Düşürür — Testbench `gotFinish()`'e Bakar, Testin Kalanı Koşmaz, Sonraki Testler Koşar (#382)

> Statü: Uygulandı — 2026-12-03
> İlgili: ADR-0130 (beklenmedik bitişin uzlaştırması genişler: "Kapsam dışı"ndaki `$finish` maddesi kapanır; `$finish`'li koşu olağan biter, kural uzlaştırmanın girdisi olan ayrıştırmadadır), ADR-0117 (gerçek hata derleminin biçimi `//~ FAILS <test>` satırıyla genişler: doğru sonucu düşen bir test olan sorun derleme girer), ADR-0160 (hataya kapalı kullanıcı araçları: bu ADR ilkenin 5. kararının, "yarıda kalan test geçmez", uygulamasıdır), ADR-0164 (aynı ayrıştırmada bulunamayan `$readmem` dosyası testi düşürür), ADR-0165 (`extern_<ad>.sv` kopya adının çevirisi `volt verify`'ın Yosys satırlarına uygulanır)
> Issue: #382
> Tarih: 2026-12-03
> Etkilenen: `crates/volt-sv-emit/src/sim.rs` (`cycle_fn`'in `halt` kolu; `test_testbench`'te reset'ten sonra denetim), `crates/volt-sv-emit/src/sim_script.rs` (YENİ: `finish_check`; `Step`, `StepBy`, `Reset`, `Load` adımlarından sonra), `crates/volt-driver/src/sim/tb_output.rs` (`TestOutcome::finish`; YENİ: `Finish`, `finish_of`, `finish_site`, `locate_finish`; `parse_tb_output`), `crates/volt-driver/src/sim/report.rs` (YENİ: `finish_lines`; `outcome_lines`), `crates/volt-driver/src/sim/test_cmd.rs` (`write_group_files` kopyaların adlarını döndürür; `run_group`), `crates/volt-driver/src/sim/test_waves.rs` (test yardımcısı), `crates/volt-driver/tests/sim_stop_tests.rs`, `crates/volt-driver/tests/metamorphic_tests.rs` (`Expected`, `test_result_ok`), `crates/volt-sv-emit/tests/test_script_tests.rs`, `crates/volt-driver/tests/golden/tb_Table.cpp` (yeniden yazıldı: yalnız `gotFinish` satırları eklendi; `run_tb.cpp` aynı), `tests/real_bugs/382_extern_finish/` (YENİ), `tests/real_bugs/README.md`, `book/src/limitations.md`, `book/src/cookbook/existing-project.md`, `CHANGELOG.md`; spec `cli-contract.md` §8 için yama bakımcıda
> DOKUNULMADI: `volt run` (testbench'i ve çıktısı aynı), `docs/spec/`

## Sorun

Bir `extern` modülünün SystemVerilog gövdesi (`@source`) bir denetimi
`$finish` ile bildirdiğinde `volt test` testi geçirebiliyordu:

```volt
@source("rtl/chk.sv")
extern module Chk { in clk : clock  in v : u8 }
// rtl/chk.sv: always @(posedge clk) if (v > 8'd100) $finish;
```

`test "trips checker" { dut.a = 200; step(1); assert_eq(dut.q, 200); }`
0.1.11'de `ok` oluyordu. Verilator 5.054 `$finish`'te
`- extern_chk.sv:2: Verilog $finish` yazar ve `VerilatedContext`'in
`gotFinish()` bayrağını kurar; süreç bitmez. Testbench'in her testi kendi
bağlamıyla koşar ve bayrağa bakmaz: test kalan adımlarıyla sürer, onayları
geçerse `VOLT-TEST-END <ad> ok` yazılır, koşu 0 ile çıkar. ADR-0130 bu
durumu "Kapsam dışı" saymıştı: `$finish`'in testin sonu mu hatası mı
olduğu testbench üretiminde bir karardı.

Ölçüm (main 4926e4e, Docker'da Verilator 5.054; karar belgesinin
`$fatal`, `$error`, `$stop`, `assert`, `$display`, kontrat
karşılaştırması bayt bayt yinelendi):

| Gövde | 0.1.11 sonucu |
|---|---|
| `$finish` / `$finish(0)` | test geçer; sonraki onay `$finish`'ten sonraki modeli okur |
| `$fatal`, `$error`, `$stop`, başarısız `assert` | test kalır, süreç biter, sonraki testler `not run` (ADR-0130) |
| `$display` | test kalmaz (ileti yalnız `--nocapture`'da) |

Aynı `$finish` ikinci kez çalışırsa (sonraki kenarda) Verilator satırı
yeniden yazar, yine çıkmaz; `$finish`'ten sonra model değerlendirilmeye
devam eder.

## Karar

`$finish` tasarımın "benzetim burada bitti" demesidir. Bir test, her
adımı koştuysa ve onayları tuttuysa geçer; tasarım benzetimi testin
ortasında bitirdiyse testin kalanı sınanmamıştır. Volt'un araçları
okuyamadığı ya da yapmadığı şeye başarı demez (hataya kapalı ilke:
#538/#222 PR'ında önerilen ADR-0160; karar belgesinin 5. maddesi
"yarıda kalan test geçmez"). Bu yüzden:

### 1. Testbench: `$finish`'ten sonra test durur

`volt test`'in testbench'i (`test_testbench`) modeli değerlendiren her
test adımından sonra `ctx->gotFinish()`'e bakar:

```cpp
if (ctx->gotFinish()) {
    std::printf("VOLT-FINISH\n");
    dut.final();
    return false;
}
```

- Denetim `step(n)`, `step_by`, `reset()` ve `load` adımlarından sonra,
  adımın kendi kontrat ve hata denetiminden sonra gelir; testin ilk
  adımından önce (reset'ten sonra) da bir kez bakılır: modülün `initial`
  bloğundaki `$finish` her testi ilk adımından önce düşürür.
- Saat döngüsü (`run_cycle`) iki kenarından önce `if (ctx->gotFinish())
  return;` yapar: `step(5)`'in ilk kenarındaki `$finish`'ten sonra model
  bir daha değerlendirilmez, `$finish` bir kez çalışır. `load`'lu reset'in
  son `eval`'i de bayrağa bakar.
- Test `false` döndürür: `VOLT-TEST-END <ad> fail` yazılır, testbench'in
  sözleşmesindeki gibi sonraki test kendi bağlamıyla koşar, süreç biri
  kaldığı için 1 ile çıkar.
- `volt run`'ın testbench'i (`run_testbench`) değişmez: `cycle_fn`'in
  `halt` kolu yalnız test testbench'inde açıktır; üretilen metin bayt bayt
  aynıdır. `volt run`'ın `$finish`'te durması v0.2.0'ın işidir.

**Neden testbench değişti.** Sürücünün gördüğü tek iz Verilator'ın
`Verilog $finish` metniydi. O metne bakmak (i) testi durdurmaz: kalan
adımlar `$finish`'ten sonraki modelle koşar, onaylar yanıltıcı değerlerle
kalır ya da geçer, `$finish` yeniden yazılır; (ii) simülatörün metin
biçimine ve bir `$display`'in aynı metni basmamasına güvenir. Bayrak
bağlamın kendisindedir ve testbench onu adım sınırında okuyabilen tek
yerdir.

### 2. Sürücü: kural tek yerde, ayrıştırmada

`VOLT-FINISH` satırı test protokolüne eklenir (`VOLT-TEST-BEGIN/END`,
`VOLT-ASSERT-FAIL`, `VOLT-CONTRACT-FAIL` yanında). `parse_tb_output`
onu gördüğü testi kalmış sayar (`passed` = `status == "ok"` ve `finish`
yok) ve testin `Finish` ayrıntısını kurar: son `VOLT-TEST-BEGIN`'den bu
yana protokol dışı satırlardan en çok 20'si (ADR-0130'un sınırı) ve
Verilator'ın `- <dosya>:<satır>: Verilog $finish` satırından yer.
`reconcile` değişmez: `$finish`'li koşu her test sonucunu yazmış ve
sözleşmedeki kodla (1) çıkmıştır, yani ADR-0130 §1'in anlamında olağan
biter; bitişi ikinci bir yerde yeniden hesaplanmaz (ADR-0137'nin tek
kaynak ilkesi). Dalga formu için izle yeniden koşu (ADR-0095) aynı
ayrıştırmayı kullanır, "yeniden koşunca geçti" uyarısı çıkmaz.

`locate_finish` Verilator'ın yazdığı kopya adını (`extern_chk.sv`,
`extern_stage`'in adlandırması) kullanıcının dosyasına ve extern'in adına
çevirir: kopyalar `compiled.extern_sources` sırasıyla yazılır, yol
çalışma dizinine göre gösterilir. Kopyaya bağlanamayan yer (testbench'in
kendisi ya da üretilen SV) olduğu gibi yazılır; yer yoksa yer yazılmaz.

### 3. Rapor (ADR-0125: ne oldu, neden, ne yapabilirsin)

```
---- trips_checker ----
  the design called $finish during this test (extern Chk, rtl/chk.sv:2), so the rest of the test did not run
    simulator: - extern_chk.sv:2: Verilog $finish
  reason: $finish ends the simulation, and a test passes only when every one of its steps ran
  help: write the check in Volt (a contract or an assert_eq), or report the failure from the extern body with $error or $fatal
```

Bakımcı seçimi (2026-12-03): help önce Volt yolunu söyler. Aynı testte
bir benzetim duruşu (ADR-0130) da varsa önce o yazılır; `$finish`
testin kalanını durdurduğundan sonraki onay hatası raporlanmaz. Özet ve
çıkış kodu ADR-0130'unkidir: `test result: FAILED. P passed; F failed`,
5. Yeni tanı kodu, seçenek ya da JSON alanı yoktur (`volt test`'in
`--format` seçeneği yoktur).

### 4. Gerçek hata derlemi: `//~ FAILS <test>`

ADR-0130 #377'yi derleme almamıştı: derlemin biçimi her testin geçmesini
şart koşuyordu, doğru sonucu düşen bir koşu olan sorunu yazamıyordu.
Biçim bir başlık satırıyla genişler: `//~ FAILS <test>` (kod ya da
`PASS` satırlarından sonra, test başına bir satır, adı `volt test`'in
yazdığı gibi). Koşucu (`metamorphic_tests.rs`, `real_bugs`) o zaman
adlandırılan testlerin `FAILED`, ötekilerin geçmesini, hiçbir testin
`not run` olmamasını ve 5 çıkış kodunu ister. Satırı olmayan dosyanın
koşulu değişmez. #382'nin örneği `tests/real_bugs/382_extern_finish/`
(`main.volt` + `chk.sv`): main'de `3 passed; 0 failed` (kırmızı), bu
kararla `2 passed; 1 failed` ve `trips_checker ... FAILED` (yeşil).

Metamorfik test bu dosyanın donanım ilişkisini, özgün benzetim
`$finish`'le erken bittiğinde atlar (var olan "simulation ended early"
kolu); bu bir başarısızlık sayılmaz.

### 5. Sürüm (ADR-0100)

Önceden `ok` ile 0 dönen bazı `volt test` koşuları artık 5 ile düşer:
yalnız tasarımın bir testin içinde `$finish` çağırdığı koşular. Bu bir
sessiz yanlışın düzeltmesidir; son hanede çıkar ve CHANGELOG'un
"Behavior changes" bölümünde yazılır. `$finish` hiç çalışmayan koşuların
raporu, çıkış kodu ve testbench'in davranışı değişmez.

## Spec

`docs/spec/cli-contract.md` §8'in "Beklenmedik bitiş (ADR-0130)"
paragrafının son cümlesi ("`$finish` süreci bitirmez (#382).") şu
paragrafla değişir; yama bakımcıdadır:

> **`$finish` (ADR-0162).** Tasarım bir testin içinde `$finish`
> çağırırsa (`extern` gövdesi ya da `initial` blok) testbench testi o
> adımda durdurur: testin kalan adımları koşmaz, test `FAILED` olur ve
> ayrıntısında `$finish`'in yeri (extern'in adı, kullanıcının dosyası ve
> satırı) ile simülatörün iletileri yazılır. Sonraki testler kendi
> bağlamlarıyla koşar; koşu olağan biter ve 5 ile çıkar. `volt run`
> bu kuraldan etkilenmez.

## Doğrulama

- Docker'da Verilator 5.054 ile karar belgesinin örneği (main ve dal
  ikilileri): yalnız `$finish` ve `$finish(0)` biçimleri değişir
  (`1 passed; 2 failed`, çıkış 5, rapor yukarıdaki gibi); `$fatal`,
  `$error`, `$stop`, `assert`, `$display` ve kontrat biçimleri main'le
  aynıdır.
- `crates/volt-driver/tests/sim_stop_tests.rs` (gerçek Verilator; araçlı
  işte zorunlu): ortadaki testte `$finish` (sonraki testler koşar,
  `2 passed; 2 failed`; main'de `3 passed; 1 failed`, `$finish`'li test
  `$finish`'ten sonraki bir onayla kalıyordu, reset'teki `$finish` testi
  geçiyordu), son testte `$finish` kontratlar açıkken ve `--nocapture`
  ile (ham satırlar; main'de `$finish` üç kez yazılıyordu), `initial`
  bloğunda `$finish` (`0 passed; 2 failed`; main'de `2 passed`, çıkış 0),
  hiç çalışmayan `$finish` (main'le aynı). İlk üçü main'de kırmızı,
  dördüncüsü önce de sonra da yeşil.
- Birim testleri: `tb_output.rs` (`VOLT-FINISH`'in ayrıştırılması, `ok`
  satırına rağmen kalma, ileti sınırı, `finish_site`, olağan uzlaştırma,
  `locate_finish`), `report.rs` (rapor satırları, yer bilinmeyen durumlar,
  duruşun önceliği), `test_script_tests.rs` (her değerlendiren adımdan
  sonra denetim, `run_cycle`'ın iki kenar koruması, `volt run`
  testbench'inde denetim yok), `metamorphic_tests.rs` (`//~ FAILS`
  ayrıştırması ve sonuç koşulu).
- Çıktı karşılaştırması (ADR-0147'nin yöntemi): main (4926e4e) ile
  dalın ikilileriyle `volt test`, Docker'da Verilator 5.054: `examples/`
  (proje olarak, 142 test), dört şablon (her biri 3 test),
  `tests/ui/pass` (162 dosya), `tests/fixtures` (238), `tests/real_bugs`
  (61); 466 girdinin 465'inde çıktı (dalga formu yolu dışında) ve çıkış
  kodu aynı. Tek fark yeni `tests/real_bugs/382_extern_finish/`'tir
  (main `3 passed; 0 failed`, 0; dal `2 passed; 1 failed`, 5). Kitabın
  31 `volt` bloğu (`check_book.py --run-tests --backend docker`: 8
  `volt test`, 7 `volt verify`) iki ikiliyle aynı sonucu verir.
- `crates/volt-driver/tests/golden/tb_Table.cpp` (testbench'in golden
  kaydı) yeniden yazıldı: farkı yalnız eklenen `gotFinish` satırlarıdır;
  `volt run`'ın kaydı `run_tb.cpp` değişmedi.

## Sınırlar

- **`volt run`** `$finish`'te durmaz ve çıktısı değişmez (v0.2.0).
- **Tek `eval` içindeki iş.** Denetim adım sınırındadır: aynı
  değerlendirmede `$finish`'ten sonra çalışan kombinasyonel iş ve
  `final` blokları Verilator'ın sırasıyla çalışır; testin bir sonraki
  adımı çalışmaz.
- **`$finish`'i başarılı bitiş olarak kullanan tasarım** (gövde işini
  bitirince `$finish` çağırır) desteklenmez: test kalır. Testin sonunu
  test bloğu belirler.
- Rapor yolu Windows'ta `rtl\chk.sv` biçimindedir (işletim sisteminin
  ayırıcısı).

## Reddedilenler

- **`$finish`'i testin başarılı sonu saymak.** Testin kalan adımları ve
  onayları sınanmamış olurdu; gövdenin bildirdiği hata geçti diye
  raporlanırdı (sorunun kendisi).
- **Süreci `$finish`'te bitirmek** (testbench'in ilk `$finish`'te `exit`
  etmesi). Sonraki testler `not run` olurdu; testler bağımsız bağlamlarla
  koşar, birinin bitişi ötekileri sınamamış bırakmamalı.
- **Yalnız metne bakmak** (sürücünün `Verilog $finish` satırını
  araması). 1. maddenin gerekçesi: test durmaz, metin simülatöre bağlı.
- **Rapor seçenekleri B ve C** (önce extern gövdesini düzeltmeyi ya da
  yalnız simülatör satırını göstermek): bakımcı A'yı seçti; Volt'ta
  yazılan denetim değeri adlandırır.
- **#382'yi derlemin dışında bırakmak** (ADR-0130'un #377 için yaptığı):
  düzeltmenin en küçük örneği koşucuda kalmazdı; `//~ FAILS` biçimi
  doğru sonucu düşen test olan sorunu yazar.
