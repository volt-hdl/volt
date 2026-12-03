# ADR-0161: Volt.toml'un Tek Okuyucusu — Gerçek TOML Ayrıştırıcısı, Okunamayan Dosyada Çıkış Kodu 4, Hata Şiddetinde W0025

> Statü: Uygulandı — 2026-12-03
> Önceki karar: ADR-0042, ADR-0099 — ADR-0042'de `Volt.toml`'un satır tarayıcıyla okunması ve "TOML bağımlılığı alınmaz" cümlesi; ADR-0099 §4'te W0025'in uyarı şiddeti, "uyarı manifest başına süreçte bir kez üretilir" ve "proje kipinde kaynak bulunamayınca hata satırından önce basılır" cümleleri
> İlgili: ADR-0160 (hataya kapalı ilke; bu ADR onun karar 2'sinin uygulaması), ADR-0061 (Volt.toml araması ve tavanı aynı kalır), ADR-0089 (test keşfi; `[test] paths` girdileri denetlenir), ADR-0125 (iletiler ne oldu, neden, ne yapabilirsin düzeninde), ADR-0137 (aynı bilgi tek yerden okunur), ADR-0117 (gerçek hata derlemine `//~ EXIT n` biçimi)
> Issue: #222, #538
> Tarih: 2026-12-03
> Etkilenen: Kök `Cargo.toml` (`[workspace.dependencies]`: `toml`), `Cargo.lock`, `crates/volt-hir/Cargo.toml`, `crates/volt-hir/src/manifest.rs` (YENİ: tek okuyucu, `Manifest`, `ManifestError`, `Problem`, `LookupError`, `TestPath`, `SCHEMA`), `crates/volt-hir/src/manifest_lint.rs` (W0025 kurucuları; satır tarayıcı `check_manifest` kaldırıldı), `crates/volt-hir/src/unit_load.rs` (`Manifest` taşındı, satır tarayıcı ve `manifest_warnings_into` kaldırıldı; YENİ: `LoadError`), `crates/volt-hir/src/attrs.rs` (`UnenforcedLint::from_manifest` kaldırıldı, `discover` okuyucudan), `crates/volt-hir/src/extern_source.rs` (`project_root`), `crates/volt-diagnostics/src/emit.rs` (YENİ: `PlainError`, `render_plain`), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (W0025), `crates/volt-driver/src/main.rs` (`resolve_lang`, `manifest_lang`, `compile_all`; YENİ: `manifest_scope`), `crates/volt-driver/src/manifest_gate.rs` (YENİ), `crates/volt-driver/src/project.rs` (`load`), `crates/volt-driver/src/sim/discover.rs` (`project_files`), `crates/volt-driver/src/sim_lower.rs` (`FsTestFiles::for_test_file`), `crates/volt-driver/src/watch.rs`, `crates/volt-driver/tests/metamorphic_tests.rs` ve `crates/volt-driver/tests/metamorphic/check.rs` (`//~ EXIT n`), `tests/real_bugs/README.md`, `tests/real_bugs/222_invalid_volt_toml/` ve `tests/real_bugs/538_test_paths_not_a_list/` (YENİ); spec `cli-contract.md` §2, §4a ve §8 için yama bakımcıda

## Sorun

0.1.11'de `Volt.toml`'u dört elle yazılmış satır tarayıcı okuyordu
(`unit_load.rs` `Manifest::parse`, `attrs.rs`
`UnenforcedLint::from_manifest`, sürücüdeki `manifest_lang`,
`manifest_lint.rs` `check_manifest`). ADR-0042 bunu "TOML bağımlılığı
alınmaz" diye seçmişti. Her tarayıcı TOML'un bir alt kümesini kendince
okuyordu (ADR-0137'nin yasakladığı biçim: aynı bilgi birden çok yerde):

- Tek tırnaklı dize (`paths = ['tests']`, `src = 'rtl'`), çok satırlı
  dizi, boşluklu bölüm başlığı (`[ test ]`), noktalı anahtar
  (`package.src = "rtl"`) ve satır içi tablo geçerli TOML'dur ama yanlış
  okunuyordu: boş liste, tırnağı içinde bir yol ya da varsayılan.
  Çok satırlı `top = [ "Sub", ]` sessizce başka bir üst modül seçiyordu.
- Geçersiz TOML (`this is { not toml`) dosya kipinde hiç fark
  edilmiyordu: `volt build x.volt` varsayılanlarla derleyip 0 ile
  çıkıyordu (#222). Spec'in çıkış kodu 4'ü (cli-contract §2,
  "Volt.toml bozuk/eksik") hiç üretilmiyordu.
- Bilinen anahtarın yanlış tipi (`paths = 5`, `name = 5`) ve tanınmayan
  değeri (`unenforced_attributes = "alow"`, `lang = "de"`) sessizce
  varsayılana düşüyordu; `[test] paths`'in her biçim hatası `volt test`'i
  "0 passed" başarısına götürüyordu (#538).
- UTF-16 kaydedilmiş dosya (Windows PowerShell 5.1'in `>` ve `Out-File`
  varsayılanı) proje kipinde "no Volt.toml was found" diyordu.

## Karar

### 1. Tek okuyucu, gerçek TOML ayrıştırıcısı

`Volt.toml` bir kez, `volt-hir`'deki tek okuyucuyla (`manifest.rs`:
`Manifest::parse`, `Manifest::load`, `Manifest::lookup`) okunur. Okuyucu
gerçek bir TOML ayrıştırıcısı kullanır: `toml` crate'i, yalnız
ayrıştırıcı özelliğiyle (`default-features = false, features =
["parse", "std"]`: serde ve yazıcı yok), konumlu ağaç (`DeTable`)
üzerinden. Lisans MIT OR Apache-2.0; derlenen alt bağımlılıkları
`toml_parser`, `toml_datetime`, `serde_spanned` (MIT OR Apache-2.0) ve
`winnow` (MIT). `fuzz/` bu crate'leri kullanmaz.

Öteki her geçit (proje kipi, test keşfi, `[lint]` politikası, `[ui]
lang`, birim yükleyicisi, editör) okuyucunun sonucunu okur; dosyayı
yeniden ayrıştıran kod kalmaz. Yalnız dosyanın yerini isteyenler
(`extern_source::project_root`, test veri kökü, `--watch`) okumadan
aramayı (`find_manifest_dir`, ADR-0061) kullanır.

### 2. Şema

| Bölüm | Anahtar | Tip |
|---|---|---|
| `[package]` | `name` | dize |
| `[package]` | `src` | dize |
| `[package]` | `top` | dize ya da boş olmayan dize listesi |
| `[test]` | `paths` | boş olmayan dize listesi |
| `[lint]` | `unenforced_attributes` | `"allow"` ya da `"warn"` |
| `[ui]` | `lang` | `"en"` ya da `"tr"` |

Şema tek tablodur (`SCHEMA`); W0025 ve okuyucu ondan okur.

### 3. Okuyamadığı her şey hatadır

Aşağıdakilerin her biri bir `Volt.toml` hatasıdır; projeyi okuyan komut
(`check`, `build`, `run`, `verify`, `test`, `check-regmap`; dosya kipi
dahil) çıkış kodu 4 ile durur (cli-contract §2) ve hiçbir şey derlemez.
Okuyucu bütün sorunları dosyadaki sırayla bildirir.

- Geçersiz TOML (yinelenen anahtar, kapanmamış başlık dahil):
  ayrıştırıcının iletisi, satır ve sütun.
- UTF-8 olmayan dosya. UTF-16 (BOM'u ya da sıfır baytlarından tanınır)
  adıyla söylenir; "no Volt.toml was found" denmez. UTF-8 BOM'u
  okuyucuda atılır ve kabul edilir.
- Bilinen anahtarın yanlış tipi: ileti beklenen ve bulunan tipi
  adlandırır (`'paths' in [test] of Volt.toml must be a list of strings,
  not a string`), help doğru yazımı gösterir.
- Boş liste (`top = []`, `paths = []`) ve listede boş dize: hiçbir şey
  adlandırmayan değer, varsayılana düşmez.
- Tanınmayan değer: ileti değeri ve geçerli değerleri sayar
  (`'lang' in [ui] of Volt.toml is "de"; Volt reads "en" or "tr"`).
- Tablo olmayan bölüm (`test = 5`, `[[test]]`).
- Bilinmeyen anahtar ve bölüm, bölüm dışı anahtar, `[dependencies]` ve
  `[package.x]` gibi alt tablo: **W0025**, karar 4.

### 4. W0025 hata şiddetindedir

W0025 kodunu, konumunu ve bilinen ada bir iki harf uzak yazımda "did you
mean" makine önerisini korur (gidiş-dönüş testi ve LSP quick fix
aynı kalır), ama şiddeti **hata**dır ve komut çıkış kodu 4 ile durur.
Gerekçe: yanlış yazılmış bir anahtar (`scr`) ayarını varsayılanda
bırakır; uyarıyla geçmek "Sorun" bölümündeki sessiz yanlışı yeniden
açar. Yeni kod almamak için kod `W` ile başlamaya devam eder;
`volt explain W0025` bunu söyler. `= reason:` satırı o bölümde Volt'un
okuduğu anahtarları ya da okuduğu bölümleri sayar. Tanı artık süreç
başına bir kez değil, okuyucunun her sonucunda üretilir; komut onu
gördüğü yerde durduğu için yinelenmez.

### 5. Kim okur, kim durur

- **Projeyi okuyan komutlar** işe başlamadan `Volt.toml`'u okur
  (`manifest_gate`): dosya kipinde dosyanın dizininden, proje kipinde
  çalışma dizininden yukarı ilk `Volt.toml` (ADR-0061). `volt test` onu
  her koşuda kendi keşfinde okur; `--watch` bozuk dosyada durmaz, her
  koşu hatayı basar, dosya düzelince sonraki koşu başlar.
- **Yalnız `[ui] lang` için okuyanlar** (`explain`, `doctor`, `new`,
  `init`, `lsp`) okunamayan dosyada hata vermez, İngilizceye düşer.
  `[ui] lang` önceki gibi yalnız çalışma dizinindeki dosyadan okunur.
  Hatalı bir dosyada `[ui] lang` okunabildiyse hatalar o dilde basılır.
- **Editör** (LSP): okunamayan dosyada lint politikası `warn`'dır (güvenli
  yön) ve birim yerine tek dosya analizi yapılır; hata editörde
  gösterilmez (ADR-0160 "Sonraya kalanlar").

### 6. İletilerin biçimi

Kodsuz hatalar (`PlainError`, `render_plain`) kodlu tanıyla aynı
düzende basılır (ADR-0125: ne oldu, neden, ne yapabilirsin): `error:`
satırı; konum varsa `┌─ Volt.toml:satır:sütun`, kod parçası ve etiket;
`= reason:`; `= help:`. Kod olmadığı için `= for more:` satırı yoktur.
Hiç test koşmayan `volt test`'in iletisi (ADR-0160 karar 4) aynı
düzendedir, konumsuz. `--format json`'da kodlu tanılar (W0025) zarfta
(`success: false`), kodsuz hatalar stderr'de insan düzenindedir (proje
kipinin öteki kullanım hataları gibi); `--format short`'ta kodlu tanılar
kısa satır, kodsuz hatalar insan düzenindedir.

