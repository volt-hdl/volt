# ADR-0191: `@mmio` Bundle'ları Birimde Bir Kez, Bundle Adındaki Başka Öğe E1003; `@mmio`/`@reg` Argümanı ve Niteliği Bir Kez (E1003); Hizasız Taban E0015; C Yorumunda `*/` Kaçırılır

> Statü: Uygulandı — 2026-12-21
> İlgili: ADR-0044 (§2-3: bundle'lar birimde tanımlı değilse üretilir; bu ADR "tanımlı"nın ne olduğunu ve birimde birden çok `@mmio` modülünü belirler; §1: register 32 bitlik sözcük, offset 4'ün katı), ADR-0053 (C başlığı: doc yorumu `/* ... */` içinde), ADR-0063 (check-regmap: regmap-hash doc'u dışlar, kod karşılaştırması yorumları atar), ADR-0140 (E1003'ün kapsam kuralı: bir bildirimin alanı bir kez yazılır; ikinci yazım iki yeri gösterir), ADR-0039 (bundle düzleştirmesi port tipini yazıldığı dosyanın kapsamında çözer), ADR-0069 (generic `struct port` E0003), ADR-0100 (sessiz yanlış düzeltmesi son hanede: yeni kod, yazım ve seçenek yok; v0.1.24), ADR-0117 (gerçek hata derlemi: `220_mmio_unaligned_base_and_repeated_argument.volt`), ADR-0125 (tanı ne oldu, neden, ne yapılmalı)
> Issue: #220 (üç madde), #244
> Tarih: 2026-12-21
> Etkilenen: `crates/volt-syntax/src/parser/mmio_bundles.rs` (YENİ: `unit_bundles`, `is_bundle`, `report_bundle_clashes`, `place_bundles`, `render_bundles`, `render_ports`), `crates/volt-syntax/src/parser/mmio.rs` (`desugar_mmio`, `mmio_header`, `collect_reg`, `repeated_arg`, `report_repeated_attr`, `check_base_alignment`; `unit_has_item` ve `render`'daki bundle döngüsü kalktı), `crates/volt-sw-emit/src/names.rs` (`c_comment`), `crates/volt-sw-emit/src/c.rs`, `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E0015, E1003), `crates/volt-driver/tests/{mmio_unit_tests,sw_emit_tests,desugar_blind_spot_tests}.rs`, `crates/volt-driver/tests/seeded_bugs/specials.rs`, `tests/ui/fail/7320`–`7324`, `tests/ui/pass/7320`–`7321`, `tests/real_bugs/220_mmio_unaligned_base_and_repeated_argument.volt`, `book/src/limitations.md`, `CHANGELOG.md`

## Sorun

Ölçüm `main` `5dbf7ee0` (Volt 0.1.23) üzerinde.

1. **İki `@mmio` modülü bir birimde (#220 madde 1).** Bir birimde ikinci
   `@mmio` modülü derlenmez: 42 hata (bundle adlarında ve `aw_*`/`ar_*`
   alanlarında E1001) ve 5 W1001. Her modülün üretilen kaynağı ayrı bir
   sentetik dosyadır. Bundle'lar yalnız birinci modülün kaynağına yazılır.
   Bundle düzleştirmesi (ADR-0039) port tipini yazıldığı dosyanın
   kapsamında çözer ve ikinci modülün kaynağı birincinin dosyasını görmez.
2. **Bundle adında kullanıcı öğesi (#244).** Birimde `pub struct port
   AxiWriteAddr { … }` varsa üretici bundle'ı "tanımlı" sayıp üretmez.
   Ama üretilen kaynak kullanıcının dosyasını görmez: 8 E1001 ve W1001
   `aw`. Ad bir `enum`, `module`, `type` takma adı ya da düz `struct` ise
   sonuç aynıdır (8 E1001). `const`, `fn`, `extern` ya da `domain` ise
   tek bir E1003 çıkar, ama birincil etiketi üretilen kaynaktadır
   (`<mmio:G>:5:17`): kullanıcı kendi tanımını değil, görmediği kodu
   görür. Ortak kök neden: bundle'ın üretilip üretilmeyeceğine birim
   düzeyinde karar verilir (`unit_has_item`), ama üretilen modül yalnız
   kendi metnindeki tanımları görür.
3. **Hizasız taban ve yinelenen argüman (#220 madde 2).**
   `@mmio(base = 0x4000_0002, bus = AXI4Lite, base = 0x5000_0003)`
   tanısız derlenir; C başlığı `#define R_BASE 0x50000003U` yazar (son
   argüman kazanır). Register'lar `base + offset` adresinde 32 bitlik
   sözcüklerdir (ADR-0044 §1). Hizasız tabanla hiçbir register sözcük
   sınırında durmaz. `@reg`'de yinelenen argümanda da son argüman kazanır
   (`offset = 0x00, …, offset = 0x04` → offset 4). İki `@mmio` ya da iki
   `@reg` niteliğinde ise birincisi kazanır, ikincisi sessizce yok
   sayılır.
4. **C yorumuna kod (#220 madde 3).** Bir `///` doc yorumu C başlığına
   `/* … */` içinde kaçırılmadan yazılır. `/// Control. */ extern int
   tmr_injected; /*` başlığa bir C bildirimi ekler. `/// range 1/*/16`
   yorumu `1/` sonrasında bitirir ve kalan `16 */` derlenmez. Rust
   sürücüsü doc'u `///` satırlarına yazar: `*/` orada bir şey bitirmez
   (ölçüm: `rustc -D warnings` temiz). `regmap.json` dizgeleri serde
   kaçırır. Markdown belge düz metindir.

## Karar

### 1. AXI4-Lite bundle'ları birimde bir kez

`@mmio` modüllerinin beş bundle tipi (AxiWriteAddr, AxiWriteData,
AxiWriteResp, AxiReadAddr, AxiReadData) birimin öğeleridir ve birimde bir
kez bulunur.

- **Birimde o adda öğe yoksa** bundle, birimin ilk `@mmio` modülünün
  üretilen kaynağında üretilir. Sonraki `@mmio` modülleri aynı tanımı
  kullanır.
- **Öğe bundle'ın kendisiyse** üretilen modül onu kullanır ve bundle
  üretilmez. Bundle'ın kendisi şu demektir: generic olmayan bir `struct
  port`; alanları üretilen bundle'ınkilerle aynı ad, yön ve tipte;
  domain'siz; sayısı aynı; sıra serbest. Öğe başka bir dosyada olabilir
  (`use axi::AxiWriteAddr;`).
- **Öğe bundle değilse** (enum, modül, tip takma adı, düz struct, alanları
  farklı bir `struct port`, `const`, `fn`, `extern`, `domain`) bu E1003'tür.
  Tanı birimde bir kez çıkar, kaç `@mmio` modülü olursa olsun. Birincil
  etiket kullanıcının öğesinin adındadır, ikincil etiket `@mmio`
  niteliğindedir. Yardım satırı iki yolu söyler: öğeyi yeniden adlandırmak
  ya da onu bundle olarak bildirmek (alanlarıyla). Bundle o zaman iç bir
  adla üretilir, böylece üretilen kodda başka tanı çıkmaz.

Takma ad bundle sayılmaz: `type AxiWriteAddr = MyBus` E1003'tür. ADR-0044
§3'ün "birimde tanımlı değilse" sözünün okunuşu budur: yalnız bundle'ın
kendisi tanımdır. Bugün takma adlı tasarım da derlenmiyordu (8 E1001).

Üretilen kaynak, bundle'ın tanımlandığı dosyayı (kullanıcının dosyası ya
da önceki `@mmio` modülünün kaynağı) kapsamında görür. Bundle düzleştirmesi
(ADR-0039) değişmez.

### 2. `@mmio`/`@reg` argümanı ve niteliği bir kez: E1003

`@mmio` ve `@reg` argümanlarının her biri en çok bir kez yazılır. Bir
modülde en çok bir `@mmio`, bir register'da en çok bir `@reg` niteliği
bulunur. İkinci yazım E1003'tür (ADR-0140'ın kuralı: bir bildirimin alanı
bir kez yazılır).

- Birincil etiket ikinci yazımdadır: argümanda `ad = değer`, nitelikte
  `@mmio`/`@reg`. İkincil etiket birinci yazımdadır.
- Derleyici birinci yazımla sürer. Tanı bir hatadır, bu yüzden çıktı
  üretilmez.
- `@reg`'in konumsal `volatile` bayrağı bir değer taşımaz. İki kez
  yazılması anlamı değiştirmez ve bu kuralın dışındadır.

### 3. `@mmio` tabanı 4'ün katı: E0015

`@mmio(base = …)` 4'ün katıdır. Değilse E0015'tir: bu, register yerleşim
hatasıdır, hizasız offset ile aynı kod (ADR-0044 §1).

- Birincil etiket taban değerindedir.
- Yardım satırı hizalı bir taban örneği verir.
- Taban denetimi açılımı durdurmaz: `base + offset` sınırının denetimi
  aynı girdide de çalışır.

### 4. C blok yorumunda `*/` ve `/*` kaçırılır

C başlığında `/* … */` içine yazılan her metinde iki karakterin arasına
ters bölü girer: `*/` → `*\/`, `/*` → `/\*`. Bu metinler modül, register ve
alan doc'ları ile imza satırındaki kaynak yoludur.

- Yorum ilk `*/`'da biter, iç içe geçmez (C99 çeviri aşaması 3). Bu
  yüzden kaçırılmış metin yorumu bitiremez.
- `-Wcomment` yorum içindeki `/*`'yı da yakalar; `/\*` yakalanmaz.
- Ters bölünün ardından hep `/` ya da `*` gelir, satır sonu hiç gelmez.
  Böylece satır birleştirme olmaz.
- Metindeki tek `\r` boşluk olur. Volt lexer'ı satır ortasındaki CR'ı
  doc metninde bırakır, GCC ise onu satır sonu sayar. Bu yüzden
  `*\<CR>/` (çeviri aşaması 1-2) satır birleştirmeyle `*/` olur ve yorumu
  bitirirdi; ölçüldü: `extern int crinj;` başlığa kod olarak giriyordu.
  CRLF kaynakların doc metninde CR kalmaz, başlıkları değişmez.
- Modül doc'unun satırları arasındaki `\n` kalır. Her satır ` *` ile
  başlar, bu yüzden bir satır sonundaki ters bölünün yaptığı birleştirme
  `*/` kuramaz.
- Doc metni okunur kalır ve başlıkta durur.
- Satır yorumuna geçilmedi: başlığın biçimi (ADR-0053) değişmez, kaçış
  yalnız bu iki işareti içeren yorumları değiştirir.

Rust sürücüsü, `regmap.json` ve Markdown belge değişmez (Sorun, madde 4).

**check-regmap (ADR-0063).**

- regmap-hash doc'u dışlar. Bu yüzden doc'u kaçırılmış başlığın hash'i
  aynıdır.
- Kod karşılaştırması iki tarafın da yorumlarını C kuralıyla atar
  (`check::code`). Yeni başlık "Match" alır.
- Bu sürümün imzasını taşıyan eski, enjeksiyonlu başlık E9003 alır
  ("accessor code differs": `int injected_mod;`), çünkü enjekte edilmiş
  bildirim yorum dışında koddur.
- Başka bir sürümün imzasını taşıyan eski başlık bugünkü kurala göre
  "Match" alır (#229 madde 16: kod karşılaştırması yalnız aynı sürümde).
  Bu ADR onu değiştirmez.

## İlke denetimi

- **ADR-0100 (son hane):** dört madde sessiz yanlış düzeltmesidir:
  - §1 derlenmeyen tasarımları derler.
  - §2 ve §3 kabul edilen girdiyi reddeder.
  - §4 başlığın yorum metnini değiştirir.
  Yeni tanı kodu, yazım, nitelik, `Volt.toml` anahtarı, komut seçeneği ya
  da ortam değişkeni yoktur: E1003 ve E0015 vardır, iletileri yenidir.
- **ADR-0125:** her tanı ne olduğunu, nedenini ve ne yapılacağını söyler.
  Bundle tanısında neden `reason` notundadır; argüman ve nitelik
  tanılarında neden ikincil etikettir (iki değer, ADR-0140 kalıbı).
- **ADR-0099:** yeni tanıların makine önerisi yoktur. Yardım metni bir
  eylem söyler; kullanıcı iki yazımdan hangisini kastettiğini seçer.
  Metinde ADR numarası ve spec yolu yoktur.

## Doğrulama

- `crates/volt-driver/tests/mmio_unit_tests.rs`: iki ve üç modül, iki
  dosya, uyan bundle (aynı ve başka dosyada, alan sırası farklı, iki
  modüle), bundle olmayan on beş öğe türünün her biri tek E1003 (kullanıcı
  satırında, üretilen kaynakta tanı yok), yinelenen argüman ve nitelik,
  hizasız ve hizalı taban, iki modülün kendi tabanında cevap verdiği
  Verilator benzetimi.
- `sw_emit_tests.rs`: başlığın yorum dışı kodu doc'suz tasarımınkiyle
  belirteç belirteç aynıdır; `-std=c99 -Wall -Wextra -Werror` temizdir;
  check-regmap "Match" der.
- `tests/ui/fail/7320`–`7324`, `tests/ui/pass/7320`–`7321`, gerçek hata
  derlemi, seeded-bug özelleri (`mmio.base-written-twice`,
  `mmio.unaligned-base`, `mmio.bundle-name-taken`).

## Sınırlar

- **Generic `@mmio` modülü (#516)** kapsam dışıdır. SV register bloğunu
  alır, ama `--emit=c,rust,regmap` hiçbir şey yazmaz. Seçenekler
  bakımcıdadır.
- **Eski başlığa "Match" (#229 madde 16)** değişmedi.
- **Üretilen yardımcı adlar.** Kullanıcının bir portu üretilen modülün
  iç adlarından birini (`mmio_wr_fire`, `mmio_we` …) alırsa, ya da bir
  register `wr_fire`, `whit` gibi bir ad taşırsa (üretilen `mmio_wr_fire`
  ile buluşur) E1003 hâlâ yalnız üretilen kaynakta çıkar
  (`<mmio:G>:61:9`). Bu açık bir hatadır, sessiz yanlış değildir; ayrı
  bir issue'da ele alınır.
