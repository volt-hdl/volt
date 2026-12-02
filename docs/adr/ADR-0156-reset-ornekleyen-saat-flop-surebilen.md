# ADR-0156: Reset Örnekleyen Saat Flop Sürebilen Saattir — `sync()`'in Yakalama Saati Sayılır, Açıklama, Atama ve Kenarsız Saat Sayılmaz; Kenarsız Saate Ham Reset Zinciri E3016

> Statü: Uygulandı — 2026-12-01; Karar 1'in "Volt modülüne bağlama, çocuk saati kullanmasa da" kolu, iç örnekleyicisi olan çocukta: ADR-0158 (2026-12-02)
> İlgili: ADR-0065 (R5/R5' bu ADR'nin saydığı saatlerle çalışır; §2'nin bırakma zinciri kenarsız saatte E3016), ADR-0150 (Karar 3'ün "giriş saat portu kullanılıyorsa flop sürebilir" cümlesi "flop sürebilen kullanım" diye okunur: onayda ADR-0150'nin statüsü bu cümle için ADR-0156'yı adlandırır), ADR-0153 (yakalama saati alan çıkarımında hesaplanır; reset paylaşımı onu `DomainResult::sync_capture_clocks`'tan okur), ADR-0152 (C2 son güvencesi iki alanlı paylaşımı volt-hir'e bırakır; çocuk konumundaki yakalama saati artık volt-hir'de yakalanır), ADR-0098 (E3016'ya yeni kullanım: kenarsız saatte ham reset zinciri), ADR-0137 (kural volt-hir'de tek fonksiyonda; sv-emit kopyası ve çağıranları değişmez), ADR-0158 (Karar 1'in "Volt modülüne bağlama" kolu iç örnekleyicisi olan çocukta çocuğun özetiyle okunur; onaylanırsa bu kol için bu ADR'nin statüsü ADR-0158'i adlandırır)
> Issue: #531, #512, #521
> Tarih: 2026-12-01
> Etkilenen: `crates/volt-hir/src/domain/mod.rs` (YENİ: `DomainResult::sync_capture_clocks`, `sync_dest_clocks`; `ModuleClock::def`), `crates/volt-hir/src/domain/module.rs`, `crates/volt-hir/src/domain/sync.rs` (`sync_domain`, `check_sync_capture`), `crates/volt-hir/src/domain/rdc/facts.rs` (`clock_facts`, `ClockFact::drives`, YENİ: `ClockFact::edgeless`, `flop_clock_sites`; KALDIRILDI: `assign_targets`), `crates/volt-hir/src/domain/rdc/converge.rs` (YENİ: `child_auto_reset_binding`), `crates/volt-hir/src/domain/rdc/edgeless_chain.rs` (YENİ), `crates/volt-hir/src/domain/rdc/mod.rs`, `crates/volt-sv-emit/src/reset_sync.rs` (`synchronizer_block`), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E3016 notu), `crates/volt-driver/tests/reset_sampler_tests.rs` (YENİ), `crates/volt-driver/tests/capture_clock_parity_tests.rs` (YENİ), `crates/volt-driver/tests/seeded_bug_tests.rs`, `crates/volt-driver/tests/seeded_bugs/specials.rs`, `crates/volt-driver/tests/divergence_triage_tests.rs`, `crates/volt-hir/tests/clock_identity_tests.rs`, `crates/volt-hir/tests/rdc_tests.rs`, `crates/volt-hir/tests/domain_tests.rs`, `tests/ui/fail/389_capture_clock_shared_async_reset.volt` (YENİ), `tests/ui/fail/390_edgeless_raw_reset_chain.volt` (YENİ), `tests/real_bugs/531_capture_clock_reset_sampler.volt` (YENİ), `tests/real_bugs/521_edgeless_raw_reset_chain.volt` (YENİ), `tests/real_bugs/204_field_init_shorthand.volt`, `tests/ui/pass/13_cdc_correct_bridge.volt`, `tests/ui/pass/148_clockless_child_annotated_output.volt`, `tests/fixtures/parity/p24_sync_src_width.volt`, `tests/suggestions/` (on `E3001`/`E3012` fikstürü), `book/src/limitations.md`, `CHANGELOG.md`

## Sorun

