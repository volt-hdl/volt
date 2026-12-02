# ADR-0150: Saat Kimliği — CDC'de ve Reset Paylaşımında Saat Alandır, Örneğin Saat Çıkışı Kendi Alanını Açar, R6'da Saat Ağdır

> Statü: Uygulandı — 2026-11-29; Karar 3'ün "giriş saat portu kullanılıyorsa flop sürebilir" cümlesi için: ADR-0156 (2026-12-01)
> İlgili: ADR-0047 (§4 madde 4'ün "bağlanmamış sembolik alan `Error`" kuralı giriş tarafında değişmez; bir örneğin saat çıkışında bu ADR'nin Karar 2'si geçer: onayda ADR-0047'nin statüsü bu bölüm için ADR-0150'yi adlandırır), ADR-0065 (R5/R5' karar metnindeki "alan" uygulanır; Aşama 2 uygulama notlarının "İki saat alanı" satırı R5/R5' için Karar 3'le değişir: onayda ADR-0065'in statüsü bu satır için ADR-0150'yi adlandırır; R1 ve R6 değişmez), ADR-0137 (örnek saatinin alanı K8'in sonucundan okunur, "bir reset'i hangi saatler örnekliyor" tek fonksiyonda), ADR-0100 (sessiz yanlış düzeltmesi önce kabul edileni reddedebilir; yeni kod yok, v0.1.8), ADR-0125 (help metni son hanede değişebilir), ADR-0099 (her öneri gidiş-dönüş yapar: örnek saatli paylaşımda makine önerisi yok; kullanıcı metninde ADR ve spec yolu yok), ADR-0113 (tohumlanmış hata türü `cdc.leak-derived-clock`), ADR-0117 (gerçek hata derlemi: `208_…`, `79_…`), ADR-0002 (alan saati ve reset'i birlikte tanımlar), ADR-0156 (Karar 3'ün "giriş saat portu kullanılıyorsa flop sürebilir" cümlesi flop sürebilen kullanım olarak okunur: yakalama saati sayılır, açıklama, saat çıkışına atama ve kenarsız saat sayılmaz; onaylanırsa bu cümle için bu ADR'nin statüsü ADR-0156'yı adlandırır), ADR-0157 ("Sınırlar"daki "SDC/XDC'de PLL saati yok" satırının köprü yarısı kapanır: köprüler örnek saatinin periyodunu alır, W0022 onu adlandırır; `create_clock` #494'te), ADR-0158 (Karar 3'ün örnekleyici listesine iç örnekleyicisi olan bir Volt çocuğunun örnekleyicileri eklenir, yollu ad ve kimlikle), ADR-0159 (Karar 2'nin "kural Volt modülü örneklerinin saat çıkışlarına da uygulanır" cümlesi üretimde de geçer: Volt modülünün saat çıkışı örneklenir, SV'de `output logic`)
> Issue: #208, #79
> Tarih: 2026-11-29
> Etkilenen: `crates/volt-hir/src/domain/mod.rs` (`DomainSource::InstanceClock`, `DomainResult::instance_clocks`, `fix_dst`), `crates/volt-hir/src/domain/instance.rs` (YENİ: `open_instance_clocks`; saatsiz birleşmenin help'i), `crates/volt-hir/src/domain/tables.rs` (YENİ: `instance_clock_domain`, `instance_clock_origin`, `instance_clock_help`, `sync_target`, `clock_output_help`), `crates/volt-hir/src/domain/assign.rs` (`err_cdc_assign` help'i ve notları, YENİ: `is_clock_value`), `crates/volt-hir/src/domain/join.rs` (help), `crates/volt-hir/src/domain/rdc/facts.rs` (`ClockFact::{domain, drives}`, YENİ: `InstClockFact`, `Sampler`, `reset_samplers`, `inst_clock_facts`, `assign_targets`), `crates/volt-hir/src/domain/rdc/share.rs` (`check_shared_ports`, YENİ: `shared_fix`), `crates/volt-lsp/src/hover.rs`, `crates/volt-diagnostics/src/explain/{en,tr}.rs` (W3010 notu), `crates/volt-hir/tests/clock_identity_tests.rs` (YENİ), `crates/volt-driver/tests/seeded_bug_tests.rs`, `crates/volt-driver/tests/seeded_bugs/specials.rs`, `tests/ui/pass/168`–`169` (YENİ), `tests/ui/fail/370`–`371` (YENİ), `tests/real_bugs/{208_extern_clock_output_domain,79_same_domain_two_clock_ports}.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec domain-inference.md K8a ve K8c için yama bakımcıda

## Sorun

Volt'un ana sözü, iki saat arasında senkronizörsüz veri geçişinin
derlenmemesidir. İki iş bu sözün kenarındadır ve ikisi aynı soruya
dayanır: **"bir saat" nedir?**

**#208.** Bir `extern module`'ün (PLL, saat tamponu) açıklamasız saat
çıkışı (`out c0 : clock`) ya da bağlanmamış sembolik alanlı saat çıkışı
(`out c1 : clock @Out1`) hiçbir alan almıyordu. K8'in haritası yalnız saat
bağlamalarından kurulur; çıkış bağlanmaz. `expected_port_domain` haritada
anahtar bulamayınca açıklamasız portta `Timeless`, sembolik alanda `Error`
döndürüyordu. `p.c0` `Timeless` olunca ona bağlanan çocuğun bütün
portları da `Timeless`'a düşüyor ve `Timeless` "sabit gibi her alana
uyar" olduğu için hiçbir denetim tetiklenmiyordu. Ölçüm (v0.1.7,
`4adc9360`): osc → c0 → c1 → osc üç kesişmeli tasarım 0 hata, 0 uyarı.
Reset tarafında R5/R5' yalnız modülün kendi saat portlarını sayıyordu:
üst modülün otomatik `rst`'si c0 ve c1'deki register'lara gidiyordu ve
W3010 yoktu. Çıkışa bildirilmiş alan yazıldığında (`@Fast`) kesişmeler
E3001 alıyordu ama reset paylaşımı yine görünmüyordu.

**#79.** Aynı alandaki iki saat portu (`in c1 : clock @c0` ya da ikisi
`@Core`) CDC'de tek saat sayılıyordu (aralarındaki yol E3001 almıyor,
`sync()` W3002 alıyor), reset paylaşımında iki saat. Sonuç yanlış W3010
"reset 'rst' is shared by 2 clocks ('c0', 'c1')"; async reset'te yanlış
**E3003** ve derleme duruyordu. Kök: `check_shared_ports` gruplamayı
otomatik port adına göre yapıyor ve her saat portunu ayrı üye sayıyordu;
`ClockFact.used` portun her kullanımını (ör. `co = ci` atamasının hedefi
olmayı) "reset örnekleyen saat" sayıyordu. ADR-0065'in karar metni R5 ve
R5' için "iki alan" der; Aşama 2 uygulama notu "kullanılan saat portları
sayılır" diye port saymıştı.

İki iş birbirine bağlıdır: #208'in reset parçası örnek çıkışı saatlerini
R5/R5''ye eklerken R5/R5' hâlâ port sayarsa, #371 desenindeki tasarımlar
(`in clk : clock @Core` ve aynı alanda bir PLL çıkışı `p.clk_o`) otomatik
reset'le yeni bir yanlış W3010, async reset'le yanlış E3003 alır. Bugünkü
eşi ölçülmüştür: aynı alanda iki giriş saat portu tam olarak bunu
alıyordu (79c, 79d). Bu yüzden iki düzeltme tek kararla ve tek PR'da
gelir.

## Karar

### 1. Saat kimliği: denetim başına tek tanım

| Denetim | Saat kimliği | v0.1.7 | Bu ADR ile |
|---|---|---|---|
| CDC (E3001, K5-K9) | **alan** | alan; örnek çıkışı saatinin alanı yoktu (`Timeless`/`Error`) | alan; açıklamasız ya da bağlanmamış sembolik örnek çıkışı saati (örnek, anahtar) başına yeni alan (Karar 2) |
| Reset paylaşımı R5/R5' (E3003, W3010) | **alan** | port; örnek çıkışı saatleri sayılmıyordu, yalnız atanan çıkış saat portu sayılıyordu | alan; örnek çıkışı saatleri sayılır; yalnız atanan saat çıkış portu sayılmaz (Karar 3) |
| Reset yakınsaması R6 (E3003) | **ağ** | ağ (#371 ile örnek çıkışları dahil) | değişmez |
| Çok saat kipi (E3010, K2/K3) | port | port | değişmez (v0.2.0'da #79-C) |

R6 bilerek ağ sayar: aynı alanda olsalar da iki ağ iki ayrı senkronizör
zinciri demektir ("Aynı PLL'in iki ayrı çıkışı iki ayrı saattir",
`rdc_converge_tests.rs`). R5/R5''nün sorusu başkadır: bir reset'in
bırakması hangi saatlere senkron olabilir? Aynı alan aynı saat demektir
(ADR-0047 §5, E3014: bir anotasyon örnekte tek saattir), aynı alandaki
iki saat portu için bırakma tek saate senkrondur.

### 2. Örneğin saat çıkışı kendi alanını açar (#208-A)

K8 adım 1'den sonra (`instance.rs` `open_instance_clocks`): hedefin her
saat çıkış portu için anahtar (`port_domain_key`) haritada yoksa ve bir
`domain` bildirimi değilse, anahtar portun kendisi (açıklamasız) ya da
bir sembolik alansa (`DefKind::DomainParam`), (örnek, anahtar) başına
yeni bir alan açılır (`tables.rs` `instance_clock_domain`):

- görünen adı `örnek.port` (`p.c0`); tanılarda `@p.c0`;
- tanım satırı örneğin adı (`let p = …`'daki `p`): "source @p.c0 defined
  here";
- kenarı K2'deki gibi posedge; reset'i ve güven seviyesi yok (örtük saat
  alanı gibi);
- kaynağı `DomainSource::InstanceClock(örnek)`.

Aynı sembolik adı taşıyan çıkışlar ve veri portları o alanı paylaşır
(`out d : u8 @Out0` `p.c0` ile aynı alanda). Giriş saatiyle açıklanmış
çıkış (`out o : clock @refclk`, saat tamponu) haritadan, bildirilmiş
alanla açıklanmış çıkış (`out c0 : clock @Fast`) bildirimden alanını alır:
ikisi değişmez. Aynı extern'in iki örneği iki saat açar (`p.c0`, `q.c0`).
Kural Volt modülü örneklerinin saat çıkışlarına da uygulanır (Volt
modülünde açıklamasız `out co : clock` zaten kendi alanıdır, K2; örnek
tarafı içeriyle aynı olur).

Bir örneğin bütün saat çıkışlarının alanı `DomainResult::instance_clocks`
tablosuna yazılır; reset denetimi alanı oradan okur (Karar 4).

### 3. Reset paylaşımı saatleri alan olarak sayar (#79-A, #208-A)

"Bu modülün otomatik reset portlarını hangi saatler örnekliyor?"
sorusunun cevabı tek fonksiyondur (`rdc/facts.rs` `reset_samplers`):

- ham reset portuyla beslenmeyen, reset'li ve **flop sürebilen** saat
  portu; reset'i alanının reset'i. Giriş saat portu kullanılıyorsa flop
  sürebilir (ADR-0065 Aşama 2 notunun "kullanılan" kuralı: reset taşımayan
  bağlamalar, extern ve `AsyncDualPortRam.wr_clk`, sayılmaz). **Saat çıkış
  portu** yalnız bir atamanın hedefi olmanın dışında da kullanılıyorsa
  (`on cout { … }`, bir çocuğa bağlama) sayılır; yalnız atanan çıkış
  (`cout = p.c0`, `co = ci`) hiçbir flop'u sürmez (`ClockFact::drives`).
- otomatik reset'li ve ham portla beslenmeyen bir çocuk saat portuna
  bağlanan **örnek çıkışı saati** (`p.c0`); reset'i çocuğun o saatinin
  reset'idir, çünkü sv-emit çocuğun otomatik portunu ebeveynin aynı adlı
  portuna bağlar. Extern örneği reset taşımaz; yerleşik primitif örnek
  saati almaz (E0003).
- **saat kimliği alandır:** aynı otomatik porta aynı alandan ikinci bir
  saat eklenmez.

`share.rs` `check_shared_ports` bu listeyi otomatik port adına göre
gruplar; iki ya da daha çok üyeli grup bugünkü gibi E3003 (async) ya da
W3010'dur. İletide üyeler adlarıyla geçer: `('osc', 'p.c0')`. R1 (W3009,
birim kökü) port saymaya devam eder. R6'nın kodu (`converge.rs`)
değişmez.

### 4. Tek kaynak (ADR-0137)

- Örnek saatinin alanı tek yerde, K8'de hesaplanır (`open_instance_clocks`);
  RDC onu `DomainResult::instance_clocks`'tan okur, bağlamayı ikinci kez
  çözmez.
- "Bir reset'i hangi saatler örnekliyor" tek fonksiyondadır
  (`reset_samplers`); E3003 ve W3010 onu okur.
- "Hangi alana `sync()` yazılabilir" tek fonksiyondadır (`sync_target`):
  bileşik (K5) ve saatsiz örnek (K8b) E3001'lerinin help'i onu okur.

### 5. Tanılar (ADR-0125, ADR-0099)

Yeni tanı kodu yok: E3001, W3010, E3003. Değişen help'ler:

- **Hedefi örnek saati olan E3001** (`let b0 = B { clk: p.c0, d: x }`):
  bu modülde `sync()` o saati adlandıramaz (`sync(x, p.c0)` desteklenmez).
  Help iki yolu söyler: iki saat ilişkisizse kesişme, saat portu o çıkışa
  bağlı bir alt modülde `sync()` ile yazılır (`in dst_clk : clock`, içinde
  `sync(<signal>, dst_clk)`); çıkış bilinen bir saatse alanı extern'de
  bildirilir (`out c0 : clock @<Domain>`) ve o alan kullanılır. Makine
  önerisi yok.
- **Saatten saate atama** (`cout = p.c0`, PLL saatini üstten dışarı
  vermek): help `sync()` değil alan bildirimidir: "declare the clock
  output of 'Pll2' with a domain (out c0 : clock @<Domain>, and a 'domain
  <Domain>' item) and give 'cout' the same domain (out cout : clock
  @<Domain>)". Gerekçe notu metastabilite ve AsyncFifo yerine iki adın iki
  ilişkisiz saat olarak denetleneceğini söyler.
- **Bileşik (K5) ve saatsiz örnek (K8b) E3001**: help'teki `<clock of X>`
  bir örnek saatiyse öteki işlenenin alanı yazılır; ikisi de örnek
  saatiyse yukarıdaki alt modül/alan bildirimi help'i.
- **Üyelerinden biri örnek saati olan W3010/E3003**: bugünkü öneri (ham
  reset portu ekle) uygulanınca o saatle çalışan çocuğun otomatik reset'i
  bağlanamaz (ölçüldü: `E4011 instance 'b0' needs the reset port 'rst'`).
  Bu yüzden makine önerisi yoktur; help reset'i burada ham port olarak
  bildirmeyi ve `p.c0` saatiyle çalışan çocuğa aynı türde bir ham reset
  portu verip bağlamayı söyler: çocuk senkronizörü kendi saatinde ekler
  (her saat için bir böyle çocuk; iki çocuk aynı ağda senkronlarsa R6).
  Üyelerin hepsi saat portuysa öneri bugünkü gibidir.
- `volt explain W3010`'a saatlerin alana göre sayıldığını ve
  örnek saatinin yolunu anlatan bir not eklenir.

Her help sınandı: uygulanınca tanı gider, yeni tanı çıkmaz
(`the_domain_declaration_help_applied_removes_the_e3001`: 208m → 208c
deseni; `the_child_sync_help_applied_removes_the_e3001`: 208p → 208o
deseni; `the_instance_clock_reset_help_applied_is_clean`: sync ve async).

### 6. Testler

- `crates/volt-hir/tests/clock_identity_tests.rs` (YENİ, 32 test): karar
  belgesinin ölçüm biçimleri (208a, b, c, d, m, p; 79a-g), #371 deseni
  otomatik reset'le (sync ve async, tek ve iki çıkış), help'ler ve
  uygulanmış biçimleri, etiketler, notlar.
- `tests/real_bugs/208_extern_clock_output_domain.volt` (`E3001`,
  `W3010`) ve `79_same_domain_two_clock_ports.volt` (`PASS`), ADR-0117.
- `tests/ui/fail/370` (E3001), `371` (W3010); `tests/ui/pass/168` (PLL,
  bildirilmiş alan, çocukta `sync()` ve çocukta ham reset), `169` (aynı
  alanda iki saat portu, async reset).
- Tohumlanmış hata türü `cdc.leak-derived-clock` (ADR-0113): pass/168'in
  PLL çıkışından `@Fast` düşer (açıklamasız) ya da `@PllOut` olur
  (bağlanmamış sembolik); beklenen E3001 spec'ten (Karar 2 + K6).

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni yazım istenmez. Alan bildirimi
   (`out c0 : clock @Fast`) ve alt modülde `sync()` zaten dildedir.
2. **Çıkarım (İ2):** örnek saatinin alanı tek cevaplıdır: açıklaması
   yoksa ya da sembolik adını hiçbir giriş bağlamıyorsa, o saat başka hiçbir
   saatle aynı olduğu söylenmemiş bir saattir.
3. **Anlam değişikliği (İ3):** iki yönde.
   - **Önce kabul edilen girdi reddedilir (#208).** Açıklamasız ya da
     sembolik PLL çıkışıyla çalışan senkronizörsüz kesişmeler E3001 alır
     (208a, 208b, 208p); PLL saatini üstten saat çıkışı olarak vermek
     (`out cout : clock`, `cout = p.c0`, 208m) E3001 alır, meşru bir
     programdır ve çözümü çıkışa bildirilmiş alandır (help). Paylaşılan
     reset W3010 ya da (async) E3003 alır; bildirilmiş alanlı PLL'de de
     (208c, 208o). Gerekçe ADR-0100'ün sessiz yanlış istisnasıdır: önceki
     çıktı senkronizörsüz kesişmeyi ve iki ilişkisiz saate giden reset
     bırakmasını tanısız derliyordu. CHANGELOG'da "Davranış değişikliği".
   - **Önce reddedilen girdi kabul edilir (#79, 79d).** Aynı alanlı iki
     saat portu ve async reset'li tasarım E3003 yerine derlenir (birim
     kökündeyse R1'in W3009'uyla). Yanlış W3010 kalkar (79a, 79b, 79c,
     79f, 208i, 208n). Bu, yanlış bir hatanın kalkmasıdır (yeni kod,
     yeni yazım yok); CHANGELOG'da ayrı bir "Davranış değişikliği".
   - Değişmeyen: gerçek paylaşım (iki ayrı alan) aynen uyarı ya da hata
     alır (79g'nin `('fc', 'sc')` W3010'u, E3014); E3010 (79e); R6 (#371);
     bildirilmiş alanlı PLL'deki E3001'ler (208c); saat tamponu (208d).
4. **Niyet tahmini (İ4):** derleyici iki PLL çıkışının ilişkili olduğunu
   varsaymaz (temkinli); ilişkiyi kullanıcı alan bildirimiyle söyler.

## Doğrulama

Bkz. pull request (#208, #79): komutlar, çıkış kodları ve CI logları
orada. Özet:

- **Ölçüm (main `4adc9360`, v0.1.7):** karar belgesinin `208*.volt` ve
  `79*.volt` dosyaları belgenin §6'sıyla aynı sonucu verdi.
- **Önce kırmızı:** `clock_identity_tests` main'de 22 test düştü (208d ve
  #371 aynı alan testleri koruma testi olarak yeşildi); `real_bugs` main'de
  `208_…` "expect E3001 W3010 got PASS", `79_…` "expect PASS got W3010";
  ui/fail 370 ve 371 main'de tanısız, ui/pass 169 main'de E3003;
  `cdc.leak-derived-clock`'ın iki mutantı main'de kaçar.
- **Ölçüm dosyaları dalda:** 208a/b: 3 × E3001 + W3010 ('p.c0', 'p.c1';
  osc Top'ta flop sürmez); 208c: 3 × E3001 + W3010; 208m: 3 × E3001
  (`cout = p.c0` dahil) + W3010 ('osc', 'p.c0'), 'cout' sayılmaz; 208o:
  W3010; 208p: E3001 + W3010; 79a, b, c: tanı yok; 79d: yalnız W3009;
  79e: 2 × E3010; 79f: W3002; 79g: E3014 + W3010 ('fc', 'sc'); 208i ve
  208n'nin yanlış W3010'u kalktı.
- **Çıktı karşılaştırması (ADR-0136/0147 yöntemi):** main ve dalın
  ikilileri `tests/ui/pass`, `tests/ui/fail`, `tests/fixtures`,
  `tests/real_bugs` (dosya dosya), `examples/` ve `templates/` (proje
  olarak) üzerinde `volt check --format json` ve `volt build --single-file
  --emit=sva,sdc`, kitabın 31 `volt` bloğunda `volt check`: 803 dosya ya da
  projeden fark yalnız bu ADR'nin yeni beş dosyasında (pass/169, fail/370,
  fail/371, real_bugs/208, real_bugs/79); kitapta fark yok.
- **R6:** `rdc_converge_tests.rs` (32 test) ve `tests/real_bugs/371_…`
  değişmeden geçer.

## Sınırlar

- **Aynı alan açıklaması kullanıcının "aynı saat" beyanıdır.** Bir PLL
  çıkışına yanlışlıkla giriş saatinin alanı yazılırsa (`out c0 : clock
  @Osc`) CDC ve reset paylaşımı denetimi birlikte susar. Kural CDC'nin
  bugünkü güven varsayımıyla aynıdır.
- **Aynı PLL'in iki çıkışı ilişkisiz sayılır** (temkinli). Faz kilitli,
  oranları bilinen çıkışlar arasındaki meşru yol da `sync()` ister ya da
  iki çıkışa aynı bildirilmiş alan yazılır. İlişkili saat kavramı #494'e
  (v0.2.0) kalır.
- **SDC/XDC'de PLL saati yok.** Örnek çıkışı saatleri için ne
  `create_clock` ne `create_generated_clock` yazılır; `sync()` kısıtının
  yorum satırı hedef saati `?` yazar (kozmetik). #494 (v0.2.0).
- **Volt modülünün saat çıkışı örneklenemiyor.** Volt'ta yazılmış bir
  modülün saat çıkışı örneklenince yanlış E4011 ("input port 'co' of
  instance 'cp' is not bound"); ayrı bir issue (v0.1.9). Bu ADR'den sonra
  böyle bir tasarımın bir kısmı E4011'den önce E3001 alır (208k: ClkGen
  içindeki `co = p.c0`), çünkü açıklamasız `out co : clock` kendi
  alanıdır; program önce de sonra da reddedilir.
- **`sync(x, p.c0)`** desteklenmez (E0003, 208l). Bu ADR'den sonra 208l
  E0003'ten önce E3001 alır (`sync()`'in sonucu `p.c0`'dadır, hedef Top'un
  tek saatinin alanında); program önce de sonra da reddedilir.
- **Ham reset'li üst modülde örnek saatiyle çalışan çocuk** otomatik
  reset'le bağlanamaz (E4011, önce de); çocuk ham reset portu alır
  (Karar 5'in help'i).
- **E3010 port sayar** (79e): aynı alandaki iki saat portu modülü çok
  saat kipine sokar ve açıklamasız sinyal E3010 alır. #79-C (v0.2.0).

## Reddedilenler

- **#208-B: extern saat çıkışına açıklama zorunluluğu** (açıklamasız
  `out … : clock` bir hata). Kesişmesi olmayan doğru programları da
  reddeder (tek saatli saat tamponu bile açıklama ister); A ile aynı
  güvenliği daha geniş bir "Behavior changes" ile verir. Açıklığın artısı
  help metniyle kazanıldı (Karar 5). Zorunluluk v0.2.0'da A'yla yaşanan
  deneyime göre yeniden tartışılır (#494 ile birlikte).
- **#208-C: türetilmiş/ilişkili saat yazımı** (`@derived(refclk, mul =
  2)`) ve SDC'de `create_generated_clock`. Yeni yazım, yeni anlam ve yeni
  çıktı: son haneye girmez (ADR-0100). Tek başına sessiz yanlışı v0.1.8'de
  kapatmaz. #494 (v0.2.0).
- **#79-B: iki port her yerde iki saattir** (yalnız W3010 metni değişir
  ya da aynı alanlı iki port arasındaki yol da E3001 alır). Metin
  değişikliği 79d'nin yanlış E3003'ünü bırakır ve #208'in reset parçasıyla
  #371 desenine yanlış W3010 getirir; tutarlı biçimi alanın anlamını
  değiştirir (K1, E3014: alan = tek saat) ve önce kabul edilen doğru
  programları reddeder.
- **#79-C: E3010 da alan saysın** (aynı alandaki saat portları modülü tek
  saatli yapar, açıklamasız sinyal o alana gider). Önce reddedilen girdiyi
  kabul eden bir dil genişlemesidir (K2/K3 ve §3 adım 1'in metni): v0.2.0.
- **R6'yı da alan saymak.** Aynı alanda iki ağ iki ayrı senkronizör
  zinciridir; alan sayan R6 #371'i yeniden açardı.
- **Saat çıkış portunu R5/R5''de hiç saymamak.** `on cout { … }` ile flop
  süren bir çıkış saat portu reset'i gerçekten örnekler; hiç saymak bugün
  yakalanan gerçek bir paylaşımı sessizleştirirdi. Yalnız atanan çıkış
  sayılmaz (Karar 3).
