# ADR-0153: `sync()` Kaynağının Saati Alan Çıkarımından Okunur — Kısıt Dosyaları ve Yakalama Register'ı `@saat_portu` Zincirini İzler

> Statü: Uygulandı — 2026-12-01
> İlgili: ADR-0054 ("Sınırlar"daki "`let` kaynaklı `sync()` için kaynak saat sığ izlenir, 8 derinlik" satırı kapanır; yakalama register'ı `sync_<x>_src` kuralı `@saat_portu` yazımına da uygulanır), ADR-0065 (§4.2'nin `T_src`'si kaynak saatin periyodudur: kaynağın saati bilindiği her biçimde `set_max_delay -datapath_only` yazılır), ADR-0150 (saat kimliği alandır: `@a_clk` ve `in c1 : clock @c0` alanlarını K1 zincirinden alır; aynı alandaki saat portlarından ilki alanı adlandırır), ADR-0137 (kural tek yerde: kısıt modeli onu yeniden hesaplamaz; sv-emit'in sözdizimsel kopyasının çağıranları izin listesinde, onu kaldıracak adımla), ADR-0136 (sv-emit volt-hir'e bağlı değil; A2b RTL IR'ye), ADR-0098 (eki 2: kenarsız alanda yakalama flop'u E3016; iki yazım aynı tanıya gelir), ADR-0100 (sessiz yanlış düzeltmesi: üretilen XDC/SDC ve SV değişir; yeni kod ve yazım yok, v0.1.9), ADR-0117 (gerçek hata derlemi: `372_sync_source_clock.volt`, `421_clock_port_annotation.volt`), ADR-0154 (aynı kısıt modelinde hedef adlar: `sync()` köprüsü ve nitelik uçları adları aynı tablodan alır), ADR-0156 (yakalama saati reset paylaşımında da sayılır: alan çıkarımı onu `DomainResult::sync_capture_clocks`'a yazar), ADR-0157 ("Sınırlar"daki "#514 kapanmaz" satırının köprü yarısı kapanır; örnek saat çıkışı kısıt modelinde saattir)
> Issue: #372, #421
> Tarih: 2026-11-30
> Etkilenen: `crates/volt-hir/src/constraints/walk.rs` (`Scope`, YENİ: `Scope::clock_of`, `Collector::def_domain`, `port_domain`, `clock_domain`; `collect_module`, `sync_bridge`; KALDIRILDI: `clock_of_domain`, `driver_clock`, `driver_clock_depth`, `collect_path_names`, `collect_nonblocking_targets`, `collect_if_targets`), `crates/volt-hir/src/constraints/mod.rs` (`collect_constraints`, `check_constraints` `&DomainResult` alır), `crates/volt-hir/src/domain/mod.rs` (YENİ: `DomainResult::resolved_signal`, `var_bindings`; `ModuleClock::annotation` kalktı), `crates/volt-hir/src/domain/module.rs`, `crates/volt-hir/src/domain/sync.rs` (`check_sync_capture`), `crates/volt-hir/src/lib.rs`, `crates/volt-hir/src/pipeline.rs`, `crates/volt-sv-emit/src/sync_capture.rs` (YENİ: `domain_key`, `DomainKey`, `sync_capture_clock`), `crates/volt-sv-emit/src/flop_audit.rs` (`port_domain`, `audit_sync`), `crates/volt-sv-emit/src/lib.rs` (`try_emit_sync_bridge`), `crates/volt-driver/tests/sync_source_clock_tests.rs` (YENİ), `crates/volt-driver/tests/signal_class_callers_tests.rs` (`ALLOWED_CAPTURE`), `crates/volt-driver/tests/sdc_emit_tests.rs`, `crates/volt-driver/tests/seeded_bug_tests.rs`, `crates/volt-hir/tests/ui_semantic_tests.rs`, `crates/volt-hir/tests/constraints_tests.rs`, `crates/volt-sdc-emit/tests/render_tests.rs`, `tests/ui/pass/172_sync_source_clock_forms.volt` (YENİ), `tests/ui/fail/386_edgeless_sync_source_clock_port_annotation.volt` (YENİ), `tests/real_bugs/372_sync_source_clock.volt` (YENİ), `tests/real_bugs/421_clock_port_annotation.volt` (YENİ), `docs/design/tek-yerde-bilgi-envanteri.md`, `book/src/limitations.md`, `examples/sample_link/clocked_top.volt` (yorum), `CHANGELOG.md`

