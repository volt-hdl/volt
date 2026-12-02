# ADR-0158: Çocuğun İçindeki Saatte Örneklenen Reset Ebeveynin Paylaşım Denetimine Ulaşır — Hiyerarşik ve Tek Modüllü Biçim Aynı Tanıyı Alır

> Statü: Uygulandı — 2026-12-02
> İlgili: ADR-0065 (R5/R5' ve §7.1'in adım 3'ü hiyerarşide de uygulanır: bir çocuğun içindeki saat ebeveynin otomatik reset'ini örnekler), ADR-0150 (Karar 3'ün örnekleyici listesine bir Volt çocuğunun iç örnekleyicileri eklenir, yollu ad ve kimlikle; iç saatin alanı `DomainResult::instance_clocks`'tan okunur), ADR-0152 ("Sınırlar"daki "çocuğun portunu bir örnek saat çıkışıyla çalışan torununa geçirmesi izlenmez" satırı kapanır: C2 o flop'u görür, ebeveynin bağladığı zincir ona senkron olamaz, E4011), ADR-0156 (Karar 1'in "Volt modülüne bağlama, çocuk saati kullanmasa da" kolu, iç örnekleyicisi olan çocukta çocuğun özetiyle okunur: saat yalnız çocukta reset örnekliyorsa sayılır; onayda ADR-0156'nın statüsü bu kol için ADR-0158'i adlandırır), ADR-0137 (kural volt-hir'de tek fonksiyonda; özet çocuğun kendi sonucudur, yeniden hesaplanmaz), ADR-0159 ("Sınırlar"daki #495 satırı kapanır: çocuğun flop süren saat çıkışı ebeveyne `w.c0` olarak geçer)
> Issue: #539
> Tarih: 2026-12-02
> Etkilenen: `crates/volt-hir/src/domain/rdc/facts.rs` (`reset_samplers`, `ClockFact::{drives, children}`, `Sampler`; YENİ: `UnitFacts::samplers`, `ModuleFacts::children`, `ChildFact`, `Bound`, `ClockKey`, `ModuleSamplers`, `unit_samplers`, `translate`, `has_auto_port`, `port_sampler`, `child_facts`, `instance_clock`, `module_target`), `crates/volt-hir/src/domain/rdc/share.rs` (`check_shared_ports`, `shared_fix`; YENİ: `route_help`), `crates/volt-hir/src/domain/rdc/mod.rs`, `crates/volt-sv-emit/src/child_reset.rs` (`check`, `reset_flop_clocks`, `diagnostic`; YENİ: `Flop`, `inner_diagnostic`, `kind_text`), `crates/volt-driver/tests/child_reset_sampler_parity_tests.rs` (YENİ), `crates/volt-driver/tests/seeded_bug_tests.rs`, `crates/volt-driver/tests/seeded_bugs/specials.rs`, `tests/real_bugs/539_child_instance_clock_reset.volt` (YENİ), `tests/ui/fail/391_child_instance_clock_shared_reset.volt` (YENİ), `tests/ui/fail/392_child_instance_clock_raw_reset.volt` (YENİ), `tests/ui/pass/174_raw_reset_to_child_pll_clock.volt` (YENİ), `tests/ui/pass/175_child_pll_clock_only_reset_sampler.volt` (YENİ), `CHANGELOG.md`; spec `domain-inference.md` K8c ve `sv-mapping.md` §7.1 için yama bakımcıda

## Sorun

Bir Volt çocuğu kendi içinde bir PLL örnekleyip onun çıkışıyla (`p.c0`)
bir register çalıştırıyor, ebeveyn de aynı otomatik reset'i başka bir
alandaki bir register'a veriyorsa reset iki alanda senkronizörsüz
paylaşılır. Aynı tasarım tek modülde yazılınca E3003 (async) ya da W3010
(sync) alır (ADR-0065 R5/R5', ADR-0150 Karar 3). Hiyerarşik biçim 0.1.10'da
async'te yalnız W3009 (kök modülün sözleşmesi), sync'te hiçbir tanı
almıyordu; üretilen SV iki alanı tek reset portundan senkronizörsüz
sürüyordu (#539, sessiz yanlış).

Ölçüm (`ornek-saat-reset-secenekler.md`, 40 tasarım, main `b2d643b0`):

| Biçim | Tek modül | Hiyerarşik, 0.1.10 |
|---|---|---|
| 01 PLL ve sayaç çocukta | E3003 / W3010 | W3009 / — |
| 02 sayaç bir ara modülün altında | E3003 / W3010 | W3009 / — |
| 03 PLL torunda | E3003 / W3010 | W3009 / — |
| 04 aynı alanda iki PLL | E3003 / W3010 | W3009 / — |
| 06r1 Top'ta ham reset, çocuklarda otomatik | E4011 | tanı yok |

Kök bir yerdedir: `rdc/facts.rs`'teki `reset_samplers` bir örneğin saat
çıkışını yalnız ebeveynde bir çocuk saat portuna bağlandığında sayıyordu;
çocuğun içindeki örnek saati ebeveynin hesabına hiç girmiyordu. Ham reset
yüzünde (06r1) sv-emit'in zincir seçimi (`parent_synced_reset`) çocuğun
flop'u olmayan saat portlarından `osc`'nin zincirini bağlıyordu; ADR-0152'nin
C2 son güvencesi flop saati çocuğun bir saat portuna eşlenmediği için
susuyordu (ADR-0152, "Sınırlar").

## Karar

Bakımcı kararı (2026-12-02): seçenek notunun A-dar'ı ve C2'nin genişlemesi
((i)). Yeni tanı kodu ve yazım yok; SV değişmez.

### 1. Çocuğun özeti ebeveynin örnekleyicilerine girer (A-dar)

Bir otomatik reset portunu örnekleyen saatler (ADR-0150 Karar 3,
ADR-0156 Karar 1) bir kaynak daha alır: **iç örnekleyicisi olan bir Volt
çocuğunun örnekleyicileri.**

- **Özet, çocuğun kendi sonucudur.** `reset_samplers` her modül için bir
  kez, çocuklarından sonra hesaplanır (`unit_samplers`, özyinelemesiz
  derinlik öncelikli sıra) ve saklanır (`UnitFacts::samplers`). Ebeveyn
  çocuğun saklı sonucunu okur; bir şey yeniden hesaplanmaz. Zincir çok
  seviyede kendiliğinden kurulur: torunun iç saati çocuğun sonucunda
  `w.p.c0` olarak vardır, ebeveyne `w.w.p.c0` olarak geçer. Örnekleme
  döngüsünde (E1006) döngüyü kapatan çocuğun özeti yoktur.
- **Özet yalnız iç örnekleyicisi olan çocuklarda kullanılır.** Çocuğun
  sonucunda bir saat portuna eşlenmeyen bir üye (bir örnek çıkışı ya da bir
  torunun iç saati) varsa ve çocuğun o reset türünde otomatik portu varsa
  (`has_auto_port`) çocuk özetlenir. Ötekilerde bugünkü tutucu sayım kalır
  (sv-mapping.md §7.1: çocuğa bağlanan saat reset taşır).
- **Özetlenen çocuğa bağlanan saatler yalnız özetten sayılır.** Ebeveynin
  saat portu o çocuğa bağlıysa ve çocuk o portta reset örneklemiyorsa
  sayılmaz (05b: `osc` yalnız PLL'in referansına gider, temiz). Bu çocuğa
  bağlanan örnek çıkışı saatleri de özetten gelir.
- **Çevirme** (`translate`):
  - Çocuğun saat portu (ya da kimliği bir saat portunun örtük alanı olan
    iç saat) ebeveynin ona bağladığı saattir. Ebeveynde ham reset portuyla
    beslenen saat örnekleyici değildir (o saatin zinciri bağlanır,
    ADR-0152); bağlanmamış port düşer.
  - Öteki iç saatler örnek adıyla öneklenir (`w.p.c0`). Kimlik: bildirilmiş
    alansa alan (ADR-0150 Karar 1: aynı alan aynı saat); değilse (örnek
    yolu, alan): iki `PllCnt` örneğinin açıklamasız PLL'leri iki saattir.
  - Her üye yolunu taşır (`route`: örnek ve modül çiftleri), help onu
    listeler.
- **Kenarsız saat** (ADR-0156) çocukta örnekleyici değildir, özete girmez.
- **Çocukta bildirilen paylaşım ebeveynde tekrarlanmaz.** Ebeveynin bir
  portundaki saatlerin hepsi tek bir özetlenmiş çocuğun çevrilmiş
  üyeleriyse (05: çocuk hem `refclk`'te hem `p.c0`'da örnekler) tanıyı
  çocuk verir, ebeveyn vermez; ebeveynde o çocukta olmayan bir saat varsa
  ebeveyn verir.

Böylece 01–04 async'te E3003, sync'te W3010 alır: tek modüllü biçimle aynı
kod, üye adları yollu (`('osc', 'w.p.c0')`).

### 2. C2 çocuğun iç saatlerini görür (i)

ADR-0152'nin C2 denetimi (`child_reset.rs` `check`) çocuğun o portu okuyan
flop'larının saatlerini üretilen SV'den toplar. Torunların flop saatleri
artık bir çocuk saat portuna eşlenmese de toplanır, yollu adla
(`w.p.c0`). Bir flop saati çocuğun hiçbir saat portu değilse ebeveyn ona
reset senkronlayamaz: bağlantı üretilmez, **E4011**, tek modüllü biçimin
adım 3'teki kodu (sv-mapping.md §7.1; seçenek notu bu yüzde E3003
öneriyordu, bakımcının "düz biçimle aynı tanı" ölçütü E4011'i verir).
Zincir seçimi (`parent_synced_reset`) değişmez; SV aynı kalır, tanı onu
derlemeden önce durdurur.

Tanı ileti biçimi: "instance 'w' needs the reset port 'rst' on 'w.p.c0', a
clock inside it, but module 'Top' cannot release a reset synchronously to
that clock".

### 3. Help ölçülen çıkış yolunu tarif eder

İki tanının help'i aynı yolu söyler (06r3, ölçüldü): reset tepede ham
port olarak bildirilir; PLL'in saatiyle çalışan modüle kadar yol üstündeki
her modül aynı türde ham reset portu alır ve her seviyede bağlar
(`rst: rst`); sonuncusu senkronizörü kendi saatinde ekler.

- E3003/W3010 (`share.rs` `route_help`): yolu modül ve örnek adlarıyla
  listeler (`module 'PllCnt' (instance 'w'), module 'CoreCnt' (instance
  'w.c')`). Yolu bir seviye olan örnek saati help'i (#515'in yolu)
  değişmez.
- E4011 (`child_reset.rs` `inner_diagnostic`): her seviye için port
  bildirimini ve bağlamayı ayrı satırda verir.

Makine önerisi yok (ADR-0099: birden çok dosya ve seviye). İki help'in
gidiş-dönüşü test edilir: yazıldığı gibi uygulanınca tanı kalmaz.

### 4. Testler

- **Eşitlik testi** (`child_reset_sampler_parity_tests.rs`,
  `hierarchical_and_flat_forms_get_the_same_codes`): ölçümün 01–08
  tasarımlarından 12 hiyerarşik biçim ve tek modüllü karşılıkları, async
  ve sync (24 çift). Kod kümeleri aynı olmalı; hiyerarşik biçimin fazladan
  aldığı kod gerekçesiyle listelenir: 04u'da çocuğun kendi paylaşımının
  W3010'u (async, 0.1.10'daki gibi), 05 ve 05b'de kökün W3009'u. 09 (#495)
  dışarıda: sarmalayıcı biçimi bugün derlenmez.
- Elle hesaplanmış beklentiler: 01–04'ün kodu ve üye adları; 06r1'in
  E4011'i; doğru tasarımlar temiz (06r3 çıkış yolu, 07a `reset = none`,
  08 kenarsız saat, 05b yalnız PLL saati); 05'in tanısı çocukta; tutucu
  sayım iç örnekleyicisiz çocukta kalır; ham portla beslenen ebeveyn
  saati özetten düşer; 06r4'te otomatik portsuz çocuk örnekleyici
  getirmez.
- Help gidiş-dönüşü: 01 ve 03'ün E3003/W3010 help'i, 06r1'in E4011 help'i.
- `tests/real_bugs/539_…` (`//~ E3003`, issue biçimi). Ham reset yüzü
  `tests/ui/fail/392` ve eşitlik testindedir: gerçek hata derlemi issue
  başına bir yeniden üretim alır ve üretici E3003'ten sonra koşmaz.
- ui: `fail/391` (üç seviye, E3003), `fail/392` (E4011), `pass/174` (çıkış
  yolu), `pass/175` (05b).
- Tohumlanmış hata (ADR-0113): `rdc.reset-on-child-instance-clock` (174'ün
  bütün ham portları düşer: E3003) ve `rdc.raw-reset-on-child-instance-clock`
  (Top ham kalır, çocuklarınki düşer: E4011); beklentiler spec'ten.

## İlke denetimi

1. **SV değişmez.** Değişiklik `volt-hir`'in RDC olgularında ve sv-emit'in
   üretimden sonraki denetimindedir. Depo taramasında derlenen hiçbir
   girdinin SV'si ya da kısıt dosyası değişmedi.
2. **Önce kabul edilen girdi reddedilebilir:** sessiz yanlış düzeltmesi
   (ADR-0100 §4). Async 01–04 biçimleri E3003, ham reset yüzü E4011 alır
   (derlenmez); sync biçimleri W3010 alır, derlenir. Reddedilen her biçimin
   ürettiği devre tek modüllü karşılığının reddedilen devresidir.
   CHANGELOG'da "**Davranış değişikliği.**".
3. **Yeni kod, seçenek, JSON alanı yok.** E3003, W3010 ve E4011 var olan
   kodlardır; ileti ve help metni son hanede değişebilir (ADR-0125).
4. **Kullanıcı metninde ADR numarası ve spec yolu yok** (ADR-0099).
5. **Niyet tahmini yok:** iç saatin kimliği kullanıcının bildirdiği alandır
   (ADR-0150); bildirilmemişse örnek yolu ayırır.
6. **Metamorfik yeniden yazım:** bu ADR "aynı tasarımın tek modüllü ve
   hiyerarşik biçimi aynı tanıyı alır" eşdeğerliğini kurar; eşitlik testi
   onu 24 çiftte sınar. Metamorfik teste bir yeniden yazım eklenmedi.

## Doğrulama

Ölçümler main `b2d643b0` (`volt 0.1.10 (b2d643b)`) ve bu dalın debug
ikilileriyle.

- **Seçenek notunun ölçümü yeniden koşuldu:** main'de kayıt notunkiyle
  aynı (yalnız etiket satırı). Dalda 01–04 a/s E3003/W3010; 04u'da
  çocuğun W3010'u ve Top'un E3003/W3010'u (üç saat); 06r1 a/s E4011; 05,
  05b, 06r2–r4, 07, 08, 09 değişmez. İki ikiliyle derlenen bütün
  tasarımların SV'si aynı.
- **Önce kırmızı:** yeni testler main'in kaynağıyla atılabilir bir
  worktree'de: eşitlik dosyasının 10 testinin 7'si düşer (geçen 3'ü
  değişmeyen davranışı sabitler: tutucu sayım, otomatik portsuz çocuk,
  doğru tasarımlar), `real_bugs` #539'da W3009 alır.
- **Elle mutantlar** (atılabilir worktree'de, sonra kaldırıldı): çocuk
  özetini boşaltmak eşitlik dosyasının 6 testini, `real_bugs`'ı ve
  `rdc.reset-on-child-instance-clock`'u düşürür (W3009); C2 genişlemesini
  susturmak eşitlik dosyasının 4 testini ve
  `rdc.raw-reset-on-child-instance-clock`'u düşürür (ıska).
- **Çıktı karşılaştırması** (ADR-0147'nin yöntemi): main ile dalın
  ikilileri 895 girdide (`tests/ui/pass`, `tests/ui/fail`,
  `tests/fixtures` (parity dahil), `tests/real_bugs`, `examples` ve
  `templates` dosyaları, `examples` ve dört şablon proje olarak), `volt
  check --format json` ve `volt build --single-file --emit=sva,sdc,xdc`.
  892 girdide çıkış kodu, tanılar (kod, satır, ileti, help) ve üretilen
  dosyalar (sürüm satırı dışında) aynı. Üç fark bu PR'ın yeni dosyalarıdır
  (`fail/391`, `fail/392`, `real_bugs/539`: dalda E3003/E4011, dosya
  üretilmez). Kitabın 31 `volt` bloğu iki ikiliyle aynı sonucu verir.

## Sınırlar

- **İki sayım (C3'e kadar).** İç örnekleyicisi olan çocukta ebeveynin
  bağladığı saat yalnız çocukta reset örnekliyorsa sayılır; ötekilerde
  tutucu kural kalır (çocuk saati kullanmasa da sayılır). #522'nin
  farkları (c02'nin W3010'u, d10) bu yüzden değişmez. A-geniş ve RTL IR'de
  tek kaynak C3 ile (#522, v0.2.0).
- **Kural iki yerde.** volt-hir özetle sayar; sv-emit'in zincir seçimi
  (`parent_synced_reset`) değişmez, C2 son güvencesi ham yüzü yakalar.
  Tek kaynak C3'tür.
- **W3009'un saat adı.** 05b async'te Top'un W3009'u çocuğa bağlanan
  `osc`'yi adlandırır, reset'i örnekleyen `w.p.c0`'ı değil (0.1.10'daki
  gibi).
- **#495:** saat çıkış portlu Volt sarmalayıcısı (09) bugün örneklenemez;
  özet çocuğun flop süren çıkış saatini kapsar, #495'in PR'ı bu ADR'nin
  üstüne gelir (ADR-0159 adayı).
- **#515:** ebeveyndeki bir örnek saatine iki çocuk ham reset'le bağlıyken
  E3003'ün help'i bu ADR'de değişmez.
- **Gerçek hata derlemi issue başına bir dosya alır:** ham reset yüzü
  `real_bugs`'ta değil, `tests/ui/fail/392`'de ve eşitlik testindedir.

## Reddedilenler

- **A-tutucu** (çocuğa bağlanan giriş saatini her durumda saymak): 05b'de
  yanlış E3003 verir: `osc` hiçbir flop sürmez, tek modüllü biçim temizdir.
  Doğru bir tasarımın reddi ADR-0100'ün sessiz yanlış istisnasına girmez.
- **A-geniş** (bütün Volt çocuklarında özet): C3'ün volt-hir yarısıdır;
  derlemdeki etkisi ölçülmedi, #522'nin işi (bakımcı kararı).
- **B** (kimliksiz özet, ham port verilene kadar tanı): aynı bildirilmiş
  alanlı iki iç saati (tek modülde temiz) reddeder; alan karşılaştırması
  eklemek A'nın kimliğini kurmak demektir.
- **C** (yerel kural, tanı çocukta): 05b'yi ve 07b'nin otomatik biçimlerini
  reddeder; K8c'nin "örnek saatine reset senkronize edilemez" cümlesini
  otomatik reset'e genişleten yeni bir dil kuralıdır, son haneye girmez.
- **D** (C3'ün tamamı, RTL IR): doğru hedef, ama v0.2.0 büyüklüğünde;
  #539'u v0.1.11'de kapatmaz.
- **C2'nin ham yüzde E3003 vermesi** (seçenek notunun (i)'si): tek modüllü
  biçim E4011 alır; ölçüt düz biçimle aynı tanıdır.
- **(ii) hir'in özetini sv-emit'e tabloyla vermek:** zincir seçimini
  değiştirir (C3'ün dilimi, `ALLOWED_RESET` izin listesi); bu iş SV'yi
  değiştirmez.
