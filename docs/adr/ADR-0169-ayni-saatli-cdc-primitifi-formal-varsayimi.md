# ADR-0169: İki Saati Aynı Saate Bağlı CDC Primitifinin "İz Ortasında Reset Yok" Varsayımı O Saatin İlk Kenarından Sonra Başlar (#612)

> Statü: Uygulandı — 2026-12-07
> İlgili: ADR-0166 (Karar 3'ün kapısını tek saat portlu modüldeki çift saatli primitife taşır; ADR-0166 o durumu "değişmez" diye kapsam dışı bırakmıştı), ADR-0027 (çift saatli primitiflerin "iz ortasında reset yok" varsayımı aynı saatte de korunur)
> Issue: #612
> Tarih: 2026-12-07
> Etkilenen: `crates/volt-sv-emit/src/builtin_prim.rs` (`builtin_contracts`: kenar varsayımı her durumda düzeneğe bırakılır), `crates/volt-sv-emit/src/sva.rs` (`reset_hold`: tek saatli modülde kapı o saatin bayrağıdır), `crates/volt-sv-emit/src/lib.rs` (`Emitter::formal_multiclock` kalktı), `crates/volt-sv-emit/tests/same_clock_cdc_formal_tests.rs` (YENİ), `crates/volt-sv-emit/tests/multiclock_reset_formal_tests.rs` (bir test düzeltildi), `crates/volt-driver/tests/verify_same_clock_cdc_tests.rs` (YENİ), `CHANGELOG.md`; spec `cli-contract.md` §8a için yama bakımcıda
> DOKUNULMADI: üretilen SV (`volt build`), `--sva inline|separate` ve simülasyon izleyicilerinin çıktısı, iki ya da daha çok saat portlu modülün formal SV'si, CDC primitifi (iki saati aynı porta bağlı) olmayan tek saatli modülün formal SV'si, `.sby` dosyaları, tanı kodları, `docs/spec/`

## Sorun

`HandshakeSync`, `PulseSync` ve `AsyncFifo`'nun iki saat portu aynı saate
bağlanabilir (`src_clk: clk, dst_clk: clk`); `volt check` ve `volt build`
bunu kabul eder. Modülün tek saat portu vardır; `volt verify`'ın görevi
`multiclock off` ile koşar ve her BMC adımı bir saat kenarıdır.

Primitifin formal kontratları (ADR-0027) iki varsayım yazıyordu:

```systemverilog
    initial assume (rst);
    always @(posedge clk) assume (!(rst)); // formal: no mid-trace reset
```

Tek saatli modelde 0. adım da bir kenardır: ikinci satır 0. adımda
birincisiyle çelişir. sby `Assumptions are unsatisfiable! Status:
PREUNSAT` ile durur, hiçbir kontrat denetlenmez. ADR-0166 iki saatli
modülde aynı varsayımı tutma bayraklarıyla kapıladı (Karar 3) ve tek
saat portlu modüldeki çift saatli primitifi "değişmez" diye kapsam dışı
bıraktı; `builtin_contracts`'ın yorumu çelişkiyi anlatıyor, ama kapısız
satır yalnız iki saatin aynı porta bağlı olduğu bu durumda kalıyordu.

### Ölçüm (main `f2ebbf52`)

Volt 0.1.14, `volt verify` Docker arka ucuyla (`hdlc/formal:all`),
derinlik 20. Modüller: `A1` HandshakeSync, `A2` AsyncFifo, `B1`
PulseSync otomatik `rst` ile; `A3` HandshakeSync, `A4` PulseSync, `B2`
AsyncFifo ham `in rst : reset(sync, active_high)` portuyla (koşul
bırakma zincirinin çıkışı `rst_sync_clk_stage1`); `A5` aynı
HandshakeSync iki ayrı saatle (denetim).

| Modül | bmc | cover |
|---|---|---|
| A1, A2, A3, A4 | araç hatası (`PREUNSAT`), çıkış 3 | primitifin her cover'ı E5001, çıkış 6 |
| B1, B2 | araç hatası (`PREUNSAT`) | primitifin her cover'ı E5001 |
| A5 | 0 | 0 |

`volt check` ve `volt build` tanı vermez (PulseSync'te yalnız W3005).
Araç hatası görünürdür; sessiz yanlış değildir. Cover kipinin E5001'i
("no input sequence that keeps the 'requires' and 'assume' contracts
reaches this condition") nedeni söylemez.

## Karar

Yalnız `volt verify`'ın düzeneğinde (Immediate SVA): çift saatli bir
primitifin "iz ortasında reset yok" varsayımı her durumda düzeneğe
(`Emitter::reset_hold`) bırakılır ve bir tutma bayrağıyla kapılı yazılır.

- **İki ya da daha çok saat portlu modül:** ADR-0166 Karar 3, değişmeden
  (kapı bütün bayrakların `||`'si).
- **Tek saat portlu modül** (primitifin iki saati aynı port): kapı o
  saatin kendi bayrağıdır. Bayrak ADR-0166'nın ve ADR-0163'ün bayrağıdır
  (`hold_flag`): başta 1, saatin ilk flop kenarında 0; adı
  `volt_reset_hold_<saat>`, çakışırsa `fresh_helper` sonuna `_2`, … ekler.
  Bir örneğe giden ham port (ADR-0163) aynı bayrağı okur; bayrak bir kez
  bildirilir.

```systemverilog
    // formal: no reset after the first edge of 'clk'
    logic volt_reset_hold_clk;
    initial volt_reset_hold_clk = 1'b1;
    always @(posedge clk) volt_reset_hold_clk <= 1'b0;
    always @(posedge clk) if (!(volt_reset_hold_clk)) assume (!(rst)); // formal: no mid-trace reset
```

Ham portla beslenen alanda koşul zincirin çıkışıdır
(`rst_sync_clk_stage1`); `negedge` alanda kenar `negedge`, aktif düşük
reset'te koşul `!rst_n`. Primitifin `initial assume (<koşul>)`'u,
gözlemcileri, kontratları ve `formal init` bloğu değişmez. Blok modülün
düzenek bölümünde, ADR-0166'nın bloğunun yerinde durur; kontrat bloğunda
değil.

Yeni tanı kodu, uyarı, sözdizimi, `Volt.toml` anahtarı ya da komut
seçeneği yoktur.

## Gerekçe

### Neden kapı, neden varsayımı kaldırmak değil

Tek saatli modelde her adım bir kenar olduğundan bayrak yalnız 0.
adımda 1'dir: kapılı varsayım 0. adımda susar (orada `initial assume`
reset'i basar) ve 1. adımdan başlayarak her kenarda reset'i bırakılmış
varsayar. Ortam ADR-0027'nin iki saatli ortamıyla ve ADR-0166'nın
tuttuğu başlangıçla aynıdır: reset başta basılı, sonra hiç basılmaz.

Varsayımı tek saatte kaldırmak (ADR-0166'nın düzeltmeden önceki
yorumundaki "tek alanda kısmi reset zaten imkânsızdır" okuması) ortamı
değiştirirdi: reset iz ortasında serbest olurdu. Primitiflerin gözlemci
register'ları (`p_toggle_d`, `p_req_d`, …) reset almaz; PulseSync'in
`(toggle == toggle_d) || pin_d` kontratı iz ortasındaki bir reset'ten
sonraki ilk kenarda `toggle` sıfırlanmış, `toggle_d` eski değerinde ve
`pin_d` sıfırken bozulur. Bu, tasarımın değil ortamın karşı örneği
olurdu (elle akıl yürütme; ölçülmedi). Kapı ortamı korur ve çelişkiyi
yalnız 0. adımda kaldırır.

### Neden ret ya da uyarı değil

Issue iki yolu açık bırakıyordu: kontratlar denetlenir, ya da `volt
check` aynı saatli CDC primitifini reddeder ya da uyarır (stdlib belgesi
tek saat için `Handshake<T>`'yi gösterir). Ret ve uyarı yeni bir tanı
kodu demektir; son hane sürümünde yeni tanı yoktur (ADR-0100). Aynı
saate bağlı CDC primitifi işlevsel olarak doğrudur (yalnız gereksiz
senkronizör gecikmesi taşır) ve bugün derlenir; düzeltme onun
kontratlarını denetlenebilir kılar. Bir uyarı ileride ayrı bir karar
olabilir.

### Neden tek yer

İki saatli kapı zaten `reset_hold`'daydı. Varsayımı her durumda oraya
bırakmak `builtin_contracts`'taki ikinci yazım yolunu (kapısız satır)
kaldırır; `Emitter::formal_multiclock` yalnız bu seçim için okunuyordu
ve kalktı. Çok saatli modülde `mid_trace` kayıtları ve `reset_hold`'un
yazdığı metin aynıdır.

## Doğrulama

- **Önce düşen, sonra geçen:**
  - `same_clock_cdc_formal_tests` (üretici, 11 test): 9'u main'de düşer
    (üç primitif otomatik reset'le, ham reset, `negedge` ve aktif düşük,
    modül kontratıyla bir bayrak, iki primitifte bir kez, örneğe giden
    ham portla bayrak paylaşımı, ad çakışması); 2'si iki yanda geçer
    (tek saatli `SyncFifo` bayrak almaz; `volt build`, simülasyon ve
    `--sva` çıktıları düzenek almaz). SV metni karşılaştırması bu
    ADR'nin Karar bölümündeki biçim içindir.
  - `verify_same_clock_cdc_tests` (sby, araç işinde zorunlu, 4 test):
    her primitif otomatik ve ham reset'le bmc 0 ve cover 0; negatif
    denetim: her primitifin yanında yanlış bir `invariant` bmc 6 (E5001,
    her iki modülde). Beklenenler tasarımlardan ve kontratlardan elle;
    main'de bmc araç hatası (3), cover 6.
  - Değişen bir mevcut test:
    `multiclock_reset_formal_tests::a_dual_clock_primitive_on_one_clock_keeps_its_assumption`
    kapısız satırı (PREUNSAT'ın nedeni) bekliyordu; adı
    `..._gates_its_assumption_by_its_clock` oldu, kapılı biçimi bekler.
- **Docker ölçümü, dalın ikilisi** (aynı imaj, derinlik 20): yukarıdaki
  tablonun yedi modülü bmc'de 16 özelliğin hepsi doğrulandı (çıkış 0),
  cover'da 16'sı ulaşıldı (çıkış 0; ilk ulaşma: `AsyncFifo` boş 2.,
  `PulseSync` 5., `HandshakeSync` ve `AsyncFifo` dolu 6. adım, A5 10.
  adım, main'le aynı).
- **`verify_same_clock_cdc_tests`'in tasarımları, Docker'da** (test sby
  ister; yerelde sby yok, bu yüzden aynı tasarımlar altı modüllük iki
  dosyada koşuldu):

  | Tasarım | main | dal |
  |---|---|---|
  | üç primitif × iki reset, bmc | araç hatası, "no property was checked", 3 | 14/14 doğrulandı, 0 |
  | aynı, cover | 6 cover E5001, 6 | 14/14 ulaşıldı (2.–6. adım), 0 |
  | negatif denetim (yanlış `invariant`), bmc | araç hatası, 3 | altı `inv_0` E5001 (5.–6. döngü), primitif kontratları geçer; 6 |

- **prove**, yukarıdaki tablonun altı aynı saatli modülü (`--timeout
  120`): main'de `A1` araç hatası, öbür beş görev zaman aşımı (koşu 1140
  s); dalda HandshakeSync ve PulseSync'in dört görevi kanıtlandı,
  AsyncFifo'nun iki görevinde `f_inv_0` E5002 (tümevarım adımı kapanmaz;
  çıkış 7; nedeni ayrıca incelenmedi). Bu sonuç bu ADR'nin değil kontratın sınırıdır ("Sınırlar").
- **Çıktı karşılaştırması** (main ve dalın ikilileri, 586 girdi:
  örnekler proje kökünden 44, şablonlar 8, `tests/ui/pass` 169,
  `tests/fixtures` 256, `tests/real_bugs` 76, kitabın 33 `volt` bloğu):
  `volt check` çıkışı ve tanı kodları, `volt build --single-file
  --emit=sva,sdc` dosyaları, `volt verify --mode bmc` ve `--mode
  cover`'ın yazdığı formal SV ve `.sby`. 112 girdide formal SV var.
  Hiçbir girdinin çıktısı değişmez: depodaki CDC primitiflerinin hepsi
  iki ayrı saate bağlıdır.

## Sınırlar

- **`--sva inline` ve `--sva separate`** (ticari araçlar) düzeneği
  almaz; orada primitifin kapısız varsayımı ADR-0166'daki gibi kalır.
- **Kullanıcı kontratları iz ortası reset'i görebilir:** tek saatli
  modülün kendi kontratları için `initial assume`'dan başka varsayım
  yoktu; modülde aynı saatli bir CDC primitifi olduğunda bu ADR reset'i
  1. adımdan sonra bütün modül için bırakılmış varsayar. Reset'in iz
  ortasında basılmasına dayanan bir kullanıcı `cover`'ı böyle bir
  modülde ulaşılmaz olur; iki saatli modülde (ADR-0166) de böyledir.
- **AsyncFifo prove'da kanıtlanmaz:** `(wbin - rbin) <= DEPTH`
  aynı saatte tümevarımla kapanmadı (E5002); bmc ve cover etkilenmez.
  İki saatli AsyncFifo'nun prove sonucu bu ADR'de ölçülmedi.
- **Aynı saatli CDC primitifi için uyarı yok:** tek saatte
  `Handshake<T>`, `SyncFifo` ya da doğrudan register daha az gecikmelidir;
  derleyici bunu söylemez.