## Sorun

Kısıt dosyaları (`--emit=sdc,xdc`) her `sync()` köprüsünün ilk aşamasına
giden yolu kısıtlar. ADR-0065 §4.2'ye göre XDC'de bu yol `set_max_delay
-datapath_only T_src` alır; `T_src` kaynak saatin periyodudur. Kaynağın
saati yoksa ya da frekansı yoksa `set_false_path` doğru kısıttır
(`cli-contract.md`).

Kısıt modeli kaynağın saatini alan çıkarımından okumuyordu; kaynağın
metnini kendi kuralıyla izliyordu (`walk.rs`, `driver_clock_depth`):

- port ise açıklama metnini saat portlarının açıklama metniyle
  karşılaştırıyordu;
- register ise `on` bloğunun saatini alıyordu;
- `let` ise ifadesindeki ilk saatli sinyali 8 adıma kadar izliyordu.

Alan çıkarımı bu biçimlerin hepsinde kaynağın alanını bilir ve CDC
denetimi onu kullanır. Kısıt modelinin izlemesi şu biçimlerde
bulamıyordu ve köprü `? -> b_clk` yorumu ve `set_false_path` alıyordu;
Vivado yolu hiç zamanlamıyordu (#372, #421):

| Biçim | Kaynak | 0.1.8 XDC |
|---|---|---|
| 9+ `let` | `let l9 = l8 … = r` | `set_false_path -to …` |
| örnek çıkışı | `let so = s.o` | `set_false_path -to …` |
| `wire` + `comb` | `wire w`, `comb { w = r }` | `set_false_path -to …` |
| struct literal `let` | `let lit = P { a: a_r, b: b_r }` | `set_false_path -to …` (her yaprak) |
| `@saat_portu` açıklamalı port | `in d : bool @a_clk` | `set_false_path -from [get_ports d]` |
| `@saat_portu` portu üstüne `let` | `let s = d && true` | `set_false_path -to …` |

`@a_clk` yazımında SV de yakalama register'ı (`sync_d_src`, ADR-0054)
üretmiyordu: `try_emit_sync_bridge` saat portunu yalnız açıklama metni
bir saat portunun açıklamasıyla aynıysa buluyordu. `@A` yazımı yakalama
register'ı alıyordu; aynı alandaki iki yazım farklı donanım veriyordu.

Aynı okuma bir saat portunun alanını da kaybediyordu (#421'e yorum, ek
bulgu E1): `in c1 : clock @c0` için kısıt modeli alanın adını `c0`
sanıyordu. `volt build --emit=sdc,xdc` yanlış `W0022` ("clock port 'c1'
has no frequency") veriyor, `c1` için `create_clock` yazmıyordu; c1'in
flop'ları zamanlanmıyordu, oysa `c0`'ın alanı 100 MHz.

Kural dört yerde hesaplanıyordu (ADR-0137): alan çıkarımı, kısıt modeli,
SV'nin köprüsü ve SV'nin flop denetimi.

## Karar

### 1. A1: kısıt modeli alanı alan çıkarımından okur

`collect_constraints` ve `check_constraints` `&DomainResult`'ı alır. Alan
çıkarımı iki çağrı yerinde de (`analyze_with`, `pipeline`) kısıt
modelinden önce koşar; kısıt modelinin HIR'siz bir yolu kalmaz.

- **Kaynağın saati:** `sync()`'in kaynak argümanının tanımı
  (`ResolveResult::resolutions`) → çıkarılan alanı
  (`DomainResult::resolved_signal`, kısıt değişkenleri izlenir: çoklu
  saatte açıklamasız `wire`'ın alanı sürücüsünden bağlanır) → modülün o
  alandaki **ilk saat portu** (port sırası). Hedef saatse kaynak saati
  yoktur (aynı alan, W3002).
- **Saat portunun alanı:** portun çıkarılan alanının adı ve, alan bir
  `domain` bildirimiyse, onun frekansı ve konumu. `in c1 : clock @c0`
  `c0`'ın alanındadır (K1, ADR-0150): yanlış W0022 gider, alanın
  frekansıyla `create_clock` yazılır. Aynı alandaki saatler aynı
  `set_clock_groups` grubundadır.
- **Kaldırılanlar:** `driver_clock_depth` (8 sınırı dahil),
  `clock_of_domain`, `collect_path_names`, `reg_clock`/`let_exprs`
  tabloları ve `collect_module`'ün açıklama metni okuması. Register
  kaynağının saati de alandan okunur; `-from` yine register'ın
  kendisidir (`get_cells {r_reg*}`).
- Saati olmayan kaynak (sabit, saatsiz değer, alanı bir örneğin saat
  çıkışı olan değer) `?` ve `set_false_path` alır; bu doğrudur.

### 2. A2a: yakalama saati `@saat_portu` zincirini izler

sv-emit volt-hir'in sonucunu okuyamaz (ADR-0136, ADR-0062 Karar 4).
Yakalama saati sv-emit'te tek fonksiyondadır,
`sync_capture::sync_capture_clock`: kaynak açıklamalı bir portsa,
alanının modüldeki ilk saat portu; o saat hedefse yakalama yoktur. Alan
açıklama zincirinden okunur (`domain_key`): `@Alan` bir `domain`
bildirimiyse o alan, `@saat` aynı modülün bir saat portuysa onun alanı,
açıklamasız saat kendi örtük alanında. `flop_audit::port_domain` aynı
zinciri kullanır (önce kendi kopyasıydı).

Kural üç yerde aynıdır ve aynı saati seçer:

- kısıt modeli (§1, `sync_bridge`): `-from [get_cells {sync_<x>_src_reg*}]`
  yakalama register'ını adlandırır;
- SV (`try_emit_sync_bridge`) ve flop denetimi (`audit_sync`):
  `sync_capture_clock`;
- alan çıkarımının E3016 denetimi (`domain/sync.rs`,
  `check_sync_capture`): açıklama metni yerine alan kimliğiyle.

`sdc_emit_tests`'in hücre adı testi kısıt dosyasının her deseninin
üretilen SV'de bir register adlandırdığını denetler (172 dahil);
`sync_source_clock_tests` netlist'te `@a_clk` portunun önce `a_clk`'te,
sonra hedef saatte örneklendiğini denetler.

### 3. Kural tek yerde (ADR-0137)

Kısıt modeli kuralı yeniden hesaplamaz; alan çıkarımının sonucunu okur.
sv-emit'teki kopya (`sync_capture_clock`) ADR-0137 §1'e göre geçicidir:
çağıranları (`lib.rs` `try_emit_sync_bridge`, `flop_audit.rs`
`audit_sync`) `signal_class_callers_tests`'in `ALLOWED_CAPTURE`
listesinde, onu kaldıracak adımla (A2b) durur. Listede olmayan yeni bir
çağıran ya da artık çağırmayan bir girdi testi düşürür.

### 4. Testler

- `tests/real_bugs/372_sync_source_clock.volt` (9 let, örnek çıkışı,
  `wire` + `comb`) ve `421_clock_port_annotation.volt` (`@a_clk` portu,
  `in c1 : clock @c0`), ikisi de `//~ PASS`. Gerçek hata koşucusu
  yalnız `volt check`'in kodlarına baktığı için bu dosyalar 0.1.8'de de
  geçer; onları `sync_source_clock_tests`'in dosya başında adı yazılı
  testleri korur.
- `crates/volt-driver/tests/sync_source_clock_tests.rs`: her biçimde
  XDC ve SDC'nin köprü satırı ve yorumdaki iki saat (değerler ADR-0065
  §4.2'den elle); 162'nin altı köprüsü ve sabit kaynağın doğru `?`'i; E1'de
  `create_clock` ve W0022'nin yokluğu; netlist'te yakalama (Yosys); iki
  yazımın kenarsız alanda aynı E3016'yı aynı konumda vermesi.
- `tests/ui/pass/172_sync_source_clock_forms.volt`: bütün biçimler; zamanlama
  işinin OpenSTA taraması onu okur (`sync_d_src_reg*` dahil her desen bir
  hücre bulmalı).
- `tests/ui/fail/386_edgeless_sync_source_clock_port_annotation.volt`:
  `@aclk` yazımı, `207`'nin `@Async` yazımıyla aynı E3016.
- Tohumlanmış derlemde 172'nin iki mutantı (`on c1 -> a_clk`,
  `d: @a_clk -> @A`) eşdeğerdir (aynı alan, K1 ve ADR-0150) ve elle
  `Safe` sınıflandı.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni yazım yok.
2. **Çıkarım (İ2):** kaynağın saati ve saat portunun alanı alan
   çıkarımından okunur; kısıt dosyaları CDC denetiminin gördüğü alanı
   kullanır. Çıktı `cli-contract.md`'nin kısıt kuralına yaklaşır; spec
   değişmez.
3. **Anlam değişikliği (İ3):** sessiz yanlış düzeltmesi (ADR-0100).
   - **Üretilen XDC/SDC değişir:** yukarıdaki biçimlerde köprü
     `set_max_delay -datapath_only T_src` alır (SDC'de `set_false_path`'e
     `-from` eklenir), yorum iki saati yazar.
   - **Üretilen SV değişir:** `@saat_portu` açıklamalı port kaynağı
     yakalama register'ı alır; geçiş bir çevrim uzar (`@Alan` yazımında
     zaten öyleydi).
   - **Yeni tanı kodu yok.** E1'de bir uyarı (yanlış W0022) gider.
   - **Önce kabul edilen bir girdi reddedilir, ama yeni bir kural değil:**
     kenarsız (`clock = none`) alanda `@saat_portu` açıklamalı port
     kaynağı artık yakalama flop'u alır ve E3016 alır. Aynı kaynak alan
     adıyla (`@A`) açıklanınca 0.1.8 de aynı E3016'yı aynı iletiyle
     veriyordu (`tests/ui/fail/207`, ölçüldü); iki yazım aynı davranışa
     gelir (`386`).

   CHANGELOG'da "Davranış değişikliği".
4. **Niyet tahmini (İ4):** derleyici kaynağın saatini tahmin etmez; alan
   çıkarımı bilmiyorsa (`?`) kısıt false path kalır.

## Doğrulama

Bkz. pull request (#372, #421): komutlar, çıkış kodları ve CI logları
orada. Özet:

- **Ölçüm (main `3f87123b`):** karar belgesinin a01–a16 ölçümleri aynı.
  Dalda değişen yalnız a02, a06, a08, a09, a11, a12 ve a15; a02 ve a15
  yakalama register'ı da alır, a11'de W0022 gider.
- **Önce kırmızı:** `sync_source_clock_tests`'in beş testi main
  kaynağıyla düştü; netlist testi yerelde Yosys olmadan atlanır, aynı
  denetim Docker'da Yosys 0.66 ile elle yapıldı (main'de `d` doğrudan
  `b_clk`'te örnekleniyor, dalda önce `a_clk`'te).
- **OpenSTA 3.1.0 (XDC yaklaşığı: `set_property` atılır,
  `-datapath_only` düşer):** `sync_l9_stage0_reg/D` main'de gerekli INF,
  dalda gerekli 9.90 ns, slack 9.60 (MET); `sync_d_src_reg (a_clk) →
  sync_d_stage0_reg (b_clk)` max_delay 10.00, slack 9.60 (MET); E1'de
  `n_r_reg[7]/D` main'de INF, dalda slack 7.50 (MET).
- **Çıktı karşılaştırması:** main ve dalın ikilileri `tests/ui/pass`,
  `tests/ui/fail`, `tests/fixtures`, `tests/real_bugs`, şablonlar, proje
  olarak `examples/` ve kitabın `volt` bloklarında (905 girdi; `volt
  check` ve iki SDC stiliyle `volt build --emit=sdc,xdc`): fark yalnız
  `tests/ui/pass/162` (altı köprü), `141`–`144` (yorum satırları),
  `tests/real_bugs/373` (struct literal `let`'in iki köprüsü, 162'nin
  `lit`'iyle aynı biçim) ve bu ADR'nin yeni dosyalarında.

## Sınırlar

- **Reset zinciri hâlâ açıklama metnini okur.** Kısıt modelinin
  `has_reset` ve `feeding_raw`'ı saat portunun alanını açıklama metninden
  (`clk.domain`) alır; sv-emit'in `reset_sync::feeding_raw`'ı da öyle.
  İki taraf aynı kuralı okuduğu için zincir adları tutarlıdır, ama
  `in c1 : clock @c0` için `has_reset` `c0`'ı bir `domain` sanıp alanın
  `reset = none`'ını görmez. Bu, reset örnekleyen saatin tek kaynağına
  geçecek adımın (C3, #522) parçasıdır; bu ADR değiştirmez.
- **sv-emit'te yakalama kuralının sözdizimsel kopyası kalır.**
  `sync_capture_clock`'u çağıranlar `ALLOWED_CAPTURE` listesindedir. Onu
  kaldıracak adım A2b'dir: sv-emit kaynağın saatini RTL IR'den okur
  (ADR-0136 Aşama 2-3, v0.2.0); o adımda iki girdi listeden silinir.
- **Aynı alanda birden çok saat portu:** alanı ilk saat portu adlandırır.
  Bir register `on c1`'de, ilk saat `a_clk` ise köprü yorumu `a_clk ->
  b_clk` der; `-from` register'ın kendisidir, periyot alanınkidir. `let`
  kaynağında `-from [get_clocks a_clk]` c1'in başlattığı yolu kapsamaz:
  o yol zamanlama aracında normal zamanlanır (aşırı kısıt, sınırsız
  değil). ADR-0150'ye göre iki port aynı saattir.
- **#514 kapanmaz.** Bir örneğin saat çıkışı (`pll.core_clk`) üst modülün
  kısıt modelinde saat değildir: `collect_module`'ün saat listesi
  yalnız saat portlarını, `user_instance`'ın saat eşlemesi yalnız üst
  modülün saat portuna bağlanan çocuk saatlerini tanır. Bu yüzden üst
  modülde PLL çıkışlarına `create_clock` yazılmaz ve onlarla çalışan
  köprüler `? -> ?` ve `set_false_path` alır (dalda ölçüldü, main ile
  aynı). Kök ayrıdır ve bir karar ister (pin üstünde `create_clock` ya da
  `create_generated_clock`; Vivado MMCM çıkışlarını kendisi türetir).
- **Hedef adlar** (#219, #511, B1) bu ADR'nin dışındadır.
- **a16'nın `osc -> ?` yorumu** (hedef saat PLL çıkışı) değişmez; kısıt
  doğrudur, kozmetik (#494).

## Reddedilenler

- **Derinlik sınırını büyütmek** (8 yerine 32 ya da sınırsız). Yalnız 9+
  `let`'i kapatır; örnek çıkışı, `wire` + `comb`, struct literal `let` ve
  `@saat_portu` kalır, kural iki yerde yaşamaya devam eder.
- **Açıklama okumasını `@saat` için genişletmek** (kısıt modelinde
  `@a_clk`'i saat portunun alanına çevirmek). #421'in kısıt yarısını ve
  E1'i kapatır ama örnek çıkışını kapatmaz (çıkarımın modül özetleri
  gerekir) ve kural iki yerde kalır.
- **A2b şimdi: sürücü hir'in kaynak saat tablosunu sv-emit'e geçirir.**
  Kural tek yerde kalırdı ama hir'den sv-emit'e bir kanal gerekir
  (ADR-0062 Karar 4); RTL IR'nin göç planına bağlıdır, v0.1.9 için büyük.
- **Bulunamayan kaynak saatte sesli düşmek** (E0017 ya da yeni uyarı).
  E0017 geçerli tasarımları (162) reddeder, yeni uyarı kodu v0.2.0 ister;
  düzeltme değil, görünürlüktür.