"Bu otomatik reset portunu hangi saatler örnekliyor?" sorusunun cevabı
reset paylaşımının (ADR-0065 R5: async E3003, R5': sync W3010) girdisidir.
Spec (`domain-inference.md` K8c) cevabı "reset'li ve **flop sürebilen**
saat portları" diye verir. volt-hir'in kuralı (`rdc/facts.rs`
`clock_facts`, `ClockFact::drives`) bundan iki yönde sapıyordu:

- **Flop sürmeyen saati sayıyordu (#512).** Giriş saat portunun her
  kullanımı (reset taşımayan bağlamalar dışında) sayılıyordu: bir saat
  çıkış portuna atama (`co = b_clk`) ve yalnız bir açıklama (`in x : bool
  @b_clk`) da. Register'larının hepsi `a_clk`'te olan iki async alanlı
  modül yanlış E3003 alıyordu. Kenarsız alanın (`clock = none`) saati de
  sayılıyordu: bir çocuğa bağlanınca yanlış W3010 (b17, `tests/ui/fail/386`).
- **Flop süren saati saymıyordu (#531, sessiz yanlış, en az 0.1.7'den
  beri).** `in d : bool @A`, `q = sync(d, b_clk)`: kaynak önce `A`'nın
  modüldeki ilk saat portunda (`a_clk`) yakalanır (`sync_d_src`, ADR-0054,
  ADR-0153), aşamalar `b_clk`'tedir. `a_clk`'in kaynakta başka kullanımı
  yoksa sayılmıyordu: yakalama register'ı ile aşamalar aynı otomatik `rst`'yi
  senkronizörsüz paylaşıyordu, tanı yoktu (async'te yalnız W3009). Çocuk
  konumunda da (d19): ebeveyn ham reset'liyse çocuğun yakalama register'ı
  `b_clk`'in zinciriyle bırakılıyordu; ADR-0152 C2 son güvencesi iki
  alanlı paylaşımı tasarım gereği volt-hir'e bırakır.

İkisi aynı fonksiyonun iki yönü. #512'yi tek başına daraltmak (açıklama
kullanımını saymamak) #531'in `@a_clk` biçimini (d15) de sessizleştirirdi:
d15'in bugünkü E3003'ü yalnız açıklama sayıldığı için geliyordu.

Ayrıca (#521): ham reset portlu bir modül, reset'li bir `clock = none`
alanının saatini otomatik reset'li bir çocuğa bağlayınca sv-emit o saate
bırakma zinciri üretmeye kalkıyor ve `DomainInfo::flop_edge`'in
`unreachable!`'ına düşüyordu (`volt check` ve `volt build`, çıkış 101).
Çökmeden önce hiçbir denetim kenara bakmıyordu.

## Karar

### 1. Reset örnekleyen saat flop sürebilen saattir (Q1)

`ClockFact::drives` "her kullanım eksi istisnalar" yerine bir olumlu
listeden hesaplanır. Bir saat portu şu kullanımlardan biriyle flop sürer:

- `on saat` / `on saat.reset` tetikleyicisi, `reg(saat)`;
- reset taşıyan bir örnek bağlaması: Volt modülüne bağlama (çocuk saati
  kullanmasa da; sv-mapping.md §7.1, tutucu) ve flop'larını reset'leyen
  yerleşik saat portu; extern örneği ve `AsyncDualPortRam.wr_clk` reset
  taşımaz (bugünkü `reset_free_bindings` aynen);
- `sync(_, saat)` / `sync3(_, saat)`'in hedefi (aşamalar);
- bir `sync()` kaynağının **yakalama saati** (Karar 2).

Kenarsız alanın saati (`clock = none`) hiçbir zaman flop sürmez (E3016,
ADR-0098). Bir açıklamada geçmek (`@saat`), bir saat çıkış portuna
atanmak (`co = saat`, `cout = p.c0`; ADR-0150 kural 2'nin çıkış kuralı da
bu listeyle aynı sonuca varır) ve yalnız kontratları örneklemek flop
sürmez: SVA flop değildir, `disable iff` reset'i asenkron okur. Kural
`facts.rs`'te tek yerdedir (`flop_clock_sites` ve `clock_facts`); R5/R5'
(`share.rs`) ve `reset_samplers` onu değişmeden okur. R6 (`converge.rs`
`chain_used`), W3009'un saat seçimi ve W3011 (`ClockFact::used`, her
kullanım) değişmez.

### 2. Yakalama saati alan çıkarımından gelir (ADR-0137, ADR-0153)

Alan geçidi `sync()` kaynağının yakalama saatini zaten hesaplıyordu
(`domain/sync.rs` `check_sync_capture`, E3016 için). Sonuç
`DomainResult::sync_capture_clocks`'a (saat portu tanımları) yazılır;
hedef saatler `sync_dest_clocks`'a. RDC ikisini okur, yeniden hesaplamaz.
Kural ADR-0153 A2a'dır: kaynak açıklamalı bir portsa, alanının modüldeki
ilk saat portu; o saat hedef saatse yakalama yoktur.

hir her `sync()` çağrısının yakalama saatini kaydeder; sv-emit'in o
köprüyü kurup kuramadığına (E0003: ifade içinde `sync()`, indeksli hedef,
port olmayan saat argümanı) bakmaz. sv-emit'in E0003 koşullarını hir'e
kopyalamak ADR-0137'ye aykırıdır; o tasarımlar zaten reddedilir.

### 3. Kenarsız saate ham reset zinciri E3016'dır (R1)

RDC geçidinde (`rdc/edgeless_chain.rs`): bir saat ham portla
besleniyorsa, alanı kenarsızsa ve saat bir Volt modülü örneğinin otomatik
reset'li saat portuna bağlanıyorsa (zincir çıkışı o porta gider:
`converge.rs` `child_auto_reset_binding`, sv-emit `parent_synced_reset`
ve volt-ast `chain_consumed`'un çocuk yolu) E3016 verilir. Zinciri
tüketen öteki yerler (`on`, `sync()`, yerleşik primitif, kontrat) kenarsız
saatte zaten alan çıkarımından E3016 alır (ADR-0098 eki 2); burada
yinelenmez.

```
error[E3016]: raw reset 'rst' would be released on clock 'nclk' of domain 'N', which has no clock edge
  label: 'nclk' carries the reset of 'rst' to the automatic reset of '_nc' in 'c'
  label: @N has a reset and 'clock = none'
  = reason: a raw reset is released through two flip-flops on each clock whose registers it
    resets; 'clock = none' declares a domain without a clock edge, so there is no edge to
    release the reset on
  = help: add 'reset = none' to domain N: a clock without an edge clocks no register, so it
    needs no reset; if the domain should clock registers, give it an edge instead: clock = posedge
```

Alanın `reset` ayarı yazılmışsa help "set 'reset = none' in domain N, in
place of its reset setting" der. Makine önerisi yoktur (metin; ADR-0125
§4'ün help kodu testi `reset_sampler_tests`'te: help uygulanınca tasarım
tanısız derlenir).

