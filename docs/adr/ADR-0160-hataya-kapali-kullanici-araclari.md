# ADR-0160: Volt Kullanıcı Araçları Hataya Kapalıdır — Okuyamadığı, Bulamadığı ya da Yapmadığı Şeye Başarı Demez

> Statü: Uygulandı — 2026-12-03
> İlgili: ADR-0161 (bu ilkenin `Volt.toml` için uygulaması: tek okuyucu, gerçek TOML ayrıştırıcısı, okunamayan dosyada çıkış kodu 4), ADR-0134 (depo kapısında aynı ilke: planlandığı gibi koşmayan kapı yeşil vermez), ADR-0143 (aynı ilke fuzz işlerinde), ADR-0130 (başlamayan test geçti sayılmaz), ADR-0089 (test keşfi; keşfin boş ya da eksik sonucu artık başarı değil), ADR-0100 (sessiz yanlışın düzeltmesi son haneye girer), ADR-0162 (karar 5'in uygulaması: tasarımın `$finish`'i testi düşürür, #382), ADR-0164 (okunmayan `$readmem` dosyasıyla koşan test geçmez, #568), ADR-0165 (ilkenin `volt verify` raporunda uygulaması: denetlenmeyen özellik "0 failed" sayılmaz, eski karşı örnek silinir, araç hatası ve zaman aşımı JSON'da başarı değildir), ADR-0197 (literal ağacının değeri ve sığmayan ağaçta E2010, #793)
> Issue: #538, #222, #382
> Tarih: 2026-12-03
> Etkilenen: `crates/volt-driver/src/sim/test_cmd.rs` (`test_inner`; YENİ: `no_test_ran`, `scope_text`), `crates/volt-driver/src/sim/test_files.rs` (`resolve_files`; YENİ: `Origin`), `crates/volt-driver/src/sim/test_build.rs` (YENİ: `test_count`), `crates/volt-driver/src/sim/discover.rs` (`discover_test_files`, `project_test_files`; YENİ: `Scope`, `Discovery`, `path_error`), `crates/volt-driver/src/watch.rs` (`print_summary`, `WatchScope`), `crates/volt-driver/tests/fail_closed_tests.rs` (YENİ: davranış matrisi), `crates/volt-driver/tests/empty_success_tests.rs` (YENİ: yasak kalıp taraması), `CHANGELOG.md`, `book/src/limitations.md`; spec `cli-contract.md` §2 ve §8 için yama bakımcıda

## Bağlam

Volt'un kullanıcı araçları (`volt test`, `volt check`, `volt build`,
`volt run`, `volt verify` ve `Volt.toml`'u okuyan her yer) bir şeyi
okuyamadığında, aradığını bulamadığında ya da hiçbir şey yapmadığında
0.1.11'de çoğu zaman başarı diyordu. Ölçülenler (`main` = 4926e4eb):

- `volt test` hiçbir test koşmadığında `test result: ok. 0 passed;
  0 failed` der ve 0 ile çıkar. Ölçülen tetikleyiciler: tek tırnaklı ya
  da çok satırlı `[test] paths`, var olmayan dizin, boş liste, yanlış
  tip, ad kuralı dışı test dosyası, test bloğu olmayan dosya, hiçbir
  teste uymayan ad süzgeci, UTF-16 kaydedilmiş `Volt.toml` (#538).
- `Volt.toml`'u dört elle yazılmış tarayıcı okur; bozuk dosya dosya
  kipinde sessizce yok sayılır, geçerli TOML'un birçok biçimi yanlış
  okunur (çok satırlı `top` listesi sessizce bir modül seçer), spec'in
  çıkış kodu 4'ü hiç üretilmez (#222).
- Extern gövdesindeki `$finish` testi bitirir; testin denetimi başarısız
  olduğu hâlde test geçer (#382).

CI bu araçların çıkış koduna güvenir (cli-contract.md §2: "CI bu
kodlara güveniyor"). Boş ya da denetlenemeyen sonucu başarı sayan bir
araç, kusurları bulacak aracın kendisini bozar: düşen bir test hiç
koşmadığı için "geçti" görünür. Depo bu ilkeyi kendi kapılarına uyguladı
(ADR-0134, ADR-0143); `volt verify` kullanıcı tarafında uyguluyor (E5006,
"nothing to verify"). Bu ADR ilkeyi Volt'un kullanıcı araçlarına
genişletir.

## Karar

1. **İlke.** Bir Volt komutu, işini yapamadığında ya da yapacak bir şey
   bulamadığında başarı (çıkış 0 ve "ok", "verified", "Finished"
   satırı) bildirmez. İki yol vardır: (a) hata verir ve sıfırdan farklı
   bir çıkış koduyla çıkar; (b) komut bir üretim komutuysa ve kullanıcı
   isteğe bağlı bir çıktı istediyse, neyi üretmediğini ve nedenini açıkça
   söyleyen bir not basar. Doğrulama komutları (`volt test`,
   `volt verify`) yalnız (a)'yı kullanır.
2. **Girdi okunamazsa hata.** `Volt.toml` geçerli TOML değilse, UTF-8
   değilse, bilinen bir anahtarın değeri yanlış tipteyse ya da Volt'un
   tanımadığı bir değerse, ya da dosyada Volt'un okumadığı bir anahtar
   veya bölüm varsa, projeyi okuyan komut (dosya kipi dahil) çıkış 4 ile
   durur; ileti dosyayı, satırı ve sütunu adlandırır. Okuyucu ve
   iletilerin biçimi ADR-0161'dedir.
3. **Gösterilen yol yoksa hata.** `[test] paths`'in bir girdisi var
   olmayan bir dosya ya da dizini, ya da adı `_test.volt` ile bitmeyen
   bir dosyayı gösteriyorsa `volt test` ve argümansız `volt check` çıkış
   4 ile durur; ileti girdiyi `Volt.toml`'daki yeriyle gösterir.
4. **Hiç test koşmayan `volt test` başarı değildir.** Keşif boşsa,
   bulunan dosyalarda test bloğu yoksa, verilen dosyada test bloğu yoksa
   ya da ad süzgeci hiçbir teste uymuyorsa `volt test` `test result: ok`
   basmaz, çıkış 2 ile durur (cli-contract §2: proje kipinde kaynak
   olmaması da 2'dir). İleti nedenini söyler: taranan yeri (bu proje, bu
   klasör ya da `[test] paths`), bulunan test dosyası sayısını, süzgeç
   varsa süzgeci ve süzgeçsiz test sayısını. `running 0 tests` satırı
   stdout'ta kalır. `--watch` döngüsü durmaz, özet satırı nedeni söyler.
5. **Yarıda kalan test geçmez.** Bir testin yazılan adımlarının hepsi
   koşmadıysa test geçti sayılmaz: başlamayan test "not run" (ADR-0130),
   tasarımın `$finish` ile bitirdiği test `FAILED` olur; sonraki testler
   koşar. Uygulaması #382'nin düzeltmesindedir.
6. **Yeni seçenek, yeni alan, yeni kod yok.** Bu ADR yeni komut
   seçeneği, yeni `Volt.toml` alanı ya da yeni tanı kodu getirmez. Hatalar
   kodsuz (`error:`) iletilerdir, yalnız bilinmeyen anahtar ve bölüm
   kodunu (W0025) korur (ADR-0161). Çıkış kodları cli-contract.md
   §2'dekilerdir.
7. **Sürüm.** Kararlar 2–5 önce başarı dönen girdiyi reddeder; her biri
   bir sessiz yanlışın düzeltmesidir ve ADR-0100'ün istisnasıyla son
   hanede (0.1.12) çıkar, sürüm notunun "Behavior changes" bölümünde ve
   `CHANGELOG.md`'de "Davranış değişikliği" olarak yazılır.
8. **Denetim.** Kural iki katmanla korunur:
   - **Davranış matrisi (asıl kapı):**
     `crates/volt-driver/tests/fail_closed_tests.rs`. Her satır bir
     girdi ve beklenen sonuçtur (çıkış kodu, olması ve olmaması gereken
     satırlar): her `Volt.toml` alanı doğru yazımda, tek tırnakla, çok
     satırlı dizide, yanlış tipte, bilinmeyen anahtarla ve bozuk dosyada;
     bütün dosya biçimleri (geçersiz TOML, UTF-16, BOM'lu UTF-8, geçerli
     TOML'un öteki yazımları); `volt test`'in hiç test koşmadığı her yol;
     argümansız `volt check`'in test dosyası keşfi. Verilator gerekmez:
     test sayısı Verilator'dan önce belli olur.
   - **Kaynak taraması (yardımcı tuzak):**
     `crates/volt-driver/tests/empty_success_tests.rs`. Sürücünün
     kaynağında koşulu boşluk denetimi (`== 0`, `.is_empty()`) olan bir
     `if`'i altı satır içinde başarı (`ExitCode::SUCCESS`,
     `"test result: ok`) izliyorsa yer (dosya, fonksiyon) nedeniyle
     `ALLOWED_EMPTY_SUCCESS`'te olmalıdır. Bugün tek girdi
     `sim/report.rs` `summary`'dir (boş olan başarısızlık kümesi; başarı
     doğru). Tarama başka biçimde yazılmış bir "boşsa başarı" yolunu
     görmez; bu yüzden kapı değil tuzaktır, matrisin yerini tutmaz.

## Sonuçlar

- CI'da `volt test` yeşilse en az bir test koştu ve hepsi geçti.
- Bugün geçen bazı projeler kırmızıya döner: testi olmayan projede
  `volt test` koşan işler (2), okunamayan ya da Volt'un okumadığı bir
  şey içeren `Volt.toml` (4), var olmayan `[test] paths` girdisi (4),
  extern gövdesinde `$finish` çağıran testler (5). Hepsi daha önce bir
  şey sınamadan yeşildi.
- `volt verify`'ın E5006'sı ve `--emit`'in "produced nothing" notları bu
  kuralın örnekleridir; değişmez.
- **İlk uygulamalar:** #538 ve #222'yi kapatan PR (kararlar 2, 3, 4, 8
  ve ADR-0161) ve #382'nin düzeltmesi (karar 5). İkisi 0.1.12'dedir.
- **Sonraya kalanlar** (bu ADR'nin ilkesi onlara da uygulanır, ama bu
  sürümde yapılmadı):
  - Kısmen atlanan testlerin bildirimi: spec'in bilerek atladığı
    dizinlerde (`.gitignore` girdileri, iç içe proje, `build/`) kalan
    `*_test.volt` dosyaları, toplam 0 değilse söylenmez.
  - Ad kuralı dışında adlandırılmış test dosyası (`foo_tests.volt`,
    test bloğu olan düz `.volt`), toplam 0 değilse söylenmez; yeni bir
    uyarı kodu ister (0.2.0).
  - `--no-tests=fail|warn|pass` benzeri bir seçenek (yeni seçenek,
    0.2.0 adayı).
  - `[ui] lang` yalnız çalışma dizinindeki `Volt.toml`'dan okunur
    (proje aramasıyla okunması ayrı iş).
  - Spec'teki `--manifest` bayrağı uygulanmadı.
  - Keşif, okunamayan bir alt dizini (izin) sessizce atlar; yalnız
    `[test] paths`'in kendi girdileri denetlenir.
  - Editör (LSP) okunamayan `Volt.toml`'u göstermez: lint politikası
    varsayılana (`warn`, güvenli yön) düşer, birim yerine tek dosya
    analizi yapılır.
  - `volt run` `$finish`'te durmaz (tablo basar, sonuç bildirmez).
  - `--emit=c|rust` ile `@mmio`'suz birimde notun ötesinde bir karar
    (#516 ailesi).

## Seçenekler

- **Uyarıyla başarı** (0 testte uyarı, çıkış 0): makine okuru için
  sessiz kalır; CI'da başarısız test yine görünmez. Reddedildi.
- **`--no-tests=fail|warn|pass` seçeneği** (cargo-nextest gibi): yeni
  seçenek, son haneye girmez; varsayılanı yine bir karar ister. 0.2.0
  adayı.
- **Elle ayrıştırıcıyı katılaştırmak** (tanımadığı biçim hata):
  bağımlılık istemez, ama geçerli TOML'u reddeder ve kök sınıfını (elle
  ayrıştırma) korur. Reddedildi (ADR-0161).
- **`$finish` testi bitirir ve test geçer:** #382'nin ölçülen biçiminde
  başarısız denetim yine "geçti" olur. Reddedildi.
- **0 teste 5 (test başarısızlığı) vermek:** §2 5'i "testler çalıştı,
  bazıları kaldı" diye tanımlıyor; hiçbiri çalışmadı. 2 seçildi (proje
  kipinin kaynaksızlık kuralı).
