# ADR-0170: Cover Kipinde Her Cover Raporlanır — Ulaşılmayan Her Cover Kendi E5001'ini Alır, Ulaşılan Cover `pass`, Özet Özellik Sayar (#611)

> Statü: Uygulandı — 2026-12-07
> İlgili: ADR-0055 (§6 `unproven` ve "Sınırlar"daki "ilk ihlalde BMC durur; çoklu E5001 kapsam dışı" BMC içindir; bu ADR cover kipi için genişletir, BMC ve prove değişmez), ADR-0086 (otomatik cover'ın `needs-depth` / `not-reached` notları ve yapısal ölü otomatik cover'ın E5001'i aynen kalır; ayrım her ulaşılmayan cover'a uygulanır), ADR-0165 (ulaşılmayan cover'ın sözleri, "cover not reached", her E5001'de aynıdır; JSON `success` çıkış koduyla kalır), ADR-0075 (sby'nin beş durumu ve çıkış kodları değişmez: ulaşılmayan cover 6)
> Issue: #611
> Tarih: 2026-12-07
> Etkilenen: `crates/volt-driver/src/verify.rs` (görev döngüsünün cover kolu; YENİ: `reached_cover_lines`, `prop_at`, `covers_at`; `failed_prop` `prop_at`'i kullanır; `unreached_cover_diagnostic` kontratı alır), `crates/volt-driver/src/verify_report.rs` (`ModuleOutcome::not_reached` listeye döndü, YENİ: `ModuleOutcome::reached`, `label_of`; `prop_status`, `summary_block`), `crates/volt-driver/tests/verify_report_tests.rs`, `CHANGELOG.md`; spec `cli-contract.md` §8a için yama bakımcıda
> DOKUNULMADI: sby görev dosyası (`.sby`) ve SVA, `interpret_sby_output` ve `verify_depth::settle` (ikisi de ulaşılmayan satırların tamamını zaten tutuyordu), çıkış kodları ve öncelikleri, `modules[].status`, ilerleme satırı, `--fail-fast` ve `-j`, iz dosyaları, tanı kodları ve metinleri, `docs/spec/`, kitap

## Sorun

`volt verify --mode cover` bir modülde birden çok ulaşılmayan cover
olunca yalnız birini raporluyordu (0.1.14, `05c1f95a`; Docker'daki
`hdlc/formal:all`, SBY 0.36):

```volt
module C2 {
    in  clk : clock
    in  a   : bool
    out q   : bool
    reg r : bool = false
    reg s : bool = false
    on clk {
        r <= r && a
        s <= s
    }
    q = r
    cover: r        // ulaşılamaz
    cover: s        // ulaşılamaz
    cover: a        // ulaşılır
}
```

`--depth 8` ile sby'nin günlüğü üç cover'ın üçünü de bildirir:
`Reached cover statement in step 2 at C2: c.sv:44...` ve iki
`Unreached cover statement at C2: c.sv:36...`, `c.sv:40...`. Volt
yalnız ilkine (`C2.cov_0`) E5001 veriyordu; `C2.cov_1` tanısızdı. Aynı
dosyadaki C3 (bir ulaşılan, iki ulaşılmayan cover) ile özet `Result 2 of
6 properties failed` diyordu: dört cover ulaşılmamışken başarısız MODÜL
sayısı "properties" diye yazılıyordu. `--format json`'da modülün öteki
cover'ları, ulaşılanlar da, `unproven`'dı. Çıkış kodu doğruydu (6) ve
modül başarısız görünüyordu: sessiz yanlış değil, eksik rapor.

Yerleşik primitiflerle önemi büyür: primitifin ulaşılmayan otomatik
cover'ı SV'de kullanıcının cover'larından önce gelir; tek E5001 primitifi
adlandırır, kullanıcının ulaşılmayan cover'ı görünmez. Kullanıcı bir
cover'ı düzeltir, yeniden koşar, sıradakiyle karşılaşır.

Bilgi kaybı raporda: `interpret_sby_output` ulaşılmayan bütün satırları
tutuyordu (`SbyFailure::unreached`) ve `verify_depth::settle` ADR-0086
ayrımından sonra gerçek olanları tutuyordu; görev döngüsünün cover kolu
tek tanıyı `failure.sv_line`'dan yazıyor, `summary_block` modül sayıyor,
`prop_status` adı geçmeyen her kontratı `unproven` yapıyordu.

ADR-0055 §6 `unproven`'ı "aynı modülde başka ihlal, BMC o döngüde
durdu" diye tanımlar ve "Sınırlar" çoklu E5001'i dışarıda bırakır: ikisi
de BMC içindir. Cover kipinde SymbiYosys durmaz; her cover'ın sonucunu
bildirir.

## Karar

### 1. Ulaşılmayan her cover kendi E5001'ini alır

Cover kipinde bir görevin başarısızlığı ulaşılmayan cover'lardan
geliyorsa (ADR-0165'in koşulu: sby'nin ilk başarısızlık satırı bir
`Unreached cover statement` ve bir cover'a eşleniyor), ADR-0086'nın
ayrımından sonra kalan her ulaşılmayan cover için bir E5001 yazılır.
Sıra üretilen SV'deki satır sırasıdır (sby ulaşılmayanları kendi
sırasıyla, koşunun sonunda listeler; SV sırası belirlenimlidir ve modül
içinde kaynak sırasıdır). Her tanı #107'deki gibidir: `cover not
reached`, etiket `not reached within depth N`, aynı `reason` ve `help`;
otomatik kontratın köken notu ve ADR-0097'nin örnek etiketi her tanıya
ayrı uygulanır. Aynı satırı iki kez bildiren sby tek tanı verir.

### 2. JSON'da ulaşılan cover `pass`

Aynı görevde sby'nin `Reached cover statement` dediği cover'ın
`properties[].status`'u `pass`'tir; görevin `modules[].status`'u `fail`
kalır. Ulaşılmayan her cover `fail`'dir. sby'nin hakkında bir şey
demediği kontrat (aynı görevdeki bir `assert` ya da `invariant`) bugünkü
gibi `unproven` kalır: günlük onun için bir sonuç satırı taşımaz ve bu
ADR cover kipinde `assert`'in anlamını yeniden tanımlamaz. ADR-0086'nın `needs-depth` (+ `min_depth`) ve `not-reached`
durumları değişmez.

### 3. Özet başarısız özellik sayar

`Failures:` listesinde ulaşılmayan her cover bir satırdır
(`C2.cov_1  E5001 cover not reached within depth 8`). Özetin
`Result F of N properties failed` satırında F başarısız ÖZELLİK sayısıdır:
karşı örnekli görev bir (BMC ilk ihlalde durur), ulaşılmayan cover'lı
görev ulaşılmayan cover sayısı kadar. C2/C3 için `Result 4 of 6
properties failed`.

### 4. Değişmeyenler

- BMC ve prove: ilk ihlal ya da tümevarım izindeki kontrat tek E5001 /
  E5002'dir, aynı modülün öteki kontratları `unproven` (ADR-0055 §6).
- Cover kipinde bozulan `assert` / `invariant` "contract violated" ve
  karşı örnekle kalır (ADR-0165); görevin cover'ları o durumda
  `unproven`'dır.
- Çıkış kodu (6) ve öncelikleri, ilerleme satırı (`FAIL`), `--fail-fast`
  (sby'nin `DONE (FAIL)` satırında durur; biten görevin bütün satırları
  okunmuştur), `-j` (rapor kaynak sırasında), tanı kodu ve metni.
- İzler: cover kipinde Volt iz kopyalamaz. sby ulaşılan her cover için
  çalışma dizinine bir iz yazar (`<iş>_<görev>/engine_0/trace<N>.vcd`);
  ulaşılmayan cover'ın izi yoktur. Bu ADR iz kopyalamayı ve izleri
  cover'lara bağlamayı eklemez.

## Sınırlar

- Ulaşılan cover'ın izi `build/formal/` köküne kopyalanmaz ve JSON'da
  adlandırılmaz; `sby`'nin çalışma dizininde kalır.
- `pass` sby'nin `Reached cover statement` satırından okunur; satır
  biçimi değişirse cover `unproven` görünür (yanlış `pass` değil).
- Cover kipinde `assert` ile ulaşılmayan cover'ın birlikte bozulduğu
  görev, ilk başarısızlık `assert` ise #1'deki koşulu sağlamaz: tek
  "contract violated" yazılır (bugünkü davranış).

## Ölçütler

- Issue #611'in C2/C3 tasarımı (sahte sby, gerçek SBY 0.36 satırlarıyla):
  dört E5001 (kaynak satırları 12, 13, 24, 25), `Failures:`'ta dört
  satır, `Result 4 of 6 properties failed`, JSON `fail, fail, pass,
  pass, fail, fail`. Testler `crates/volt-driver/tests/verify_report_tests.rs`
  (`every_unreached_cover_gets_its_own_e5001`,
  `reached_covers_pass_and_every_unreached_cover_fails_in_json`); gerçek
  sby ile `real_sby_reports_every_cover_of_c2_and_c3` (araçlı iş).
- ADR-0086: derinliği yetmeyen otomatik sayaç cover'ı not ve
  `needs-depth` kalır; yanındaki iki ulaşılmayan kullanıcı cover'ı iki
  E5001 (`auto_cover_notes_stay_next_to_several_unreached_user_covers`).
- #107'nin testleri ve BMC / prove testleri değişmeden geçer.