sv-emit'te `synchronizer_block` kenarsız saatte `None` döner
(savunmacı). Zincir üretimine iki yol gider: `chain_consumed` ve
`chain_referenced`. Tüketildiği her biçim ön uçta E3016'dır; E3016 bir
hata olduğundan üretim başlamaz.

### 4. Testler

- `tests/real_bugs/531_capture_clock_reset_sampler.volt` (`//~ E3003`,
  `//~ W3010`: async ve senkron iki modül; real-bug koşucusu bir issue
  için tek dosya kabul eder) ve `521_edgeless_raw_reset_chain.volt`
  (`//~ E3016`); `tests/ui/fail/389` (#531 async biçimi, E3003) ve `390`
  (E3016).
- `reset_sampler_tests`: d16 (E3003), d18 (W3010), d19 (çocukta E3003),
  d15 ve d17 (E3003 kalır), #512 biçimleri d01, d03, d08 (E3003/W3010 yok),
  b17 (W3010 yok), kontrat saati (tanı yok), b08 ve b10/b13 biçimleri
  (E3016; help uygulanınca temiz), b09 (temiz). Düzeltilen üç korpus
  dosyası ham reset portu olmadan W3010 alır; ham portla her saat kendi
  zinciriyle bırakılır (SV'de ADR-0065 §2 ve ADR-0054'ün adları).
- `capture_clock_parity_tests`: hir'in yakalama saati ile sv-emit
  `sync_capture_clock`'unun seçtiği saat aynı: elle hesaplanmış dokuz
  biçimde ve gölge korpusunda (`shadow_corpus`, derlenen ve `sync` geçen
  69 birim, 13 yakalama register'ı).
- #531'i sabitleyen eski testler düzeltildi: `rdc_tests`'in
  `unused_clock_does_not_count_as_a_second_domain`'ı ui/pass/13 desenini
  "flop'suz saat" sayıyordu; şimdi gerçekten kullanılmayan bir saatle
  W3009'u, yeni `capture_clock_counts_as_a_second_domain` aynı deseni
  E3003 olarak sınar. Aynı desenin fikstürleri (`clock_identity_tests`'in
  `CROSS`'u, `divergence_triage_tests`'in `LEAVES`'i) W3010 bekler;
  `domain_tests`'in K9 köprüsü ham reset portu alır.
- Tohumlanmış hata (ADR-0113): yeni tür `rdc.capture-clock-shared-reset`
  (pass/13'ün ham reset'i düşer, alanlar async: E3003); `rdc.drop-raw-reset`
  üç yeni mutantını (pass/13, pass/148, p24) W3010 ile sınıflar.

## İlke denetimi

1. **Beyan (İ1):** yeni yazım yok.
2. **Çıkarım (İ2):** yakalama saati alan çıkarımından okunur; kural spec
   K8c'nin "flop sürebilen" ölçütüne çekilir. Spec'e K8c'yi açan bir cümle
   ve sv-mapping §7.1'e iki bilgi notu önerilir (yama ayrı; spec bu PR'da
   değişmez).
3. **Anlam değişikliği (İ3):**
   - **Üretilen SV değişmez** (sv-emit'in kuralına dokunulmaz). Değişmeyen
     girdilerde SV aynıdır; SV'si değişen dosyalar yalnız ham reset portu
     eklenen test dosyalarıdır (`pass/13`, `pass/148`, `parity/p24`,
     `tests/suggestions`'ın on fikstürü): her saat kendi zincirini alır.
   - **Önce kabul edilen girdi E3003/W3010 alır (#531):** sessiz yanlış
     düzeltmesi (ADR-0100 §4). Depoda `pass/13`, `pass/148` ve `p24`
     (ham reset portuyla düzeltildi, temiz kalır; eski hâllerinin W3010
     aldığı `reset_sampler_tests`'te), `parity/p01` ve `p19` (E0003'ün
     yanına W3010; bakımcı kararı). `examples/`, şablonlar ve kitabın
     blokları değişmez.
   - **E3001/E3012'nin `sync()` önerisi** kaynağın saati başka flop
     sürmüyorsa ilk flop'u (yakalama register'ı) o saate koyar: otomatik
     reset'li tasarımda düzeltme uygulanınca W3010 (async'te E3003) gelir.
     0.1.9'da aynı düzeltme bu paylaşımı sessizce kuruyordu. On öneri
     fikstürü ham reset portu aldı; önerinin kendisi bu ADR'de değişmez
     (Sınırlar).
   - **#512 biçimleri E3003/W3010'dan kurtulur:** önce reddedilen girdi
     kabul edilir (yanlış tanı düzeltmesi). `tests/real_bugs/204` ve
     `tests/ui/fail/386`'nın W3010'u gider.
   - **Çökme tanıya döner (#521):** önce çöken girdi E3016 alır; önce
     kabul edilen hiçbir girdi reddedilmez.
   - Yeni tanı kodu, yazım ya da kısıt biçimi yok → son hane (v0.1.10).
     CHANGELOG'da üç "Davranış değişikliği".
4. **Niyet tahmini (İ4):** derleyici yakalama saatini tahmin etmez; alan
   çıkarımı bilmiyorsa (kaynak açıklamasız, alanında saat yok) saat
   kaydedilmez.

## Doğrulama

Bkz. pull request: komutlar, çıkış kodları ve CI logları orada. Özet:

- **Ölçüm (main `f1f96739`):** karar belgesinin d08, d15–d19, b08, b17
  sonuçları aynı.
- **Çıktı karşılaştırması:** main ve dalın ikilileri 911 ortak girdide
  (dalın dört yeni dosyası ayrı)
  (`tests/ui/pass`, `tests/ui/fail`, `tests/real_bugs`, `tests/fixtures`
  ve parity, proje olarak `examples/`, şablonlar, kitabın 31 `volt`
  bloğu; `volt check` ve `volt build --emit=sva,sdc,xdc`): çıkış kodu
  farkı yok; tanı farkı `parity/p01`, `p19` (+W3010), `real_bugs/204`,
  `ui/fail/386` (−W3010) ve ham reset eklenen üç dosyada (yalnız satır
  kayması); üretilen dosya farkı yalnız o üç dosyada.

## Sınırlar

hir ile sv-emit'in "reset örnekleyen saat" kuralı hâlâ iki yerdedir
(sv-emit `reset_sync::samples_reset`, ADR-0152 C1; çağıranları ADR-0137
izin listesinde). Bu ADR'den sonra ayrıştıkları biçimler (dalda ölçüldü):

- **Yakalama saati.** sv-emit saymaz. d19'un senkron reset'li biçiminde
  çocuk W3010 alır, ama ebeveyn çocuğa yine `b_clk`'in zincirini bağlar
  (`.rst(rst_sync_b_clk_stage1)`): yakalama register'ı `b_clk`'in
  zinciriyle bırakılır. Sessiz değildir (W3010); async biçim E3003 ile
  durur.
- **`sync3` hedefi.** sv-emit'in `synced_to`'su yalnız `sync`'e bakar,
  hir ikisine de (bu ADR'den önce de). Çocukta iki alan olduğunda hir
  E3003/W3010 verir; ayrışma sessiz değildir.
- **Kenarsız saat.** sv-emit `samples_reset` kenara bakmaz; hir saymaz.
  Kenarsız saatin zincirinin tüketildiği biçim E3016'dır (Karar 3).
- **Aynı kalanlar:** açıklama ve saat çıkışına atama ikisinde de sayılmaz;
  çocuğa bağlanıp çocukta kullanılmayan saat (d10, `c02`) ikisinde de
  sayılır (tutucu, sv-mapping.md §7.1); kontratlar ikisinde de sayılmaz.
- **Ölü zincir** (d12) ve d04'ün iki zinciri sv-emit'tedir.

Bu ayrışmalar sv-emit kuralı RTL IR'den okuyunca kapanır (C3, #522,
v0.2.0). Q2'nin SV yarısı (sv-emit'in çocuk zinciri seçimine yakalama
saatini eklemek) kabul edilen bir tasarımın SV'sini değiştirir: ADR-0100
§1'e göre orta hane, v0.2.0.

- **E3001/E3012 önerisi** otomatik reset'li tasarımda #531 biçimini kurar
  (İlke denetimi 3); önerinin ham reset portunu da söylemesi ayrı iştir.
- **ADR-0153'ün `has_reset` satırı** (kısıt modeli ve sv-emit saat
  portunun reset'ini açıklama metninden okur) değişmez; C3'e bağlı.
- **Kenarsız alanın anlamı** (`clock = none` ⇒ etkin reset yok, otomatik
  port yok; #521 R2, #435 D1) v0.2.0'a kalır: o, kabul edilen bir
  tasarımın SV arayüzünü değiştirir.

## Reddedilenler

- **#512'yi tek başına daraltmak** (yalnız açıklama ve atama sayılmasın).
  d01, d03, d08'i düzeltir ama #531'i açık bırakır ve d15'in bugün
  açıklama sayıldığı için gelen doğru E3003'ünü kaldırır: `@a_clk`
  biçimi de sessizleşir.
- **Q2'nin SV yarısı:** "flop sürebilir" kuralını volt-ast'te tek
  fonksiyona koyup sv-emit'in çocuk zinciri seçimini de değiştirmek.
  Kabul edilen (W3010'lu) bir tasarımın SV'si değişir; son hanede değil
  (ADR-0100 §1), v0.2.0.
- **Q3 / C3 (#522):** sv-emit'in reset örnekleyen saatleri RTL IR'den
  okuması. Hir'den sv-emit'e kanal gerekir (ADR-0062 Karar 4); büyük,
  v0.2.0.
- **Kontrat saatini saymak** (`chain_consumed` kontratlı modülün zincirini
  tüketilmiş sayar). SVA flop değildir; sayılsaydı yalnız kontratları
  örnekleyen bir saat yeni W3010 getirirdi (ölçüldü), spec K8c'nin
  ölçütüyle çelişirdi.
- **R1'i yalnız sv-emit'te yapmak** (zincir üretmemek). Çocuğun otomatik
  reset'i ebeveynin otomatik portuna düşer: E4011 ya da ad çakışması;
  yanıltıcı (karar belgesi R3).
