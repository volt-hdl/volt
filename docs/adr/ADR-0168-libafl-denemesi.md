# ADR-0168: LibAFL Denemesi — Aynı Hedef İkinci Bir Motorla Yedi Gece Fuzz Edilir, Ölçütlerle Karar Verilir

> Statü: Yerini aldı: ADR-0195 — deneme yedi geçerli geceyi 2026-12-14'te doldurdu, LibAFL kaldı
> İlgili: ADR-0080 (§6: fuzz hedefi ve `-max_len=4096`; hedef dosyası değişmez, PR işi değişmez), ADR-0123 (gecelik saatler: deneme işi 19:23 UTC), ADR-0143 (başarısızlıkta kapalı: kurallar LibAFL'ın loguna uyarlanır; libFuzzer işleri değişmez), ADR-0194 (kalite hattının planı: LibAFL'ın hedefi yeni hedeflerin ölçümünden sonra seçilir), ADR-0195 (karar 9 uygulanır: LibAFL'ın kalıcı gece işi önerisi)
> Issue: #457
> Tarih: 2026-12-07
> Etkilenen: `.github/workflows/fuzz-libafl-nightly.yml` (YENİ), `fuzz-libafl/Cargo.toml` ve `fuzz-libafl/Cargo.lock` (YENİ), `scripts/ci/fuzz_health.py` (`check --engine libafl`, `--replay-log`, `compare`), `.gitignore`, `.github/workflows/README.md`, `CHANGELOG.md`

## Sorun

Tek fuzz hedefi (`fuzz/fuzz_targets/parse_never_panics.rs`, ADR-0080 §6)
cargo-fuzz ve `libfuzzer-sys` ile, yalnız libFuzzer'la fuzz edilir.
libFuzzer bakım kipindedir: hata düzeltmesi alır, yeni teknik almaz. LibAFL
projesinin `libafl_libfuzzer` paketi aynı hedefi değiştirmeden başka bir
motorla (başka mutasyonlar, zamanlama, karşılaştırma izleme) koşar. İkinci
bir motor bir motorun kör noktalarını azaltabilir; azaltıp azaltmadığı,
ve kaç dakikaya, ölçülmeden bilinmez (#457).

Docker'da yapılan ön ölçüm (Doğrulama) üç şey gösterdi:

- Hedef dosyası değişmeden derlenir ve koşar; ama LibAFL 0.16.1
  libFuzzer'ın bayraklarının çoğunu tanımaz ya da başka anlamda okur
  (karar 3), ve logu ADR-0143'ün okuduğu satırları yazmaz (karar 5).
- LibAFL bu hedefte, aynı tohumlardan, aynı makinede libFuzzer'dan çok daha
  az girdi koşar: 10 dakikada kendi sayacıyla 4-13 exec/s, libFuzzer 43-53.
  Derlemi libFuzzer ikilisiyle yeniden oynatıldığında libFuzzer'ınkinin
  gerisindedir (cov ~15 900'e ~18 400).
- Yine de LibAFL'ın derlemi libFuzzer'ın derlemine ve tohumlara her üç
  çiftte de kapsam ekler: 137-238 yeni kenar, 1 045-1 636 yeni özellik. Bir
  derlemi kendi kopyasına birleştirmenin "eklediği" (hedefin kapsamı tam
  belirlenimci değildir) 12-33 kenardır. On dakikalık, tohumdan başlayan
  koşular gecenin olgun derlemini temsil etmez; soru yedi gecede ölçülür.

## Karar

1. **Ayrı paket.** `fuzz-libafl/` kendi `Cargo.toml`'u ve `Cargo.lock`'u
   olan ayrı bir cargo-fuzz paketidir; `libfuzzer-sys` adını
   `libafl_libfuzzer`'a verir (`package = "libafl_libfuzzer"`) ve hedefi
   `../fuzz/fuzz_targets/parse_never_panics.rs`'ten, dosyayı değiştirmeden
   derler. `fuzz/`, `fuzz/Cargo.lock`, `ci.yml`'in fuzz işi ve
   `fuzz-nightly.yml` değişmez. Cargo özelliği seçilmedi (Reddedilenler).
2. **Sürümler sabit:** `libafl_libfuzzer = "=0.16.1"` ve kilit dosyası
   (iş `cargo metadata --locked` ile eski bir kilitte düşer),
   `nightly-2026-12-01` (`llvm-tools` bileşeniyle: LibAFL'ın çalışma
   zamanı kendi sembollerini `llvm-nm`/`llvm-objcopy` ile yeniden adlandırır),
   cargo-fuzz 0.13.2 (`--locked`), Ubuntu 24.04'ün `libclang-18-dev` ve
   `libclang-rt-18-dev` paketleri (`libafl_targets`'ın bindgen'i libclang'ı
   ve `sanitizer/allocator_interface.h`'yi ister). İki ikili aynı nightly
   ile derlenir. Sürüm yükseltmek deneme içinde yapılmaz.
3. **Bayraklar.** libFuzzer'ın bayrakları LibAFL 0.16.1'de:

   | Bayrak | libFuzzer | LibAFL 0.16.1 | İşte |
   |---|---|---|---|
   | `-max_len=4096` | girdi en çok 4096 bayt | tanınmaz, yok sayılır; girdiler büyür (60 KB'lık tohumlar olduğu gibi okunur) | LibAFL'a tohumların 4096 bayta kesilmiş kopyaları verilir; kaydedilen derlem 4096 bayta kesilir |
   | `-timeout=10` | girdi başına 10 s | aynı (kesirli olabilir); aşan girdi `timeout-<hash>` yazar, süreç 55 ile çıkar | aynı |
   | `-report_slow_units=2` | 2 s'yi aşan girdi `slow-unit-*` | tanınmaz | LibAFL'ın derlemi libFuzzer ikilisiyle yeniden oynatılır (`-runs=0`), yavaş girdi orada `replay-slow-unit-*` olur |
   | `-max_total_time` | bütçe (yeniden oynatma dahil) | tanınmaz | GNU `timeout --signal=INT --kill-after=60`; bütçede çıkış kodu 124 |
   | `-runs=0` | yalnız yeniden oynat | sınırsız fuzz | LibAFL ikilisiyle kullanılmaz |
   | `-merge=1` | derlemi küçült | bu hedefte paniğe gider ("MapNoveltiesMetadata not found", çıkış 134) | birleştirmeyi libFuzzer ikilisi yapar |
   | `-seed` | tohum | tanınmaz; LibAFL saatten tohumlar | — |
   | `-artifact_prefix` | artifact öneki | aynı; klasör yoksa hemen düşer | klasör önceden açılır |
   | Derlem klasörleri | ilki çıktı, hepsi okunur | ilki çıktı; tohumları ilk klasöre kopyalar | tohum klasörleri değişmez (ölçüldü) |

4. **Gece işi** (`fuzz-libafl-nightly.yml`), her gün 19:23 UTC (karar 7):
   1. İki ikiliyi aynı commit'ten derler (önbelleksiz: LibAFL'ın hedef
      klasörü ~4,4 GB, deponun 10 GB'lık önbelleği main'in işleriyle
      paylaşılır).
   2. Kendi zincirini geri yükler: `fuzz-libafl-corpus-parse_never_panics-*`.
      libFuzzer zincirini (`fuzz-corpus-parse_never_panics-*`) salt okur;
      bu iş onu hiç kaydetmez. İlk gece LibAFL zinciri boştur ve iş
      libFuzzer zincirinin en yeni derleminden başlar (#457: "on the
      minimized corpus").
   3. Geri yüklenen derlemi 4096 bayta keser ve libFuzzer ikilisiyle
      `-merge=1` ile boş klasöre birleştirir (ADR-0143 karar 4'teki gibi).
   4. LibAFL'ı bütçe (1800 s) boyunca koşar: birleşmiş derlem ve
      tohumların 4096 bayta kesilmiş kopyaları (`tests/ui/`,
      `tests/fuzz_regressions/`). Çıktısı `stamp` ile zaman damgalı loga
      gider; iş önüne `FUZZ-START`, ardına `FUZZ-END exit=<kod>` satırını
      yazar.
   5. LibAFL'ın derlemini 4096 bayta keser ve libFuzzer ikilisiyle yeniden
      oynatır (`-runs=0`, ADR-0143'ün bayrakları).
   6. "Fuzz health" (karar 5) derlemi `corpus_ok` ise kaydeder.
   7. Karşılaştırmayı yazar (karar 6). Artifact ve loglar her koşuda
      yüklenir (30 gün).
5. **Başarısızlıkta kapalı**, ADR-0143 karar 1'in LibAFL karşılığı
   (`fuzz_health.py check --engine libafl`):
   - LibAFL başladı: `FUZZ-START` satırı ve en az bir `(GLOBAL)` durum
     satırı;
   - yeniden oynatma bitti: `We imported N inputs from disk.` satırı
     (libFuzzer'ın `INITED`'i);
   - koşu bütçede bitti: `FUZZ-END exit=124`. 55 (bir girdi zaman aşımı),
     başka bir kod (çökme, abort, hata) ya da satırın olmaması (öldürülen
     ya da iptal edilen adım) kırmızıdır;
   - LibAFL `objectives: 0`'dan fazlasını bildirmedi;
   - gerçek fuzz süresi (`We imported` → `FUZZ-END`) bütçenin yarısından az
     değil.

   Kayıt koşulu (`corpus_ok`), ADR-0143 karar 5'in aynısı, bir farkla:
   birleştirme yoksa da (ilk gece libFuzzer derlemi boşsa) libFuzzer
   ikilisiyle yeniden oynatmanın `INITED` satırı aranır. Kapsam
   karşılaştırması libFuzzer ikilisinin cov/ft'siyle yapılır; LibAFL'ın
   kendi "edges" sayısı başka bir ölçüdür ve yalnız bilgi olarak yazılır.
6. **Gecenin karşılaştırması.** Her gece iş özetine (`GITHUB_STEP_SUMMARY`)
   iki sütunlu bir tablo yazar (`fuzz_health.py compare`):
   - derlem boyutu (dosya, bayt);
   - aynı libFuzzer ikilisiyle yeniden oynatmada cov/ft — iki tarafta da
     tohumlarla: libFuzzer'ın gecesi tohumları derlemine kopyalamaz,
     LibAFL kopyalar;
   - yeniden oynatmada yavaş girdi sayısı;
   - LibAFL'ın derleminin libFuzzer'ın derlemine ve tohumlara eklediği:
     `-merge=1`'in `MERGE-OUTER: N new files with F new features added;
     C new coverage edges` satırı;
   - gürültü: libFuzzer'ın derlemi aynı biçimde kendi kopyasına ve
     tohumlara birleştirilir; eklediği kenar sayısı (`N`) hedefin
     belirlenimci olmayan kapsamıdır, `C` onun üstünde bir şey söyler;
   - motorun kendi exec/s'si, gecenin kendi kazancı (`INITED` → son),
     gerçek fuzz süresi, bulunan crash, timeout, oom ve slow-unit sayısı.

   libFuzzer'ın sütunu, geri yüklenen derlemin anahtarındaki koşunun
   logundan (`gh run view --log`) okunur. Bir parça eksikse (derlem, log,
   birleştirme) adım kırmızıdır: karşılaştırması olmayan gece veri değildir.
7. **Saat:** 19:23 UTC. `fuzz-nightly.yml` 18:40'tadır ve sürekli durumda
   ~35 dk sürer; 43 dakika sonra libFuzzer'ın aynı akşamki derlemi genelde
   kaydedilmiştir. GitHub aynı gün kurulan zamanlanmış işleri yaklaşık
   aynı kadar geciktirir (ADR-0123). :00 ve :30 kullanılmaz. Özet
   karşılaştırdığı anahtarı adlandırır; önceki akşamınkiyle karşılaştırdığı
   gece de geçerlidir.
8. **Süre ve bitiş.** Deneme, birleştirmeden sonraki ilk zamanlanmış
   geceyle başlar ve **yedi geçerli gece** sürer: karşılaştırma adımı yeşil
   biten gece geçerlidir. İş, `TRIAL_END` (2026-12-31 UTC) geçince fuzz
   etmeden kırmızı olur: unutulan bir deneme fark edilmeden sürmez.
   Yedinci gecenin ardından ayrı bir görev yedi gecenin tablosunu #457'ye
   yazar ve karar 9'a göre karar verir.
9. **Karar ölçütleri.** Yedi geçerli gece üzerinden:
   - **Kalır** (yeni bir ADR ile kalıcı olur), şunlardan biri doğruysa:
     1. **Hata:** LibAFL en az bir yeni kök neden bulur: bir panik ya da
        çökme, 10 s'yi aşan bir girdi, ya da libFuzzer ikilisinde 2 s'yi
        aşan (`slow-unit`) bir girdi; aynı yedi gecede libFuzzer'ın gecesi,
        PR işi ve açık issue'lar onu bilmiyordur; girdi libFuzzer ikilisinde
        aynı sonucu verir.
     2. **Kapsam:** yedinci geçerli gecede LibAFL'ın derleminin
        libFuzzer'ın derlemine ve tohumlara eklediği kenarlar aynı gecenin
        gürültüsünü **en az 100 aşar** (`C − N ≥ 100`), ve son üç geçerli
        gecenin her birinde en az 50 (`C − N ≥ 50`). 100, libFuzzer
        gecesinin kendi derlemine bir gecede eklediğinden fazladır
        (2026-12-03…06'nın dört gecesinde, `INITED` → `DONE`: +73…+99 kenar,
        +700…+810 ft; koşular 47190834652, 47460804626, 47588366063,
        47690133037). Üç gecelik koşul tek bir şanslı geceyi ayıklar: LibAFL'ın
        bulduğunu libFuzzer'ın zinciri sonradan bulursa `C` düşer.
   - **Kaldırılır**, ikisi de doğru değilse. LibAFL'ın kendisinden kaynaklı
     kırmızı geceler (çalışma zamanının paniği, derleme, kurulum; bulunan bir
     hata ve GitHub kesintisi sayılmaz) yedi gecenin ikisini aşarsa da
     kaldırılır: güvenilmeyen gece işi her gece bakım ister.
   - **Geçiş** (libFuzzer'ın yerine LibAFL) bu denemenin seçenekleri
     arasında değildir: ters yön (libFuzzer'ın derleminin LibAFL'ınkine
     eklediği) ölçülmez ve kapıyı (ADR-0080) değiştirir; kendi ölçümü ve
     ADR'si gerekir.
10. **Maliyet.** Gece başına tahmin ~75 dk (60-90), yedi gecede ~9 saat
    Actions dakikası; libFuzzer gecesi ~35 dk'dır. Kalem kalem: araçlar
    ~3 dk (cargo-fuzz önbelleksiz kurulur), iki derleme ~4 dk (Docker'da,
    `ubuntu:24.04`, iki iş: libFuzzer 45 s, LibAFL 198 s), birleştirme
    ~5 dk (libFuzzer gecesinin 299 s'si), fuzz 30 dk, LibAFL derleminin
    yeniden oynatması ~5 dk, karşılaştırma ~25 dk (iki yeniden oynatma, iki
    birleştirme; her biri ~15 000 dosyayı okur). Adım sınırlarının toplamı
    işin sınırıdır: 195 dk. İlk gecenin gerçek süresi #457'ye yazılır;
    90 dk'yı aşan bir gece maliyeti karar 9'un ölçütlerine katar. Depo herkese açık; Actions dakikası ücretsizdir,
    ama iş, eşzamanlı 20 işlik havuzdan bir koşucuyu gece boyunca tutar.
11. **Sonunda.** Kaldırma kararında aynı PR iş akışını, `fuzz-libafl/`'ı,
    `.gitignore` satırlarını ve `fuzz_health.py`'nin LibAFL kısımlarını
    (`--engine libafl`, `compare` ve öz-testteki durumları) kaldırır,
    #457'ye tabloyu bağlar ve bu ADR'nin `Statü:` satırına sonucu not
    düşer (`Uygulandı — deneme <tarih>'te bitti, iş kaldırıldı`). Kalma
    kararı yeni bir ADR'dir (saat, bütçe, dakika, gerekirse kapı); bu ADR
    onunla `Yerini aldı:` olur. LibAFL'ın zinciri bu iş akışının
    önbellek anahtarıdır; kaldırıldığında kaydı yedi günde kendiliğinden
    düşer.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; karar dilin bir yazımını istemez.
2. **Çıkarım (İ2):** uygulanmaz. Denetim LibAFL'ın koştuğunu tahmin etmez;
   işin yazdığı `FUZZ-START`/`FUZZ-END` satırlarını ve LibAFL'ın kendi
   satırlarını okur, eksik satırı başarısızlık sayar.
3. **Anlam değişikliği (İ3):** dilin anlamı, üretilen SV, tanılar, fuzz
   hedefi ve iki libFuzzer işi aynı. Yeni: zorunlu olmayan bir gece işi.
4. **Niyet tahmini (İ4):** uygulanmaz.
5. **Metamorfik yeniden yazım:** uygulanmaz.

## Doğrulama

Ölçümler Docker'da, `rust` imajı (digest'le sabit) üstünde
`nightly-2026-12-01` ile; her koşu ayrı bir kapta, en çok 20 dakika.
Tohumlar `tests/ui/` ve `tests/fuzz_regressions/` (628 dosya), derlem
boş başlar.

- **Derleme.** Hedef dosyası değişmeden derlenir (2a). `ubuntu:24.04`'te iş
  akışının paketleriyle (`libclang-18-dev`, `libclang-rt-18-dev`,
  `llvm-tools`) iki ikili de derlenir; iki kilit dosyası `--locked` ile
  günceldir.
- **10 dakikalık koşular**, motor başına üç (2d). libFuzzer ADR-0143'ün
  bayraklarıyla ve `-seed=1..3`; LibAFL karar 4'ün komutuyla (tohumlar
  4096 bayta kesilmiş, `timeout --signal=INT`).

  | | libFuzzer (3 koşu) | LibAFL (3 koşu) |
  |---|---|---|
  | Yeniden oynatma / içe aktarma | 19-22 s | 34-36 s |
  | Gerçek fuzz | 580-582 s | 564-566 s |
  | exec/s (motorun kendi sayacı) | 46, 53, 43 | 4, 7, 13 |
  | Derlem | 2 273, 2 443, 2 119 dosya | 777, 865, 995 dosya (21-48'i 4096 bayttan uzun, en uzunu 5 766) |
  | libFuzzer ikilisiyle yeniden oynatma (tohumlarla), cov / ft | 18 375 / 70 260, 18 534 / 71 904, 18 114 / 69 219 | 15 709 / 52 555, 15 904 / 53 748, 16 196 / 55 264 |
  | Crash, timeout, slow-unit | 0 | 0 (objectives 0, çıkış 124) |
  | Tohum klasörleri | değişmedi (sha256) | değişmedi |

- **Birleşim** (`-merge=1`, libFuzzer ikilisi). LibAFL'ın derlemi
  libFuzzer'ınkine ve tohumlara: 80 dosya / 1 045 ft / 186 kenar,
  105 / 1 281 / 137, 194 / 1 636 / 238. Ters yönde (iki çiftte):
  1 605 / 18 725 / 2 830 ve 1 381 / 15 602 / 2 161. Gürültü (bir derlem
  kendi kopyasına): libFuzzer derlemi 73 / 122 / 33, LibAFL derlemi
  43 / 80 / 12.
- **Hız.** Tohumları kesmeden (60 KB'a kadar) LibAFL 1 exec/s'ye düşer;
  bu yüzden tohumlar kesilir. 170 s'lik denemelerde `-grimoire=0`,
  `-unicode=0`, `-skip_tracing=1` ve üçü birden 4-14 exec/s verdi (varsayılan
  3-13); girdiyi 4096 bayta kesen bir sonda hedefi (yalnız ölçüm için,
  depoda yok) 3 exec/s. Tek bir küçük tohumdan LibAFL 6 298, libFuzzer
  15 787 exec/s koşar. Yavaşlığın nedeni ayrılmadı; ne girdi boyu ne de
  tek bir aşama. Deneme varsayılan yapılandırmayı ölçer.
- **Büyük derlem.** Üç libFuzzer koşusunun birleşik derlemi (6 835 dosya):
  libFuzzer'ın yeniden oynatması 359 s; LibAFL'ın içe aktarması 420 s'de
  bitmedi (10 408 yürütme). Koşucuda gecenin ~14 800 dosyası için
  libFuzzer 243 s yeniden oynatır; LibAFL'ın ~1,5 katla ~400 s'si 1800 s'lik
  bütçenin yarısı kuralının içinde kalır. İlk gece bunu ölçer.
- **Regresyonlar** (2e). `tests/fuzz_regressions/`'ın 43 dosyası, tam
  boyuyla, iki ikilide de 0 ile çıkar.
- **Öz denetim** (`fuzz_health.py --self-test`, iki libFuzzer işinde ve bu
  işte koşar): sağlıklı LibAFL gecesi yeşil; 55 çıkışı, objective, öldürülen
  adım (`FUZZ-END` yok), bitmeyen ya da geç biten içe aktarma, `FUZZ-START`
  yok, durum satırı yok kırmızı; bütçenin tam yarısı geçer; derlem libFuzzer
  ikilisinin yeniden oynatmasıyla kaydedilir, yeniden oynatma yoksa ya da ft
  düştüyse kaydedilmez; karşılaştırma tablosu tam, eksik her parça adıyla
  kırmızı. libFuzzer işlerinin çıktısı gerçek bir gece logunda bayt bayt
  aynıdır.

## Sınırlar

- LibAFL'ın `-max_len`'i yoktur: mutasyonlar girdiyi 4096 baytın üstüne
  büyütebilir ve ayrıştırıcı uzun girdide yavaştır. Hedef dosyası
  değişmediği için girdi hedefte kesilmez. Ölçülen yavaşlığın nedeni bu
  değil (Doğrulama), nedeni bilinmiyor.
- Karşılaştırmanın libFuzzer sütunu o akşamki derleme bağlıdır; libFuzzer
  gecesi gecikir ya da kırmızı biterse önceki akşamınkiyle karşılaştırılır
  (özet anahtarı adlandırır).
- `C new coverage edges` libFuzzer ikilisinin ölçüsüdür; LibAFL'ın
  bulduğu, ama libFuzzer'ın sayacının ayırt etmediği bir davranış
  görünmez.
- Yerelde ölçülen exec/s koşucudakiyle aynı değildir (libFuzzer gecesi
  koşucuda ~140-190, yerelde ~45 exec/s); karar koşucudaki yedi geceye
  dayanır.

## Reddedilenler

- **Cargo özelliği** (`fuzz/` içinde `libafl` özelliği): hedefte
  `libfuzzer_sys` adlı paketi değiştirmek için ya hedef dosyası değişir ya
  da `fuzz/Cargo.lock` LibAFL'ın ~50 paketini taşır ve libFuzzer
  derlemesinin kilidi değişir. Ayrı paket hedefi değiştirmeden paylaşır,
  kendi kilidi ve hedef klasörü vardır.
- **LibAFL'ın kendi `-merge=1`'i:** 0.16.1'de bu hedefte paniğe gider.
- **Rust önbelleği** (`Swatinem/rust-cache`): LibAFL'ın hedef klasörü
  ~4,4 GB; deponun önbellek kotasını main'in işleriyle paylaşır.
- **PR işinde LibAFL:** #457 gece işini önerir; PR işi (ADR-0143 karar 6)
  ve zorunlu denetimler değişmez.
- **`bolero`** (#457'de düşünüldü): bir hedef için daha büyük adım.
