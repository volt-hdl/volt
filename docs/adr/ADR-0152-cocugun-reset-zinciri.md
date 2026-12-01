# ADR-0152: Çocuğun Otomatik Reset'i Flop'larının Saatinin Zinciriyle Bırakılır — Üretici Bağladığı Zinciri Denetler (E3003)

> Statü: Uygulandı — 2026-11-30
> İlgili: ADR-0065 (§5.2'nin "reset taşımayan bağlamalar" kuralı sv-emit'te de uygulanır: extern örneğinin her bağlaması reset taşımaz; hiç kullanılmayan saat reset örneklemez; §5.1'in anlattığı sessiz RDC hatası için son güvence), ADR-0150 (saat kimliği alandır: aday saatler ve zincirin denetimi alan düzeyinde), ADR-0072 (`chain_referenced` gibi üretimden sonra koşan güvence), ADR-0137 (kural iki yerde: sv-emit kopyasının çağıranı izin listesinde, onu kaldıracak adımla), ADR-0136 (sv-emit volt-hir'e bağlı değil; C3 RTL IR'ye), ADR-0070 (`volt check` ve dil sunucusu üreticiyi çıktısız koşar: E3003'ü ikisi de görür), ADR-0100 (sessiz yanlış düzeltmesi önce kabul edileni reddedebilir; yeni kod ve yazım yok, v0.1.9), ADR-0125 (ne oldu, neden, ne yapabilirsin), ADR-0099 (help'in kodu gidiş-dönüş yapar; kullanıcı metninde ADR ve spec yolu yok), ADR-0113 (tohumlanmış yakın ıska `near.child-clock-to-extern`), ADR-0117 (gerçek hata derlemi: `507_child_reset_chain.volt`), ADR-0156 (C2'nin volt-hir'e bıraktığı iki alanlı paylaşım: çocuktaki yakalama saati artık volt-hir'de sayılır), ADR-0158 ("Sınırlar"daki torun satırı kapanır: C2 çocuğun içindeki saatte çalışan flop'u görür, E4011)
> Issue: #507
> Tarih: 2026-11-30
> Etkilenen: `crates/volt-sv-emit/src/reset_sync.rs` (`reset_free_clock` → `samples_reset`; YENİ: `binding_carries_reset`, `is_extern_target`, `clock_identity`, `ClockId`), `crates/volt-sv-emit/src/instance.rs` (`parent_synced_reset`, `emit_user_instance`; YENİ: `clock_source_text`, `parent_clock_id`), `crates/volt-sv-emit/src/child_reset.rs` (YENİ: `check`), `crates/volt-sv-emit/src/lib.rs` (`Emitter::child_resets`, `emit_unit`), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E3003), `crates/volt-sv-emit/tests/child_reset_chain_tests.rs` (YENİ), `crates/volt-sv-emit/tests/reset_sync_tests.rs`, `crates/volt-driver/tests/child_reset_chain_tests.rs` (YENİ), `crates/volt-driver/tests/lsp_protocol_tests.rs`, `crates/volt-driver/tests/signal_class_callers_tests.rs`, `crates/volt-driver/tests/seeded_bugs/specials.rs`, `tests/ui/fail/384`–`385` (YENİ), `tests/real_bugs/507_child_reset_chain.volt` (YENİ), `CHANGELOG.md`; spec `sv-mapping.md` §7 için yama bakımcıda

## Sorun

Ebeveynde ham reset portu (`in ext_rst : reset(async, active_high)`)
varsa her saate bir bırakma zinciri üretilir (`rst_sync_<saat>_stage1`,
ADR-0065 §2). Çocuğun tek otomatik `rst` portuna hangi zincirin
bağlanacağını sv-emit seçer (`instance.rs::parent_synced_reset`): "reset
örnekleyen" saatlerin port sırasındaki ilki. Hangi saatin reset
örneklediğini `reset_sync.rs::reset_free_clock` söylüyordu ve kuralı
ADR-0065 §5.2'den ve tanı tarafından (`volt-hir` `rdc::facts`) ayrışmıştı:

- extern örneğinin bağlaması `BuiltinPrim::from_name` → `None` ile
  "örnekliyor" sayılıyordu (§5.2: extern'in her bağlaması reset taşımaz);
- hiç kullanılmayan saat de "örnekliyor" sayılıyordu.

Ölçüm (v0.1.9 karar belgesi §6.1, main `5e83b461` ve `4d8105b3`):

| Biçim | 0.1.8 | Doğru |
|---|---|---|
| d01: çocuğun ilk saati kullanılmıyor, flop `cb`'de | `.rst(rst_sync_a_clk_stage1)` | `b_clk`'in zinciri |
| d02: ilk saat yalnız extern'e gidiyor | `.rst(rst_sync_a_clk_stage1)` | `b_clk`'in zinciri |
| d06: flop `ca`'da, `ca` = PLL çıkışı `p.c0`; `cb` (Osc) yalnız extern'e | `.rst(rst_sync_osc_stage1)` | `p.c0`'ın zinciri yok: E4011 (d07 gibi) |

Üçü de tanısızdı: çocuğun flop'u kendi saatine asenkron bırakılıyordu
(ADR-0065 §5.1'in "sessiz RDC hatası"). OpenSTA bu yolu recovery
denetimi olarak MET gösterir (d02: slack 8.90); zamanlama aracı
yakalamaz. Hiçbir denetim SV'nin bağladığı zinciri karşılaştırmıyordu;
ayrışma bu yüzden sessizdi. `reset_free_clock`'un yorumu "`ClockFact::used`
ile aynı kural" diyordu; ADR-0150'den beri tanı tarafı `reset_samplers`'ı
okur.

## Karar

### 1. C1: reset örnekleyen saat ADR-0065 §5.2 ile aynı kuraldır

`reset_sync::samples_reset` (sv-emit'te tek fonksiyon): saat, modülde
`on saat` / `on saat.reset`, `reg(saat)`, flop'larını reset'leyen bir
yerleşik saat portu (`BuiltinPrim::clock_resets_flops`), bir Volt modülü
örneğinin bağlaması ya da `sync(_, saat)` ile kullanılıyorsa reset
örnekler.

- **Extern örneğinin bağlaması reset taşımaz.** Ayrım hedefin `extern
  module` bildirimidir (`is_extern_target`; volt-hir
  `rdc::facts::is_extern_instance`'ın kuralı, sv-emit'in elindeki
  bildirimden; aynı adlı Volt modülü önce gelir, `inst_target_named`'ın
  sırası).
- **Hiç kullanılmayan saat reset örneklemez.**
- Hedefi bulunamayan örnek tutucu biçimde örnekler sayılır (deyim
  sırasında E0003 alır).

`parent_synced_reset` aday saatleri **alan düzeyinde** seçer (ADR-0150
Karar 1: reset paylaşımında saat kimliği alandır): reset örnekleyen bir
saatin alanındaki her saat adaydır, adaylardan ebeveynde ham portla
beslenen ve aynı polariteli bir saate bağlananın zinciri (port sırasıyla
ilki) bağlanır. Hiçbir saat örneklemiyorsa (flop'suz çocuk) bütün saatler
adaydır (ADR-0065 §5.2'nin "aday kalmazsa eski davranış"ı). Zincir
bulunamazsa ebeveynin aynı adlı otomatik portu, o da yoksa E4011
(değişmez).

Saat kimliği (`clock_identity`): anotasyon bildirilmiş bir alansa alan;
modülün başka bir saat portunu anıyorsa (`in cb : clock @ca`) o portun
kimliği; anotasyonsuz port kendi örtük alanıdır (`flop_audit::port_domain`
ile aynı sıra).

Sonuç: d01 ve d02 `.rst(rst_sync_b_clk_stage1)` alır; d06 E4011 alır; d03,
d04 ve d08 değişmez (d04'te iki saat portu da A'dadır, ilk adayın zinciri
kalır).

### 2. C2: üretici bağladığı zinciri denetler (son güvence)

ADR-0072'nin `chain_referenced`'i gibi, bütün modüller üretildikten
sonra (`child_reset::check`, `emit_unit`'in sonunda): her kullanıcı modülü
örneğinde, çocuğun otomatik reset portuna bir ebeveyn zinciri
bağlandıysa

- **çocuğun o portu okuyan flop'larının saatleri** üretilen SV'den
  bulunur: çocuğun gövdesinde portu okuyan her `always_ff` bloğunun saati,
  ve çocuğun portu kendi çocuklarının otomatik reset portuna geçirdiği
  örneklerin (kayıtlardan, özyinelemeli) flop saatlerine bağladığı
  saatler. Seçimi yeniden hesaplamaz; seçimin kuralını kullanmaz.
- Her flop saatine bağlanan **ebeveyn saatinin kimliği** alınır: ebeveynin
  saat portu (`clock_identity`) ya da bir örneğin saat çıkışı (`p.c0`;
  bildirilmiş alanla açıklanmışsa o alan, giriş saatiyle açıklanmışsa
  `@refclk` o girişe bağlananın kimliği; anotasyonsuz ya da sembolik
  çıkış kendi alanıdır, ADR-0150 Karar 2).
- Zincirin saati bu kimliklerin **hiçbiriyle** aynı alanda değilse
  **E3003** (var olan kod) ve bağlantı üretilmez.

Flop saatleri iki ayrı alandaysa (ve zincir birininkiyse) paylaşım zaten
volt-hir'de bildirilir (W3010, async'te E3003); C2 yalnız zincirin hiçbir
flop'un saatine ait olmadığı durumu reddeder. Çocukta portu okuyan flop
yoksa denetlenecek bir şey yoktur.

### 3. Kural iki yerde (ADR-0137)

Reset örnekleyen saat kuralı volt-hir'de (`rdc::facts::reset_free_bindings`,
`ClockFact::drives`, `reset_samplers`) ve sv-emit'te (`samples_reset`)
yaşar; sv-emit volt-hir'e bağlı değildir (ADR-0136) ve tanının sonucunu
okuyamaz. sv-emit kopyasının çağıranı (`instance.rs`
`parent_synced_reset`) ADR-0137'nin izin listesine
(`signal_class_callers_tests.rs`, `ALLOWED_RESET`) nedeni ve onu
kaldıracak adımla girer: C3, sv-emit reset örnekleyen saatleri RTL IR'den
okur (v0.2.0, `docs/design/rtl-ir-taslagi.md`). Listede olmayan yeni bir
çağıran testi düşürür. İki kopya ayrışırsa C2 sessizliği önler.

### 4. Tanı (ADR-0125, ADR-0099)

Yeni kod yok. C2'nin E3003'ü:

```
error[E3003]: reset 'rst' of instance 'fb' is released on clock 'sys_clk', but the registers it resets run on 'pix_clk'
   = reason: a reset release that is synchronous to one clock is asynchronous to another; the registers can leave reset in different cycles or go metastable (recovery/removal violation). The SystemVerilog generator checks the synchronizer it connected against the clocks of the registers and does not generate this connection
   = help: give module 'Fb' a raw reset port and bind the raw reset to it; 'Fb' then adds a reset synchronizer on each of its own clocks:
         in rst : reset(sync, active_high)    (in module 'Fb')
         rst: rst    (in the binding of 'fb')
```

Help ADR-0125'in (a) durumudur: Volt'ta bir yol var. Ham portun türü
çocuğun alanının reset türüdür, bağlanan ad zinciri besleyen ham porttur.
Makine önerisi yoktur (düzenleme iki modüle yayılır). `volt explain E3003`
bu biçimi de sayar.

### 5. Testler

- `tests/real_bugs/507_child_reset_chain.volt` (d02, `//~ PASS`).
- `tests/ui/fail/384` (d06, E4011), `tests/ui/fail/385` (C2'nin E3003'ü,
  §İlke denetimi).
- `crates/volt-sv-emit/tests/child_reset_chain_tests.rs`: d01–d04, d06,
  d08 biçimleri, `reg(cb)` ve alt modül bağlaması, `@ca` anotasyonu,
  PLL çıkışı Osc alanında ve `@refclk` ile; help'in d02'ye uygulanmış
  hâli.
- `crates/volt-driver/tests/child_reset_chain_tests.rs`: d01–d03'te
  düzleştirilmiş netlist'te (Yosys) reset'i bir flop çıkışından gelen her
  flop'un o flop'la aynı saat ağında olması; 384 ve 385'in tek hatası ve
  satırı; help'in 385'e uygulanmış hâli hatasız ve yeni güvenlik uyarısız.
- `child_reset.rs` birim testleri: C1 geri alınmış seçim (d02'ye `a_clk`'in
  zinciri) E3003 alır; torun üzerinden flop saati.
- `lsp_protocol_tests.rs`: dil sunucusu 385'te E3003'ü verir.
- Tohumlanmış yakın ıska `near.child-clock-to-extern` (ADR-0113,
  `pass/85`): çocuğa yalnız extern'e giden, başka alanda bir ilk saat
  eklenir; beklenen tanı yok (çocuğa önce bildirilen saati extern'e bağlamak).

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni yazım yok.
2. **Çıkarım (İ2):** hangi saatin reset örneklediği kaynaktan çıkarılır;
   kural ADR-0065 §5.2'ye ve tanı tarafına yaklaşır.
3. **Anlam değişikliği (İ3):** iki yönde.
   - **Üretilen SV değişir:** d01 ve d02 biçiminde çocuğun `rst`'si
     `b_clk`'in zincirine bağlanır (önce `a_clk`).
   - **Önce kabul edilen girdi reddedilir:** d06 biçimi E4011 alır (d07
     gibi). Ölçümde ikinci bir biçim çıktı: çocukta `reg(sys_clk)`
     bildirilip hiç yazılmıyor, `rst`'yi okuyan tek flop başka saatte
     (`tests/ui/fail/385`). Kural `sys_clk`'i örnekleyen sayar (volt-hir de
     sayar, W3010) ve onun zincirini seçer; 0.1.8 `.rst(rst_sync_sys_clk_stage1)`
     üretiyordu, şimdi C2'nin E3003'ü. Gerekçe ADR-0100'ün sessiz yanlış
     istisnasıdır: önceki çıktı flop'u kendi saatine asenkron bırakıyordu.

   CHANGELOG'da "Davranış değişikliği". Depoda değişen çıktı yok: main ile
   dalın ikilileri 888 girdide (ui/pass 156, ui/fail 373, fixtures 236,
   real_bugs 51, examples proje ve dosya olarak 31, şablonlar 12, kitabın
   29 bloğu) aynı sonucu verir; fark yalnız bu ADR'nin üç yeni dosyasında.
4. **Niyet tahmini (İ4):** derleyici yanlış zinciri "zaten aynı frekansta"
   diye kabul etmez; denetim saat kimliğine bakar.

## Doğrulama

Bkz. pull request (#507): komutlar, çıkış kodları ve CI logları orada.
Özet:

- **Ölçüm (main `4d8105b3`):** d01–d09 karar belgesinin §6.1'iyle aynı.
- **Önce kırmızı (main kaynağıyla yeni testler):** sv-emit d01, d02, d06
  ve `reg(cb)`/alt modül testleri; `child_write_clock_with_an_unwritten_register_is_refused`;
  sürücünün dört testi. Gerçek hata dosyası main'de de `PASS`'tır
  (derlem yalnız tanıları denetler, simülasyon saatleri birlikte sürer);
  dosyayı bekçi yapan C2'dir.
- **C1 geri alınınca (elle, geçici worktree'de):** `volt check` d01, d02
  ve d06'ya C2'nin E3003'ünü verir; `real_bugs` "#507 expect PASS got
  E3003", tohumlanmış derlemde yakın ıska `near.child-clock-to-extern`
  E3003 ile yanlış alarm verir.
- **Netlist (Yosys 0.66, Docker):** d02'nin main çıktısında `b_clk`
  flop'u `a_clk` zinciriyle bırakılıyor, dalda kendi zinciriyle.

## Sınırlar

- **Kural iki yerde yaşamaya devam ediyor** (sv-emit ve volt-hir). Bir
  sonraki ayrışmayı C2 sessiz bırakmaz; tohumlanmış yakın ıska, gerçek
  hata dosyası ve izin listesi korur. Tek kaynak C3'tür (v0.2.0).
- **C2 yalnız üreticide koşar**; volt-hir'de karşılığı yoktur. `volt
  check` ve dil sunucusu üreticiyi çıktısız koştuğu için (ADR-0070) tanıyı
  görür, ancak önceki aşamalar hatasızsa; üreticiyi koşmayan yollar
  (hover, inlay ipuçları, volt-hir'in API'si) görmez.
- **C2 SV metnine bakar:** çocuğun flop saatleri `always_ff` bloklarından
  ve örnek kayıtlarından okunur. Çocuğun portunu bir örnek saat çıkışıyla
  (`q.c0`) çalışan torununa geçirmesi izlenmez (o torunun flop'u sayılmaz;
  yön susmaktır, yanlış alarm değil). Kontratların SVA'sı flop değildir,
  sayılmaz.
- **d04 (aynı alanda iki saat portu):** model iki portu tek saat sayar,
  ilk adayın zinciri kalır; ebeveyn yine port başına bir zincir üretir.
  "Aynı alana iki zincir" tutarlılık notu bu ADR'nin dışındadır.
- **Ölü zincir:** d01 ve d02'de ebeveyn hâlâ `a_clk` için de zincir
  üretir (çocuğun `ca` bağlaması zinciri "tüketiyor" sayılır,
  `volt_ast::reset_chain`); önce `b_clk`'inki ölüydü, şimdi `a_clk`'inki.
  Sayı değişmez.
- **d09** (yalnız çıkış saatine atanan giriş saati, E3003): volt-hir'in
  kuralıdır, bu ADR değiştirmez.

## Reddedilenler

- **C3: sv-emit volt-hir'in `reset_samplers` sonucunu okusun.** Kural tek
  yerde kalır ama hir'den sv-emit'e bilgi taşıyan bir kanal gerekir
  (ADR-0062 Karar 4, ADR-0136). Büyük; v0.2.0, RTL IR'nin göç planına.
- **Yalnız C1.** Bilinen üç biçimi kapatır ama kural iki yerde kalır ve
  bir sonraki ayrışma yine sessiz olur; ADR-0065 §5.2 "iki taraf
  mutasyonla korunur" demişti, korunmamıştı.
- **Yalnız C2.** Yanlış seçimi açık hataya çevirir ama d01 ve d02 gibi
  doğru programları reddeder; seçimi düzeltmez.
- **Port düzeyinde kimlik** (zincir yalnız flop'un kendi saat portununki
  olsun). d04'ü değiştirir ve aynı alanda iki ayrı saat portuyla çalışan,
  ADR-0150'ye göre doğru tasarımları C2'de reddederdi.
