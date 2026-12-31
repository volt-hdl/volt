# ADR-0100: 1.0 Öncesi Sürüm Politikası — 0.x Numaraları, Yalnız Son Sürüm, "Behavior changes", Sürümle Eşleşen Kitap

> Statü: Kısmen yerini aldı: ADR-0105 — §3'te notun kaynağı: taslak Release'in notu CHANGELOG bölümü değil, İngilizce `docs/release-notes/vX.Y.Z.md`'dir ve "Behavior changes" bölümü iş akışında denetlenir; kalanı yürürlükte, kitap düzeni (§6) kuruldu; v0.1.0'dan beri sürümler bu politikayla çıkıyor
> İlgili: ADR-0093 (sürüm iş akışı: tag → taslak Release; bu ADR numaranın anlamını, notların biçimini ve desteği belirler), ADR-0022 (kullanıcı IP'si için SemVer — `@version`/`@abi_version`; Rezerve kalır, 1.0'ın önkoşulu olan SemVer sözünün parçasıdır), ADR-0096 (Pages düzenini genişletir: kurulum betikleri kökte ve her zaman main'den, kitabın kökü son sürüm), ADR-0114 (sessiz yanlış düzeltmesi olarak son hanede, v0.1.2), ADR-0118 (kaçış kuralları: bütün adımlar v0.2.0'da, çünkü son hanede yeni tanı kodu ve yeni seçenek yok), genişletildi: ADR-0119 (geçiş uyarısı), ADR-0120 (sessiz yanlış düzeltmesi olarak son hanede, v0.1.3: işaretli `>>`'nin sabit miktarı SV'de `>>> (w-1)`), ADR-0121 (sessiz yanlış düzeltmesi olarak son hanede: hakem ve Docker imajı Verilator 5.054, #309), ADR-0122 (değer korumalı SV düzeltmesi son hanede: SV metni değişir, her değer aynı kalır, geçerli tasarımda duran bir Volt komutu artık durmaz; ilk örnek #303), ADR-0124 (sessiz yanlış düzeltmesi olarak son hanede, v0.1.3: `sync()` reset taşımaz, reset portuna yalnız reset giriş portu bağlanır; önceden kabul edilen girdiyi reddeder), ADR-0125 (tanı metni: ileti, neden, not, help, explain ve makine önerisinin içeriği koşullu olarak son hanede değişebilir; makine önerisi değişen kodlar "Behavior changes"te), ADR-0127 (E5010'un tavsiyesi: tanı metni ADR-0125 §7 ile son hanede, v0.1.3; SV ve tetikleyici değişmez), ADR-0130 (sessiz yanlış düzeltmesi olarak son hanede, v0.1.3: benzetimi kesilen `volt test` koşusu artık 5 ile düşer; olağan koşu değişmez), ADR-0131 (sessiz yanlış düzeltmesi olarak son hanede, v0.1.3: alanına sığmayan literalli bütün-struct karşılaştırması artık E8512 alır ya da koşuda düşer), ADR-0132 (sessiz yanlış düzeltmesi olarak son hanede, v0.1.3: takma adlı ya da sabit ifadeli genişlikteki porta sığmayan test değeri artık E8512/E8510 alır ya da koşuda düşer), ADR-0135 (§6'nın düzeni yeni adreste aynı: kök https://volthdl.org/, `/dev/` https://volthdl.org/dev/; eski adres yönlenir), ADR-0160 (hataya kapalı ilkenin düzeltmeleri sessiz yanlış istisnasıyla son haneye girer), ADR-0184 (§2'ye dar istisna: main sonraki orta haneye ait ilk değişikliği aldıktan sonra main'den çıkan sürüm o orta hanedir; sessiz yanlış düzeltmesi son etiketten açılan tek sürümlük geçici bir yama dalından çıkabilir)., ADR-0197 (literal ağacının değeri ve sığmayan ağaçta E2010, #793), ADR-0198 (son hanede geçiş uyarısı W2018), ADR-0199 (son hanede geçiş uyarısı W2019)
> Tarih: 2026-10-04
> Etkilenen: `.github/workflows/book.yml` (kök = son sürümün kitabı, `/dev/` = main), `book/tools/assemble_site.py`
> (YENİ: bantlar ve site birleştirme), `.github/workflows/README.md`,
> `scripts/check-consistency.{ps1,sh}` (kontrol 13, 15, 17: `/dev/` adresleri),
> `docs/roadmap.md`, `AGENTS.md` (YENİ), `CHANGELOG.md`

## Sorun

Sürüm iş akışı (ADR-0093) ve kurulum betikleri (ADR-0096) hazır, ama
sürüm numarasının ne vaat ettiği yazılı değil: v0.1'den sonra hangi
değişiklik hangi haneyi artırır, eski sürüm düzeltme alır mı, sürüm notu
neyi söylemek zorunda, ne zaman sürüm çıkar. Yol haritası 1.0'ı bir
kararlılık sözüyle tanımlıyor, ama o sözün önkoşulları da yazılı değil.

İkinci sorun kitap: GitHub Pages her main push'unda main'in kitabını
yayımlıyor. İlk sürümden sonra kurulan ikili (en son sürüm) ile kitabın
anlattığı dil (main) birbirinden uzaklaşır: kitapta main'e yeni giren bir
özellik, kurulu sürümde E0001 verir.

Depoda `v0.1.0-f1`, `v0.2.0-f2`, `v0.3.0-f4` etiketleri var. Bunlar
geliştirme aşaması (F1, F2, F4) işaretleridir, sürüm değildir: Release'leri
yoktur ve kitap içermezler. SemVer önceliğinde `v0.2.0-f2`, `v0.1.0`'dan
büyük sayılır; "en son `v*` etiketi"ni safça seçen bir araç yanlış etiketi
bulur.

## Karar

### 1. 0.x numaralarının anlamı

Sürüm etiketi tam olarak `vX.Y.Z` biçimindedir (sonek yok). 1.0'a kadar
`X = 0`:

- **Orta hane (`0.Y.0`):** yeni özellik ve olası bozucu değişiklik. Önceden
  derlenen kodun hata vermesi, üretilen SV'nin değişmesi, bir tanı kodunun,
  çıkış kodunun, CLI seçeneğinin ya da JSON alanının değişmesi orta hane
  ister.
- **Son hane (`0.Y.Z`, `Z > 0`):** yalnız düzeltme. Yeni özellik, yeni
  seçenek, yeni tanı kodu yoktur. Tek istisna sessiz yanlıştır: başarılı
  görünüp yanlış sonuç veren bir hatanın düzeltmesi, önceden kabul edilen
  girdiyi reddedebilir; bu durumda son hanede çıkabilir ve "Behavior
  changes"te yazılır.

Bu, Cargo'nun 0.x yorumuyla aynıdır (`0.Y` uyumluluk sınırıdır). Sonekli
etiket (`-rc1`, `-fN` gibi) sürüm değildir; Release'i "pre-release" olarak
yayımlamak ADR-0093'e göre zaten yoktur. Eski aşama etiketleri tarih kaydı
olarak kalır; yeni sonekli etiket açılmaz.

### 2. Yalnız en son sürüm desteklenir

Düzeltmeler main'e girer ve sıradaki sürümle çıkar; eski bir sürüme geri
taşıma (backport) ve bakım dalı yoktur. Bir hata raporu en son sürümde ya
da main'de yeniden üretilmelidir. Kurulum betikleri her zaman en son sürümü
kurar (ADR-0096) ve kitabın kökü en son sürümü anlatır (§6).

### 3. Her sürüm notunda "Behavior changes" bölümü

Her sürümün notu (taslak Release, `CHANGELOG.md`'deki sürüm bölümünden
alınır — ADR-0093) `### Behavior changes` başlıklı bir bölümle başlar. O
bölüm, aynı girdiyle önceki sürümden farklı sonuç veren her değişikliği
listeler: önceden derlenen kodun artık hata ya da uyarı vermesi, üretilen
SV, SVA, SDC ya da sürücü çıktısının değişmesi, tanı kodu, çıkış kodu, CLI
seçeneği, varsayılan değer ya da JSON alanı değişikliği. Değişiklik yoksa
bölüm "None." der; bölüm hiçbir zaman atlanmaz. Başlık İngilizcedir, çünkü
Release notları kullanıcıya dönüktür ve araçlarla aranabilir olmalıdır.

Gündelik `CHANGELOG.md` girdileri Türkçe kalır ve davranış değişikliklerini
bugünkü gibi "**Davranış değişikliği.**" diye işaretler. Sürüm kesilirken
(ADR-0093 tarifi, adım 1) bu işaretli maddeler `### Behavior changes`
altında toplanır.

### 4. Sürüm sıklığı içeriğe göre

Sürüm takvime göre değil, içeriğe göre çıkar: main'de kullanıcıya dönük
bir iyileştirme biriktiğinde ve CI yeşilken. Sessiz yanlış düzeltmesi
beklemeden bir son hane sürümü gerektirir. Sabit tarih ya da sabit aralık
vaat edilmez (yol haritasının "No dates" kuralıyla aynı).

### 5. İlk sürüm v0.1.0; 1.0'ın önkoşulları

İlk sürüm `v0.1.0`'dır (`Cargo.toml` bugün `0.1.0`). Kararlılık sözü
yoktur: sözdizimi, tanılar ve çıktı sonraki her orta hanede değişebilir.

1.0 şu üç önkoşul karşılanmadan çıkmaz; her biri kendi ADR'sini ister:

1. **SemVer sözü:** Volt'un kendisi için kamuya açık arayüzün yazılı tanımı
   (dil, tanı kodları, CLI ve çıkış kodları, JSON şemaları, üretilen SV'nin
   ad eşlemesi) ve hangi değişikliğin büyük hane istediği. Kullanıcı IP'si
   için `@version`/`@abi_version` denetimleri (ADR-0022) bu sözün
   parçasıdır.
2. **`volt.lock`:** bir sürüm derlemesinin girdilerini kaydeden kilit
   dosyası ve `volt build --release` (ADR-0015).
3. **Paket yönetimi:** `Volt.toml`'dan başka Volt paketlerine sürüm
   çözümlemeli bağımlılık (ADR-0017, ADR-0042).

### 6. Kitap sürümle eşleşir

GitHub Pages sitesi (`book.yml`) üç parçadan kurulur:

| Yol | İçerik | Uyarı bandı |
|---|---|---|
| `/` (kök) | En büyük `vX.Y.Z` etiketinin `book/`'u | yok |
| `/` (kök), henüz sürüm etiketi yokken | main'in `book/`'u | "pre-release": henüz sürüm yok, kitap main'i anlatır |
| `/dev/` | Her zaman main'in `book/`'u | "development version": son sürümde olmayan özellikler içerebilir, sürümün kitabı köktedir |
| `/install.ps1`, `/install.sh` | Her zaman main'in `scripts/install/`'u | — |

- Etiket seçimi yalnız `^v[0-9]+\.[0-9]+\.[0-9]+$` kalıbına uyan
  etiketlere bakar, sürüm sıralamasıyla (`git tag --sort=-v:refname`).
  Aşama etiketleri ve sonekli etiketler seçilmez.
- Kurulum betikleri sürümden bağımsızdır (her zaman `releases/latest`
  indirirler), bu yüzden düzeltmeleri bir sonraki main push'unda yayına
  girer (ADR-0096 ile aynı).
- Kitap main push'unda, sürüm etiketi push'unda ve elle yeniden kurulur;
  PR'da site aynı adımlarla kurulur, yayımlanmaz.
- Bugün var olan adresler bozulmaz: kökteki her sayfa yerinde kalır,
  `/dev/` yalnız eklenir. İlk sürümden sonra kök o sürümün kitabıdır:
  main'e sürümden sonra eklenen ya da adı değişen bir sayfa kökte bir
  sonraki sürüme dek yoktur, `/dev/` altında vardır. README ve yol
  haritası böyle bir sayfaya `/dev/` adresiyle bağlanır.
- `volt explain` bağlantıları kökü gösterir; en son sürümün bağlantısı o
  sürümün kitabına gider (yalnız son sürüm desteklendiğinden eski sürüm
  için ayrı kitap yoktur, §2).
- Tutarlılık denetimi: kontrol 15 kök ve `/dev/` kitap adreslerini
  (`https://volt-hdl.github.io/volt/[dev/]<ad>.html`) main'in
  `book/src/<ad>.md`'sine eşler; kontrol 17 `volt explain`'de `/dev/`
  bağlantısını, kontrol 13 `/dev/` altındaki kurulum betiği adresini
  reddeder; kontrol 13 yayımlanan betik adlarını `book.yml`'nin kök
  kopyasından okumaya devam eder. Kontrol 15 bir kök adresinin sürüm
  etiketinin kitabında da olduğunu denetlemez (yukarıdaki madde).
- Bir sürüm etiketi silinirse (ör. sürüm işi düştü) kök bir sonraki main
  koşusuna dek o etiketin kitabını gösterir; etiketi silen
  `gh workflow run book.yml --ref main` ile siteyi yeniden kurar.

## Gerekçe

- 0.x'te orta haneyi bozucu saymak, Cargo ve crates.io ekosisteminin
  okurun zaten bildiği yorumudur; ayrı bir "0.x'te her şey kırılabilir"
  kuralından daha çok bilgi verir: son hane güvenle yükseltilebilir.
- Tek bakımcılı bir projede birden çok sürümü desteklemek, düzeltmeleri
  geciktirir; kurulum betikleri zaten en son sürümü kurar.
- "Behavior changes" bölümünün zorunlu olması ve "None." ile kapatılması,
  okurun bölümün unutulmasıyla boş olmasını ayırt etmesini sağlar.
  Projenin v0.1 kuralı (başarılı görünüp yanlış sonuç veren hata kalmaz)
  çoğu düzeltmeyi davranış değişikliği yapar; bunların görünür olması
  gerekir.
- Kitabın sürümü izlemesi, kurulumdan sonra okurun ilk denediği örneğin
  çalışmasını sağlar; `/dev/` katkıcılara ve main'den derleyenlere açık
  kalır.

## Alternatifler

- **Kitap her zaman main'den** (bugünkü hâl): ilk sürümden sonra kitap ile
  kurulu ikili uzaklaşır. Reddedildi.
- **Her sürüm için ayrı yol** (`/v0.1/`, `/v0.2/`): yalnız son sürüm
  desteklendiğinden eski kitaplar okuru eski sürüme yönlendirir. Gerektiğinde
  sonra eklenebilir; bugün yok.
- **Kök için en son yayımlanmış Release** (etiket yerine): taslak Release
  yayımlanana dek kök eski kalır, ama etiketlerden ayrı bir API çağrısı ve
  jeton ister. Etiket kalıbı yeterli: tag ile Release yayımı arasındaki
  aralık kısadır (ADR-0093 tarifi).
- **Takvimli sürüm** (ör. aylık): tek bakımcıyla boş sürümler ya da yarım
  özellikler doğurur. Reddedildi.

## Sonuçlar

- `.github/workflows/README.md`'nin sürüm tarifi "Behavior changes"
  bölümünü ve etiket biçimini söyler; Pages düzeni orada kısaca yazılıdır.
- `CHANGELOG.md`'nin "Yayımlanmadı" bölümündeki "Davranış değişikliği"
  maddeleri v0.1.0 kesilirken `### Behavior changes` altında toplanır
  (v0.1.0 ilk sürüm olduğu için "None." da yazılabilir; önceki sürüm yok).
- İleride: `release.yml`'nin sürüm işi, sürüm bölümünde `### Behavior
  changes` başlığı yoksa düşebilir. Bugün tarifte elle denetlenir.
- Eski kitabı yeni mdBook sürümüyle derlemek bozulabilir; o durumda
  `book.yml`'deki sabit `MDBOOK_VERSION` ile etiketin kitabı birlikte
  düşünülür.
