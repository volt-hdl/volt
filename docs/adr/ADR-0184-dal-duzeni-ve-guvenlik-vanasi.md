# ADR-0184: Dal Düzeni — Tek main, Orta Hane Sınırı ve Sessiz Yanlış İçin Güvenlik Vanası (ADR-0100 §2'ye Dar İstisna)

> Statü: Kabul edildi — 2026-12-20 (bakımcı kararı)
> İlgili: ADR-0100 (§2'ye dar istisna: sessiz yanlış düzeltmesi için son etiketten açılan, tek sürümlük geçici yama dalı; bakım dalı ve geri taşıma yine yok)
> Tarih: 2026-12-20 (bakımcı kararı 2026-12-17, "v0.2.0 yön kararları" notu, Karar 2: seçenek A ve güvenlik vanası; kabul 2026-12-20: sınırın işareti CHANGELOG paragrafı, erken orta hane ölçütü dört soru, vanadan sonra main'in sürüm numarası 0.Y.Z, vananın taşıyamadığı düzeltmenin kuralı §7)
> Etkilenen: yalnız süreç: `RELEASING.md` ("Which branch a patch release comes from" yeniden yazıldı, YENİ alt bölüm "The safety valve"), `CHANGELOG.md` (orta hane sınırının işareti, §3). Kod ve iş akışı değişikliği yok.

## Sorun

ADR-0100 §2'ye göre düzeltmeler main'e girer ve sıradaki sürümle çıkar;
geri taşıma ve bakım dalı yoktur. Bu, main'de yalnız son hane
kurallarını geçen değişiklikler varken sorunsuz işler: her sürüm main'den
çıkar. v0.2.0'a ait ilk değişiklik (ör. işlem genişliği, #266; ADR-0118'in
adımları) main'e girdiği anda iki kural çatışır:

- ADR-0100 §1: o değişiklik bir son hane sürümüyle çıkamaz.
- ADR-0100 §4: sessiz yanlış düzeltmesi beklemeden bir son hane sürümü
  ister; RELEASING "Scope" bunu üç günlük pencereyle sınırlar.

main'deki 0.2 işi yarımken bir sessiz yanlış düzeltmesi gelirse main'den
ne 0.1.x (0.2 değişikliğini taşır) ne de 0.2.0 (yarım iş taşır) çıkabilir.
RELEASING.md "Which branch a patch release comes from" bu kararı açık
bırakıyor ve "o ADR yokken her adım main'den başlar" diyor. Bu ADR o
kararı verir.

## Karar

### 1. Tek main

Kalıcı dal yalnız `main`'dir. `next` dalı (gelecek orta hanenin işleri
için) ve `release/0.Y` bakım dalı açılmaz. Her sürüm, orta hane de son
hane de, main'deki bir commit'e etiketlenir; tek istisna §4'teki vanadır.

### 2. Orta hane sınırı

"0.(Y+1)'e ait değişiklik", `CHANGELOG.md` maddesi RELEASING'in son hane
kurallarını ("The patch rules": ADR-0100 §1 ve onu genişleten ADR'ler,
bugün ADR-0119 İ3, ADR-0122, ADR-0125 §7) geçmeyen her değişikliktir.
Geçiş uyarısı (ADR-0119 İ3) ve değer korumalı SV düzeltmesi (ADR-0122)
son hanede kalır; bunlar sınırı geçirmez.

Böyle bir değişikliğin main'e merge edildiği commit **sınır commit'idir**.
Sınır commit'inden sonra main'den çıkan her sürüm `0.(Y+1).0` ya da
sonrasıdır: 0.Y.x serisi main'de orada biter. Sınırdan önce main'den
0.Y.x çıkmaya devam eder (bugünkü RELEASING).

### 3. Sınırın işareti: `CHANGELOG.md`'de sabit bir paragraf

Sınırı geçiren PR, `## [Yayımlanmadı]` başlığının hemen altına şu
paragrafı yazar (sayılar örnektir):

```markdown
**0.2.0'a ait (ADR-0184).** Bu bölümde 0.1.x'in son hane kurallarını
geçmeyen değişiklik var: main'den çıkan sıradaki sürüm 0.2.0'dır. Sınırı
geçen ilk değişiklik #NNN (YYYY-AA-GG). 0.2.0 işleri: #NNN.
```