### 7. `[test] paths` girdileri

Her girdi `Volt.toml`'un dizinine göredir ve var olmalıdır; dosyaysa adı
`_test.volt` ile bitmelidir. Değilse `volt test` ve argümansız `volt
check` çıkış 4 ile durur; ileti girdiyi `Volt.toml`'daki yeriyle
gösterir (ADR-0160 karar 3). Test keşfi bir kez yazılıdır
(`discover_test_files`); `volt test` ve argümansız `volt check` aynı
sonucu okur.

### 8. Gerçek hata derlemi: `//~ EXIT n`

`tests/real_bugs/` girdisi artık `//~ EXIT n` yazabilir: `volt check`
o kodla çıkar ve hiçbir tanı kodu bildirmez. Bir tanı koduna ulaşmadan
duran hatanın (okunamayan `Volt.toml`) yeniden üretimi böyle yazılır
(#222, #538).

## Sonuçlar

- Geçerli TOML'un bütün yazımları doğru okunur. Önce sessizce başka
  sonuç veren girdiler (çok satırlı `top`, tek tırnaklı `paths`) şimdi
  yazıldıkları gibi okunur; önce sessizce geçen girdiler (geçersiz
  TOML, yanlış tip, tanınmayan değer, bilinmeyen anahtar, UTF-16) şimdi
  çıkış 4'tür. Hepsi sessiz yanlışın düzeltmesidir (ADR-0100, son hane);
  `CHANGELOG.md`'de "Davranış değişikliği".
- Depodaki her `Volt.toml` (örnekler, şablonlar, `volt new`/`volt init`
  çıktısı, testler) hatasız okunur; derleyicinin öteki çıktısı değişmez.
- Yeni bağımlılık: `toml` (ve dört alt bağımlılığı).
- Davranış matrisi (`fail_closed_tests.rs`) her alanı ve her dosya
  biçimini sınar.
- Spec: cli-contract §2 (hiç test koşmayan `volt test`: 2), §4a
  (`Volt.toml`'un okunması, hatalar, kodlama) ve §8 (`[test] paths`
  girdileri, 0 test) için yama bakımcıdadır.

## Seçenekler

- **Elle tarayıcıları katılaştırmak:** tanımadığı biçimi hata yapmak
  bağımlılık istemez, ama geçerli TOML'u reddeder ve kök sınıfını (her
  tarayıcı kendi TOML alt kümesi) korur. Reddedildi.
- **W0025'i uyarı bırakmak, bilinmeyen anahtarda çıkış 0:** yanlış
  yazılmış anahtar ayarı varsayılana düşürür; uyarı CI'da görünmez.
  Reddedildi (bakımcı kararı, 2026-12-03).
- **Bilinmeyen anahtara yeni bir E kodu:** yeni tanı kodu son haneye
  girmez ve W0025'in önerisi, gidiş-dönüş testi ve quick fix'i zaten
  vardır. Reddedildi; kod `W` ile kalır, şiddet hatadır.
- **Yalnız dil için okuyan komutlarda da çıkış 4:** `volt explain` ya da
  `volt new` bozuk bir `Volt.toml`'un yanında çalışamaz olurdu; dil bir
  görünüm ayarıdır, projenin anlamını değiştirmez. Reddedildi.
- **`serde` ile tipli okuma (`toml::from_str`):** iletiler serde'nin
  metni olurdu, Volt'un üç parçalı iletisi ve geçerli değer listesi
  değil; konumlu ağaç (`DeTable`) her iletiyi Volt'un yazmasına izin
  verir. Reddedildi.