Sonraki her 0.2 PR'ı kendi numarasını "0.2.0 işleri" listesine ekler ve
kendi maddesinde bunu söyler. Paragraf, sınır geçilmeden önce yazılmaz;
0.2.0'ın sürüm PR'ı (RELEASING 1b) onu kaldırır, listesi sürüm notunun
özetine girer.

Gerekçe: işaretin amacı, main'in 0.1.x'ten çıktığı anın herkesçe ve her
commit'te görülmesidir. Paragraf depodadır: `git show <commit>:CHANGELOG.md`
herhangi bir commit için sınırın geçilip geçilmediğini söyler, sürüm PR'ı
onu zaten okur (RELEASING "Before release day"), §5'in ölçütü ondaki
listeyle başlar. PR etiketi (label) git geçmişinde yoktur, bir commit'ten
okunamaz ve unutulduğu fark edilmez; main'in sürüm numarasını
`0.2.0-dev` yapmak `volt --version`'ı, golden kayıtları ve `release.yml`'nin
sürüm denetimini değiştirir. İkisi seçilmedi (aşağıda "Reddedilenler").

### 4. Güvenlik vanası

Şu üç koşul birlikte tutarsa, sürüm main'den değil son etiketten açılan
kısa ömürlü bir daldan çıkar:

1. main sınır commit'ini geçmiş (§3'teki paragraf var);
2. bir sessiz yanlış düzeltmesi main'e merge edilmiş ve RELEASING
   "Scope"un penceresi içinde çıkması gerekiyor;
3. §5'in ölçütü tutmuyor: main'deki 0.2 işleri birlikte çıkamaz.

Vananın adımları:

1. **Dal.** Bakımcı son etiketten `patch/0.Y.Z` dalını açar; `Z` son
   etiketin son hanesi artı birdir (v0.1.22 → `patch/0.1.23`).
2. **Alınan commit'ler.** Yalnız penceredeki sessiz yanlış
   düzeltmelerinin main'deki commit'leri, `git cherry-pick -x` ile ve
   içerdikleri her şeyle: düzeltme, testleri (`tests/real_bugs/`,
   `tests/ui/`), `known_failures.json`, `KNOWN_MISSES` ve `exclude_re`
   değişiklikleri, kitabın "Known bugs" maddesinin kalkması. Başka
   hiçbir şey alınmaz: 0.2 işleri, geliştirici notu düzeyindeki
   yeniden düzenlemeler ve sessiz yanlış olmayan düzeltmeler 0.2.0'ı
   bekler. Uyarlama yalnız eski koda uymak için olabilir (ad, konum,
   çakışma); düzeltme 0.2 koduna dayanıyorsa vana kullanılmaz (§7).
3. **Sürüm PR'ı.** Seçilen commit'ler ve RELEASING'in 1a-1e adımları tek
   bir PR'da, tabanı `patch/0.Y.Z`: sürüm numarası, `## [Yayımlanmadı]`
   altında düzeltmelerin maddeleri ve onun `## [0.Y.Z]`'ye dönüşmesi,
   `docs/release-notes/v0.Y.Z.md`, README ve kitap o dalda. Çatışan
   `.test-baseline` ve `.github/badges.json` elle seçilmez, dalda
   `check-consistency -Update` ile yeniden üretilir. PR açıklaması her
   main commit'ini dalda karşılığı olan commit'le eşler.
4. **CI.** Dala doğrudan push yok; dala her şey PR'la girer. PR'da
   `ci.yml`, `book.yml`, `mutants.yml`, `mutants-exclusions.yml` ve
   `known-failures.yml` koşar (tetikleyicileri `pull_request`, dal
   süzgeci yok). Dalın kuralı (ruleset) olmadığından main'in 10 zorunlu
   denetimi GitHub tarafından zorlanmaz: bakımcı onları adlarıyla, logda
   (AGENTS.md "Verifying CI from the logs") denetler. Kuru koşu
   `gh workflow run release.yml --ref patch/0.Y.Z` ile (ADR-0105 §1),
   gece koşuları (RELEASING 3) dalda elle başlatılır, çünkü zamanlanmış
   koşular yalnız varsayılan dalda koşar.
5. **Etiket.** Bakımcı `v0.Y.Z`'yi `origin/patch/0.Y.Z`'nin ucuna koyar ve
   push eder; RELEASING 5-8 değişmeden uygulanır.
6. **Main'e kayıt.** Etiketten sonra bir PR main'e üç şey getirir: (a)
   `CHANGELOG.md`'de `## [0.Y.Z] - <tarih>` bölümü, daldakinin aynısı,
   `## [Yayımlanmadı]` ile önceki sürüm bölümünün arasına; düzeltmelerin
   maddeleri `## [Yayımlanmadı]`'dan çıkar; (b)
   `docs/release-notes/v0.Y.Z.md`; (c) main'in sürüm numarası `0.Y.Z`
   (RELEASING 1a'nın komutu) ve README'nin durum satırı. Böylece
   RELEASING'in "main'in sürümü son sürümünkidir" önkoşulu korunur ve
   0.(Y+1).0'ın sürüm PR'ı özel bir durum taşımaz. Kitabın kaydedilmiş
   çıktıları main'de değişmez (`/dev/` main'i anlatır).
7. **Dalın silinmesi.** RELEASING 8'den sonra bakımcı dalı siler
   (`git push origin --delete patch/0.Y.Z`). Etiket commit'i tutar;
   kitabın kökü ve Release etikete bağlıdır, dala değil.

Dal tek bir sürüm içindir. Sınır geçilmiş kaldıkça yeni bir sessiz yanlış
yeni bir vana ister: yeni dal, yeni son etiketten (`v0.1.23` →
`patch/0.1.24`).

### 5. Erken 0.(Y+1).0 ile vana arasındaki ölçüt

Pencere açıldığında (sınırdan sonra main'e merge edilen ilk sessiz yanlış
düzeltmesiyle) bakımcı §3'teki listedeki her 0.2 PR'ı için şu dört
soruyu sorar. Hepsi her PR için "evet" ise main'deki 0.2 işleri birlikte
çıkabilir ve 0.(Y+1).0 main'den erken çıkar; birinde "hayır" varsa vana
kullanılır (vananın taşıyamadığı düzeltme için §7):

1. **Kendi başına tamam.** PR'ın uyguladığı ADR'nin bu PR'la başlayan
   kullanıcıya görünen değişikliği main'de bitmiş: o değişiklik için
   ADR'nin saydığı adımlardan main'de olmayan, açık bir PR'a ya da issue'ya
   bırakılmış adım yok. ADR'si adımlarını ayrı sürümlere bölüyorsa, main'de
   bitmiş adımlar o bölmede tek başına çıkabilecek bir yerde duruyor.
2. **Behavior changes maddesi.** PR'ın `CHANGELOG.md` maddesi
   "**Davranış değişikliği.**" işaretlidir ve dört şeyi söyler: 0.Y.x ne
   yapıyordu, şimdi ne oluyor, kimi etkiler, kullanıcı ne yapmalı. Madde
   sürüm notunun `## Behavior changes` bölümüne değişmeden çevrilebilir.
3. **Kitap.** Kullanıcıya görünen her değişiklik main'in kitabında
   yazılı (`book/src/`): yeni ya da değişen kural, örnekleri ve tanıları;
   `book/tools/check_book.py` yeşil.
4. **Geçiş uyarısı.** Var olan bir kuralın anlamı değişiyorsa ADR-0119
   İ3'ün geçiş uyarısı yayımlanmış bir 0.Y.x sürümünde çıkmış
   (`git show v0.Y.Z:` ile etikette görülür).

Erken çıkan 0.(Y+1).0'ın kapsamı main'deki her şeydir; v0.(Y+1).0
milestone'unda kalan işler v0.(Y+2).0'a taşınır. Bir ADR'nin "v0.2.0'da"
dediği ve henüz yapılmamış adım, karar metni değişmeden, sıradaki orta
haneye kayar; sürüm notunun özeti kayan işleri sayar. Soruların cevabı
ve seçim (erken sürüm ya da vana) sürüm PR'ının açıklamasına yazılır.

### 6. ADR-0100 §2 ile ilişkisi

Vana §2'ye dar bir istisnadır, bakım dalı değildir:

- Yalnız en son sürüm desteklenir: vana son etiketten açılır, daha eski
  bir sürüme düzeltme gitmez; bir hata raporu yine en son sürümde ya da
  main'de yeniden üretilir.
- Dal tek sürümlüktür ve etiketten sonra silinir; kalıcı ikinci bir hat
  yoktur.
- Düzeltme önce main'e girer ve main'de kalır; dal main'den kopya alır,
  main'e hiçbir şey dal üzerinden gelmez (§4.6'daki kayıt main'e kendi
  PR'ıyla girer).
- Yalnız sessiz yanlış düzeltmeleri vanadan geçer (ADR-0100 §4'ün
  "beklemeden" dediği tür).

ADR-0100'ün karar metni değişmez; başlığındaki `> İlgili:` satırı bu
ADR'yi adlandırır.

### 7. Vananın taşıyamadığı düzeltme

Sınırdan sonra gelen bir sessiz yanlış düzeltmesi 0.2 koduna dayanıyorsa
(cherry-pick ancak 0.2 davranışı getirerek uygulanabiliyorsa) vana
kullanılmaz. Kural:

1. main'deki 0.2 işleri §5'in dört sorusunu geçiyorsa 0.(Y+1).0 erken
   çıkar ve düzeltmeyi taşır.
2. Geçmiyorsa düzeltme 0.(Y+1).0'ı bekler. O sürede sorun son sürümün
   "Known issues" bölümüne girer: main'de
   `docs/release-notes/v0.Y.Z.md`'ye bir PR'la, yayımlanmış GitHub
   Release'in notuna bakımcının aynı metinle güncellemesiyle. Madde issue
   bağlantısını, hangi girdinin yanlış sonuç verdiğini ve bir çözüm
   yolunu taşır; çözüm yolu yazılmadan önce sınanır (son sürümün ikilisiyle
   koşturulur ve doğru sonucu verdiği görülür). Sınanmış bir çözüm yolu
   yoksa madde "no workaround" der.
3. Bu sürede 0.(Y+1).0'ın dört soruyu geçmeyen işleri öncelik alır: amaç
   onları soruları geçer hâle getirip 0.(Y+1).0'ı, dolayısıyla düzeltmeyi
   çıkarmaktır.

Bakımcı bu kuraldan sapabilir; sapmanın gerekçesi sürüm PR'ının
açıklamasına yazılır.

## Uygulanabilirlik ölçümü (2026-12-20)

Kod değiştirmeden, main 8c1ef4e7'deki iş akışları ve deponun kuralları
(salt okuma, `gh api repos/volt-hdl/volt/rulesets`) okunarak:

| Adım | Sonuç | Kaynak |
|---|---|---|
| `release.yml` tetikleyicisi | çalışıyor: etiket süzgeci dal bilmez | `release.yml:26-29` |
| Sürüm denetimi (Cargo = eklenti = etiket) | çalışıyor: etiketli commit'in dosyalarını okur | `release.yml:58-76` |
| Duman testindeki commit kısaltması | çalışıyor: etiket koşusunun checkout'u etiketin commit'idir | `release.yml:160-181` |
| Taslak Release, `--verify-tag` | çalışıyor | `release.yml:410-415` |
| "latest" işareti | çalışıyor: RELEASING 7 `--latest` ile elle işaretler | `RELEASING.md:604` |
| Kuru koşu daldan | çalışıyor: `workflow_dispatch`, ADR-0105 §1 | `release.yml:29`, `:42` |
| Kitabın kökü (son sürüm etiketi) | çalışıyor: etiket push'u main'de bir koşu başlatır; `fetch-depth: 0` her etiketi getirir (actions/checkout `getRefSpecForAllHistory`: `+refs/tags/*`), dal silinse de etiket commit'i tutar | `book.yml:35-45`, `:148-151`, `:173`, `:185` |
| `/dev/` (main) | çalışıyor: main'in kitabı, bant son etiketi adlandırır | `book.yml:191-199`, `book/tools/assemble_site.py:75-87` |
| Kurulum betiklerinin "son sürüm" sorgusu | çalışıyor: `releases/latest` | `scripts/install/install.sh:199-213`, `scripts/install/install.ps1:376-394`, `install.yml:198` |
| Etiket kuralı (yalnız yönetici) | çalışıyor: dal bilmez | ruleset "release-tags" (`refs/tags/v*`) |
| PR CI'ı daldaki PR'da | çalışıyor: `pull_request` süzgeçsiz | `ci.yml:6`, `book.yml:19`, `mutants.yml:103`, `mutants-exclusions.yml:23`, `known-failures.yml:19` |
| Zorunlu denetimlerin zorlanması | **zorlanmaz**: "main protection" yalnız varsayılan dalda | ruleset "main protection" (`~DEFAULT_BRANCH`) |
| RELEASING 2 (birleşmiş commit'in kuru koşusu) | çalışıyor, dal adı ve commit seçimiyle | `RELEASING.md:460-476` |
| RELEASING 3 (gece koşuları) | çalışıyor, elle başlatılarak: zamanlanmış koşu daldaki commit'i görmez; üç iş akışında `workflow_dispatch` var, önbellekler main'den okunur, dala yazılır | `RELEASING.md:493-512`, `difftest.yml:201`, `metamorphic-nightly.yml:134`, `fuzz-nightly.yml:76-84` |
| "Known failures", "Mutation exclusions" | **koşullu**: issue durumunu GitHub'dan bugünkü hâliyle okur; etiketten sonra main'de kapanan bir issue'yu adlandıran giriş dalda kırmızı verir. Bugün v0.1.22'de `known_failures.json` #298 ve #415'i adlandırır (ikisi açık), `# issue:` satırlı C girişi yok | `scripts/ci/known_failures.py:76-101`, `scripts/ci/mutants_exclusions.py:299-370` |

## Sınırlar

- **Zorunlu denetimler dalda zorlanmaz.** `patch/*` için bir kural
  (zorunlu 10 denetim, PR şartı) depo ayarıdır; bu ADR onu kurmaz.
  Kurulana dek denetimi bakımcı yapar (§4.4).
- **Issue durumuna bakan iki denetim.** Bir vana PR'ında "Known
  failures" ya da "Mutation exclusions" yalnız etiketten sonra main'de
  kapanan bir issue yüzünden kırmızıysa, o vana bu ADR'nin uygulanmasını
  bekler: denetimin `patch/*` tabanında hangi issue durumunu okuyacağı bir
  iş akışı değişikliğidir. Bugün (v0.1.22) böyle bir giriş yok.
- **Sık vana bir işarettir.** Sınırdan sonra art arda vana açılıyorsa
  main'deki 0.2 işi çok uzun yarım kalıyordur; bu ADR bir sayı
  koymaz.

## Reddedilenler

- **`next` dalı** (0.2 işleri ayrı bir dalda, main 0.1.x'te kalır): iki
  kalıcı dal; her 0.1 düzeltmesi `next`'e ileri taşınır ve çatışır, CI ve
  gece koşuları iki dalda koşar, kitabın `/dev/`'i hangi dalı anlattığını
  söyleyemez. Tek bakımcıyla yükü sürekli, faydası yalnız pencerede.
- **`release/0.1` bakım dalı** (bakımcı notundaki C seçeneği; kalıcı
  sürüm dalları tutan projelerin modeli): ADR-0100 §2'nin dışladığı
  bakım dalıdır; her düzeltmenin geri taşınması, ikinci bir desteklenen
  hat ve 0.2.0'dan sonra da yaşayan bir dal demektir.
- **Vana olmadan her zaman erken 0.2.0:** yarım kalmış bir 0.2 işini
  kullanıcıya çıkarır; §5'in ölçütü tutmadığında seçilemez.
- **Sınırın işareti olarak PR etiketi** (label): git geçmişinde yok, bir
  commit'ten okunamaz. **Main'de `0.2.0-dev` sürüm numarası:** sürüm
  kimliğini, golden kayıtları ve `release.yml`'nin denetimini değiştirir
  (§3).

Dış örnekler (kaynakları bakımcının 2026-12-17 karar notunda): mpv ve Yosys tek dal ve
yalnız son sürüm tutar; PMD main'den çıkar, gerektiğinde son etiketten
bir yama dalı açar (bu ADR'nin vanası); Julia kalıcı sürüm dalları tutar
(C seçeneği).
