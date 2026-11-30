# Mimari Karar Kayıtları (ADR) — İndeks

Bu dizin salt okunurdur; yeni karar yeni ADR açar (CLAUDE.md). Belge
öncelik sırasında ADR'ler UX Anayasası'ndan sonra, `docs/spec/`'ten önce
gelir (docs/README.md). Tek istisna başlık bloğundaki durum ve bağlantı
satırlarıdır (aşağıda): bir ADR önceki bir kararı değiştirdiğinde ya da
genişlettiğinde, eski ADR'nin yalnız bu satırları güncellenir; karar
metnine dokunulmaz.

## Buradan başla

Dili anlamak için şu sırayla okuyun (en fazla on kayıt; ayrıntı konu gruplarında):

1. [ADR-0013](ADR-0013-gramer-ve-parser-sozlesmesi.md) — Sözdiziminin sözleşmesi: dil neden LL(2), operatör öncelikleri ve hata kurtarma nasıl.
2. [ADR-0002](ADR-0002-domain-semantigi.md) — Volt'un ayırt edici fikri: saat, sıfırlama, güç ve güven tek domain; CDC tip hatasıdır.
3. [ADR-0041](ADR-0041-ayni-isaret-genisleme.md) — Genişlik ve işaret kurallarının bugünkü hâli (ADR-0025 ve ADR-0031 üzerine kurulu).
4. [ADR-0012](ADR-0012-sv-cikti-ongorulebilirlik.md) — Üretilen SV'nin neye benzeyeceği: modül ve ad eşlemesi, okunabilirlik garantisi.
5. [ADR-0027](ADR-0027-stdlib-mimarisi.md) — CDC neden kütüphane değil derleyici primitifi; stdlib bileşenlerinin temeli.
6. [ADR-0039](ADR-0039-bundle-port-gruplari.md) — Port grupları (`struct port`): arayüzlerin nasıl yazıldığı ve SV'ye nasıl açıldığı.
7. [ADR-0077](ADR-0077-struct-destegi.md) — Veri modellemenin bugünkü hâli: struct değerleri, bit düzeni ve enum ile ilişkisi.
8. [ADR-0011](ADR-0011-kontrat-sistemi.md) — Kontrat sistemi: tasarımın formal olarak nasıl doğrulandığı.
9. [ADR-0037](ADR-0037-l1-zamanlama.md) — L1 zamanlama: gecikmelerin tipte taşınması ve pipeline sözdiziminin temeli.
10. [ADR-0033](ADR-0033-test-bloklari-ve-simulasyon.md) — Test blokları ve Verilator köprüsü: tasarımın davranışının nasıl sınandığı (test dili ADR-0058, keşif ADR-0089).

## Numaralandırma

ADR-0001..0022 F0-F2 döneminde alınan ama dosyası açılmayan kararlardır;
2026-09-16'da geriye dönük belgelendi. Numaraları
`docs/design/Volt-Butunlesik-Mimari-v3.md` BÖLÜM VII'deki plan tablosundan
alınmıştır; kod ve sonraki ADR'ler bu numaralara zaten atıf yapıyordu
(ADR-0005 tutarlılık betiğinde, ADR-0007 ADR-0037'de, ADR-0012
`desugar.rs`'te, ADR-0013 dil spesifikasyonunda).

Numara boşlukları: **0030, 0043, 0045, 0046** hiç kullanılmadı — bu
numaralara atıf yapan dosya, commit ya da CHANGELOG girdisi yoktur.
Çift numara yoktur.

## Durum sözlüğü ve başlık bloğu

Her ADR'nin başlık bloğunda (başlıktan sonraki `>` satırları) tam olarak
bir **Statü** satırı bulunur. Değer şu yedi sözcükten biridir; ardından
isteğe bağlı olarak ` — ` ve serbest açıklama gelir.

| Durum | Anlamı |
|---|---|
| Uygulandı | Karar yürürlükte ve kodda. ADR'nin kendi "ertelendi" dediği kapsam dışı işler bu durumu bozmaz. |
| Kabul edildi | Karar yürürlükte, ama ADR'nin kendi planının bir parçası (ör. "V1", "uygulanmadı") henüz kodda yok. |
| Rezerve | Yalnız ad, anahtar kelime ya da tanı kodu ayrıldı; mekanizma yok. |
| Kısmen yerini aldı: ADR-X | Kararın bir bölümünü sonraki ADR-X değiştirdi; açıklama hangi bölüm olduğunu söyler, kalanı yürürlükte. |
| Yerini aldı: ADR-X | Kararın tamamı ADR-X ile değişti; metin yalnız tarih kaydıdır. |
| Reddedildi | Önerilip kabul edilmeyen karar (bugün bu durumda ADR yok). |
| Önerildi | Bakımcının onayını bekleyen karar: yazıldı, uygulaması bir PR'da olabilir; bakımcı onaylayınca statü `Uygulandı` ya da `Kabul edildi`, onaylamazsa `Reddedildi` olur. |

Bağlantı satırları, her biri tek satır:

- `> Önceki karar: ADR-X — …` — bu ADR, ADR-X'in (bir bölümünün) yerini
  alır. İki yönlüdür: ADR-X'in Statü'sü `Yerini aldı` ya da `Kısmen yerini
  aldı` ile bu ADR'yi adlandırır, bu ADR de `Önceki karar` ile ADR-X'i.
- `> İlgili: ADR-X (…), ADR-Y (…)` — yerini almayan ilişkiler: uygulama,
  genişletme, "Sınırlar" maddesini kapatma, ek bölüm kaynağı. Eski ADR'de
  onu genişleten sonraki ADR'ler de listelenir; böylece bir kuralın bugünkü
  hâline eski kayıttan ulaşılır.

Önceki `Genişletir:`, `Kapatır:`, `Düzeltir:`, `Günceller:`, `Kaynak:`
satırları olduğu gibi kalır (ayrıntılı bölüm atıfları taşırlar).

Sözlüğün gerekçesi: eski dizindeki K / K/G / K/R kısaltmaları yalnız
"kabul edildi"yi ve belgeleme biçimini söylüyordu; bir kuralın bugün hâlâ
geçerli olup olmadığını söylemiyordu. "Kabul edildi" ile "Uygulandı"
ayrımı, planı yarım kalan geriye dönük kararları (ör. `volt.lock`, L2)
uygulanmış kararlardan ayırır; "Kısmen yerini aldı" en sık görülen
durumdur (bir ADR önceki bir ADR'nin tek bir bölümünü değiştirir), bu
yüzden tam yerini almadan ayrı tutulur. `scripts/check-consistency`
(kontrol 9-12) sözlüğü, bağlantı hedeflerini, iki yönlülüğü ve bu dizini
denetler.

## Süreç ve altyapı

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0001](ADR-0001-lisans-politikasi.md) | Lisans Politikası — Apache-2.0 OR MIT | Kod ve belgeler Apache-2.0 OR MIT çift lisansıyla dağıtılır; bağımlılıklar buna uymalıdır. | Uygulandı |
| [0005](ADR-0005-workspace-crate-sinirlari.md) | Workspace Crate Sınırları ve Araç Zinciri (Rust, logos, codespan-reporting) | Derleyici tek yönlü bağımlı crate'lere bölünür; CIRCT/melior yalnız volt-lower'da görünebilir. | Uygulandı |
| [0006](ADR-0006-arena-tabanli-ast-hir.md) | Arena Tabanlı AST/HIR — `Idx<T>` Handle Deseni, Tip Bilgisi HIR'da | AST ve HIR arenalarda tutulur, düğümlere `Idx<T>` ile erişilir; tip bilgisi HIR'da yaşar. | Uygulandı |
| [0009](ADR-0009-test-dosya-formati.md) | Test Dosya Formatı — `tests/ui/{pass,fail}`, `//~` Anotasyonları, Birebir Fixture | Testler `tests/ui/{pass,fail}` altında `//~` anotasyonlu fixture'lardır; beklenen çıktılar birebir karşılaştırılır. | Uygulandı |
| [0015](ADR-0015-determinizm-garantisi.md) | Determinizm Garantisi Kapsamı — Aynı Kaynak, Byte-Aynı Çıktı | Aynı kaynak ve aynı derleyici her zaman bayt bayt aynı çıktıyı üretir. | Kabul edildi |
| [0093](ADR-0093-hazir-ikililer-surum-is-akisi.md) | Hazır İkililer — Sürüm İş Akışı, Platformlar, Taşınabilirlik ve Kaynak Doğrulaması | `v*` tag'i dört platform için statik ikili arşivleri, `.vsix`, SHA256 özetleri ve derleme kaynağı kaydıyla taslak GitHub Release üretir. | Kısmen yerini aldı: ADR-0096, ADR-0104, ADR-0105 |
| [0104](ADR-0104-surum-kimligi.md) | Sürüm Kimliği — `volt --version` ve Üretilen Başlıklarda Commit Kısaltması | `volt --version`, SV ve SDC başlıkları `X.Y.Z (abcdefg)` yazar: sürüm ve derlendiği commit; git yoksa ya da sürüm arşivinden derlendiyse yalnız sürüm; derleme tarihi yok. Golden kayıtlar commit'siz kalır. | Uygulandı |
| [0105](ADR-0105-kuru-kosu-ve-surum-notu.md) | Sürüm Kuru Koşusu Hiçbir Şey Yayımlamaz; Sürüm Notu `docs/release-notes/vX.Y.Z.md` | Etiket push'u olmayan her `release.yml` koşusu kuru koşudur: derler, her platformda duman testi ve kurulum testi yapar, `SHA256SUMS` ve notu denetler, yalnız artifact yükler; attestation ve taslak Release tek `publish` işinde, yalnız etikette. Release notu İngilizce `docs/release-notes/vX.Y.Z.md`'dir ve `Behavior changes` ile başlar. | Uygulandı |
| [0094](ADR-0094-docker-koprusu.md) | Docker Köprüsü — Eksik Verilator/sby'yi Sabitlenmiş İmajda Otomatik Koşturmak | Verilator ya da sby yerelde yoksa `volt test`, `run` ve `verify` aracı özetle sabitlenmiş imajda koşturur; tek satır bildirir, yollar ana makine yolu kalır. | Kısmen yerini aldı: ADR-0121 |
| [0096](ADR-0096-kurulum-betikleri.md) | Kurulum Betikleri — Tek Komutla Doğrulanmış, Yönetici Yetkisi İstemeyen, Geri Alınabilir Kurulum | `irm …/install.ps1 \| iex` ve `curl …/install.sh \| sh` sürümsüz varlık adlarıyla en yeni sürümü indirir, `SHA256SUMS` ile doğrular, kullanıcı klasörüne kurar ve PATH'e bir kez ekler; yeniden çalıştırma günceller, `VOLT_UNINSTALL=1` iz bırakmadan kaldırır. | Uygulandı |
| [0100](ADR-0100-0x-surum-politikasi.md) | 1.0 Öncesi Sürüm Politikası — 0.x Numaraları, Yalnız Son Sürüm, "Behavior changes", Sürümle Eşleşen Kitap | Sürüm tag'i `vX.Y.Z`; 0.x'te orta hane özellik ve olası bozucu değişiklik, son hane yalnız düzeltme; yalnız son sürüm desteklenir; her sürüm notunda "Behavior changes"; sürüm içeriğe göre çıkar; ilk sürüm v0.1.0; 1.0 SemVer sözü, `volt.lock` ve paket yönetimi ister. Kitabın kökü son sürümün, `/dev/` main'in kitabı. | Kısmen yerini aldı: ADR-0105 |
| [0122](ADR-0122-deger-korumali-sv-duzeltmesi.md) | Değer Korumalı SV Düzeltmesi Son Hanede Çıkabilir — Geçerli Tasarımda Duran Volt Komutu İçin ADR-0100 İstisnası (#303) | Üretilen SV'yi değiştiren bir düzeltme üç koşul birlikte sağlanırsa son hanede çıkabilir: her değer aynı kalır (en az iki bağımsız benzetici ya da önceki ve sonraki SV'nin eşdeğerlik denetimi), düzeltme bir Volt komutunun geçerli tasarımda durmasını giderir (yalnız görünüş düzeltmesi girmez), değişiklik sürüm notunun "Behavior changes" bölümüne girer. İlk örnek #303 (kanıtı PR #315). | Uygulandı |
| [0135](ADR-0135-kitabin-adresi-volthdl-org.md) | Kitabın Adresi volthdl.org — Kök Son Sürümün, `/dev/` main'in Kitabı Kalır; Eski Adres Yönlenir | Kitap https://volthdl.org/'da (kök son sürüm etiketinin, `/dev/` main'in kitabı, kurulum betikleri kökte); eski GitHub Pages adresi yönlenir, tarihçe metinleri değişmez. `site-url` köktür ve book.yml onu iki derlemede de ortam değişkeniyle verir (eski etiketin 404'ü doğru `<base>` alır). Tutarlılık kontrolü 16 tersine döner: kodda, kitapta, README'de ve betiklerde eski adres ihlaldir. | Uygulandı |
| [0136](ADR-0136-anlamsal-bilgi-tek-yerden.md) | Arka Uçlar Anlamsal Bilgiyi Tek Yerden Okur — Çözümlenmiş Ara Temsil, Aşamalı Geçiş, Genişlik Gölgesi | Genişlik, işaret, sabit değer, takma ad, saat alanı ve struct sinyalleri tip denetiminden ve alan çıkarımından okunur, arka uçta yeniden hesaplanmaz; hedef çözümlenmiş bir ara temsil ve arka uçların `volt-ast` bağımlılığının kalkmasıdır (#407). Aşama 0 envanteri `docs/design/tek-yerde-bilgi-envanteri.md`'dedir; Aşama 1 testlerde üreticinin ifade genişliklerini tip denetimininkilerle karşılaştırır (yalnız testlerin açtığı `width-shadow` özelliği, SV değişmez). Ara temsilin crate'i bakımcının seçimidir. | Uygulandı |
| [0137](ADR-0137-anlamsal-bilginin-tek-kaynagi.md) | Anlamsal Bilginin Tek Kaynağı — Çıktıyı Etkileyen Karar Tip Denetiminden ya da Ad Çözümlemeden Gelir, Sözdizimsel Tahmin İzin Listesinde Durur | Üretilen dosyaları, tanıları ve test sonuçlarını etkileyen her anlamsal karar tip denetiminden ya da ad çözümlemeden gelir; sözdizimsel tahmin kalıcı olarak yalnız editör yardımcılarında kalır, öteki her yerde izin listesinde nedeni ve onu kaldıracak adımla durur (W1001 süzgeci ve test blokları kısa vadede, ayrıştırıcının geçitleri orta vadede, açılımlar ADR-0136 Aşama 3'le). Denetimi: `signal_class` çağıranlarının izin listesi ve saat/reset sınıflamasının gölgesi (yalnız testte). ADR-0136 envanterinin on bir ayrışması ayıklandı: dördü sessiz yanlış (#412). | Uygulandı |
| [0139](ADR-0139-deger-kumesi-kodlama-zaman-modeli.md) | Değer Kümesi, Kodlama ve Zaman Modeli Ayrı Bilgilerdir — İkili Varsayımların Envanteri, Kodlamanın Tek Yeri, Ara Temsile Gereksinim | Bir sinyalin değer kümesi (ör. Trit {−1, 0, +1}), kodlaması (ör. Trit'in iki bitlik `01`/`11` kodu) ve zaman modeli (saatli, kenarsız) ayrı bilgilerdir; kodlama tek yerde durur ve yeni kod ikili kodlama varsayımını o katmanın dışında çoğaltmaz. ADR-0136 §3'ün ara temsili üç bilgiyi ayrı taşıyabilmelidir. Envanter `docs/design/ikili-varsayimlar-envanteri.md`'dedir (289 yer). Aşamalar: envanter, Trit'in uçtan uca tamamlanması (#430), ara temsil kararı, ikili–üçlü sınır kuralları (Trit taklidiyle sınanır), bayrak arkasında deneysel ikinci arka uç. Bugün ternary, nöromorfik ya da fotonik arka uç yazılmaz; kod değişmez. | Uygulandı |
| [0141](ADR-0141-prev-genisligi-tip-denetiminden.md) | `prev()`'in Genişliği ve İşareti Tip Denetiminden — Üreticiye Tip Denetiminin Cevabı, Yardımcı Register `x`'in Tipinde | `prev(x)`'in `volt test` ve `volt verify` yardımcı register'ı, karşılaştırmanın ona verdiği genişlik ve `--emit=sva`'daki `$past` argümanı tip denetiminin `x`'e verdiği genişlik ve işareti okur (`TypeArena::bit_width`, yeni `TypeArena::is_signed`); sürücü tip denetiminin cevabını `volt_ast::checked::CheckedTypes` tablosuyla üreticiye verir, üretici `volt-hir`'e bağlanmaz. İşaretli `x` `logic signed`, aritmetik `x` doğal genişliğinde; genişlik yoksa 1 bit yerine E2005. Gölge yardımcı register'ları da karşılaştırır. Sessiz yanlış düzeltmesi (#413), yeni kod yok. | Uygulandı |
| [0145](ADR-0145-trit-aritmetiginin-genisligi-tip-denetiminden.md) | Trit Aritmetiğinin Genişliği Tip Denetiminden — `-t`, Trit Çarpımı ve `t ± u` Tablodan Okunur | SV üreticisinin doğal genişlik aralığı Trit aritmetiğini (`-t`; en az bir yanı Trit olan çarpım, toplam ve fark) hesaplamaz, ADR-0141'in `CheckedTypes` tablosundan okur; cevap yoksa E2005. Tipsiz `let`'in teli, `-(t * x)`'in genişliği ve literalle karşılaştırma doğru genişlikte; fn açılımının kopyaları gövdedeki özgün düğümün değerini okur, LSP'nin emit doğrulaması da tabloyu alır. Fark testinin `VOLT_DIFFTEST_TRIT_ARITH` kapısı kalkar. Sessiz yanlış düzeltmesi (#463), yeni kod yok. | Uygulandı |

## Sözdizimi ve dil yapıları

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0013](ADR-0013-gramer-ve-parser-sozlesmesi.md) | Gramer ve Parser Sözleşmesi — LL(2), Geri İzleme Yasağı, Hata Kurtarma, Öncelik Kararları | Gramer LL(2)'dir ve geri izleme yoktur; hata kurtarma ve operatör öncelikleri sabittir. | Uygulandı |
| [0019](ADR-0019-todo-semantigi.md) | `todo!` Semantiği — Kısmi Derleme | `todo!` ifadesi eksik tasarımın derlenmesine izin verir. | Kabul edildi |
| [0023](ADR-0023-baglamsal-anahtar-kelimeler.md) | Bağlamsal Anahtar Kelimeler — `sync` Çakışması | `sync` gibi sözcükler bağlama göre anahtar kelime ya da ad olur. | Uygulandı |
| [0028](ADR-0028-ayrilmis-kelime-revizyonu.md) | Ayrılmış Kelime Revizyonu — Stdlib'e Taşınanlar Serbest | Stdlib'e taşınan adlar ayrılmış kelime listesinden çıkarılır. | Uygulandı |
| [0032](ADR-0032-match-sirali-blokta.md) | Sıralı/Kombinasyonel Blokta `match` ve E0014 | `match` deyimi sıralı ve kombinasyonel bloklarda `case`'e iner; kapsayıcı olmayan match E0014. | Uygulandı |
| [0034](ADR-0034-implikasyon-operatoru.md) | İmplikasyon Operatörü `->` | `a -> b` implikasyon operatörü eklenir; SVA'da `\|->` olarak üretilir. | Uygulandı |
| [0056](ADR-0056-duzenli-yapilar.md) | Düzenli Yapılar — `for` İçinde Örnekleme, Bundle Dizileri, Paketlenmiş Dizi Portları | `for` içinde örnekleme, bundle dizileri ve paketlenmiş dizi portları desteklenir. | Uygulandı |
| [0081](ADR-0081-fonksiyon-destegi.md) | Fonksiyon Desteği — Saf Kombinasyonel `fn` Donanıma İner | Saf kombinasyonel `fn` çağrı yerinde açılarak donanıma iner; özyineleme E4013. | Uygulandı |
| [0083](ADR-0083-match-ifadesi-ve-blok-let.md) | `match` İfadesi ve Blok İçi `let` | `match` ifade olarak ve blok içi `let` kullanılabilir; kök konumda `case`, iç konumda üçlü zincir üretilir. | Uygulandı |
| [0085](ADR-0085-desen-adlari.md) | Desendeki Çıplak Ad Bir Değerdir — Bağlama Deseni Yok | Desendeki çıplak ad bir değerdir (sabit ya da varyant); bağlama deseni yoktur. | Uygulandı |
| [0119](ADR-0119-niyet-ve-cikarim-ilkesi.md) | Niyet ve Çıkarım İlkesi — Sınırda Beyan, İçeride Çıkarım, Belirsizlikte Hata, Anlamda En Az Sürpriz | Beyan yalnız derleyicinin çıkaramadığı ve denetleyebildiği şey için istenir; çıkarım içeride, yerel, tek cevaplı ve yazımdan bağımsızdır; var olan anlam dört koşulla, önce bir geçiş uyarısıyla (son hanede çıkabilir; W2015, W2016) ve bir sonraki orta hane sürümde değişir; niyet tahmini yalnız tanıya girer, kodu değiştirmez. Bundan sonraki her kural ADR'si bir "İlke denetimi" bölümü taşır. | Uygulandı |

## Tip sistemi ve veri tipleri

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0003](ADR-0003-trit-tipi.md) | Trit Tipi — Kısıtlı i2 ve Katmanlı Görünürlük | `Trit` üç değerli (−1/0/+1) kısıtlı bir i2 tipidir; görünürlüğü katmanlı planlandı. | Kabul edildi |
| [0018](ADR-0018-lineer-tipler-opt-in.md) | Lineer Tipler — Opt-in (`&inv`), Normal Portlarda Sürücü Analizi | Lineer (tek kullanımlık) port tipleri opt-in olacak; normal portlar sürücü analiziyle denetlenir. | Kısmen yerini aldı: ADR-0075 |
| [0025](ADR-0025-esnek-genislik-ve-w2013.md) | Aritmetik Sonuçlarda Esnek Genişlik Aralığı ve W2013 | Aritmetik sonuç genişliği esnek bir aralıktır; gereksiz genişleme W2013 ile uyarılır. | Kısmen yerini aldı: ADR-0106, ADR-0120 |
| [0106](ADR-0106-farkli-genislikte-karsilastirma.md) | Farklı Genişlikte Aritmetik Karşılaştırma Hatadır (E2031); Bileşik Değerden Seçim Boyut Dönüşümüne İner | Doğal genişlikleri farklı iki değişkenin karşılaştırması E2031'dir (sabit sığıyorsa istisna); öneri her yerde `as`: sarma `(ifade)[N-1:0] as uN`, taşmayı tutma `(dar as uM)`. Kabul edilen karşılaştırma doğal genişlikte; `(a + 1)[3:0]` ve `(a + b)[i +: 4]` geçerli SV'ye (`4'(...)`) iner. | Uygulandı |
| [0112](ADR-0112-bolme-isleneni-kesilme-uyarisi.md) | Bölmenin İşleneni Bölmeden Önce Kesiliyor — Geçici Uyarı W2015 (#150) | `/` ya da `%`'nin işleneni bölmenin yapıldığı genişlikten (esnek aralıkların kesişimi) genişse W2015: kesiliyor, kural v0.2.0'da değişecek, genişliği açık yazın. Reddetmez, SV değişmez; fark testi uyarının ifadelerini modelinkilerle karşılaştırır. | Uygulandı |
| [0115](ADR-0115-literal-donusumu.md) | Soneksiz Literalin `as` Dönüşümü — Sığan Literal Değerini Taşır, Sığmayan Kesilir ve W2010 Verir | `K as uN/iN/bits<N>`: hedefe sığan literal değerini taşır; sığmayan hedefin alt bitlerine kesilir ve tipli daraltma gibi W2010 verir (önceden uyarısızdı, #207). | Uygulandı |
| [0116](ADR-0116-aritmetik-isleneni-kesilme-uyarisi.md) | Aritmetik İşlenen İşlemden Önce Kesiliyor — Geçici Uyarı W2016 (#266) | `+`, `-` ya da `*`'nın işleneni işlemin yapıldığı genişlikten (kesişimin üst ucu + 1, `*` için iki katı) genişse ve kesme okunan değeri değiştirebiliyorsa uyarı; bildirilmiş genişliğe atanan, değeri işlem genişliğine sığan ve W2015'li bölmenin ya da daraltan `as`'ın okuduğu sonuç uyarı almaz. Kural değişmez, SV değişmez; v0.2.0'da işlenen doğal genişliğinde kalır (#266). | Uygulandı |
| [0120](ADR-0120-isaretli-kaydirmada-genislik-asimi.md) | İşaretli `>>` Genişlik Kadar ya da Daha Fazla Kaydırınca İşaret Bitiyle Dolar; Sabit Miktar SV'de `>>> (w-1)` Yazılır (#302) | `x >> K`, `x : iN`, K ≥ N: sonuç işaret bitiyle dolar (negatifte -1, değilse 0); işaretsiz `>>` ve `<<` 0 verir. Bugünkü anlamı yazar, değiştirmez (ADR-0036, const-eval.md, model A12). Sabit K ≥ w SV'de `>>> (w-1)` yazılır: IEEE'ye göre aynı değer, Verilator 5.050–5.052'nin (ve 5.054'te kalan dar hatanın) yanlışından kaçınır. W2013'ün metni işaretli `>>`'de 0 ya da -1 der. | Uygulandı |
| [0031](ADR-0031-keyfi-bit-genisligi.md) | Keyfi Bit Genişlikli Tamsayı Tipleri (u1..u64 / i1..i64) | `u1..u64` / `i1..i64` keyfi genişlikli tamsayı tipleri desteklenir. | Uygulandı |
| [0035](ADR-0035-degisken-indeksleme.md) | Değişken Dizi İndeksi ve Indexed Part-Select | Değişken dizi indeksi ve `+:` / `-:` indexed part-select desteklenir. | Uygulandı |
| [0036](ADR-0036-isaretli-kaydirma-ve-cast.md) | İşaretli Kaydırma (`>>>`) ve `$signed`/`$unsigned` Üretimi | `>>>` işaretli kaydırma ve işaret dönüşümleri SV'de `$signed` / `$unsigned` ile üretilir. | Kısmen yerini aldı: ADR-0108 |
| [0039](ADR-0039-bundle-port-gruplari.md) | Bundle (Port Grubu) Desteği — `struct port` | `struct port` port gruplarını tanımlar; bundle alanları yönleriyle porta düzleşir. | Uygulandı |
| [0041](ADR-0041-ayni-isaret-genisleme.md) | Aritmetik Ergonomisi — Aynı-İşaret Genişleme, Const Diziler, Generic Örnekleme | Aynı işaretli genişleme örtüktür; const diziler ve const generic modül örneklemesi desteklenir. | Uygulandı |
| [0051](ADR-0051-cift-yonlu-portlar.md) | Çift Yönlü Portlar — `inout` Yazma Desteği ve `opendrain` Tipi | `inout` portlara yazma ve `opendrain` tipi üç durumlu tamponlarla desteklenir. | Uygulandı |
| [0069](ADR-0069-ozyineli-tip-ve-generic-struct-port.md) | Özyineli Tiplerin Tek Tip Çizgesi Denetimi ve Generic Struct Port Reddi | Tüm özyineli tipler tek tip çizgesinde E4009 ile yakalanır; generic `struct port` E0003 alır. | Uygulandı |
| [0073](ADR-0073-coklu-surucu-denetimi.md) | Çoklu Sürücü Denetimi — Tek Tablo, Sürücü Türleri, Bit Aralıkları | Tüm sürücüler tek tabloda türleri ve bit aralıklarıyla denetlenir; çakışma E4001. | Uygulandı |
| [0074](ADR-0074-enum-destegi.md) | Enum Desteği — Birim Varyantlı Enum'lar Donanıma İner | Birim varyantlı enum'lar ikili kodlamayla donanıma iner; kapsayıcılık ve SV eşlemesi tanımlanır. | Uygulandı |
| [0077](ADR-0077-struct-destegi.md) | Struct Desteği — Düz Struct Değerleri Donanıma İner | Düz struct değerleri SV packed düzeninde donanıma iner; SV'de alanlar ayrı sinyallere açılır. | Uygulandı |
| [0142](ADR-0142-trit-uzerinde-bit-tersleme-yok.md) | `~` Trit Üzerinde Tanımlı Değildir — İşlem Değer Kümesine Aittir, Trit'in Tersi `-t` | `~` bool, uN, iN, bits<N> ve dizilerinde bitleri tersler; Trit'te ve Trit dizisinde tanımlı değildir, E2003 (yeni kod yok), yardımı `-t`'yi gösterir. Önce `~t` iki bitlik kodu tersliyor, +1 için değer kümesi dışındaki -2'yi veriyordu (#434). Kural tip denetiminde tek fonksiyonda (`bit_not_result`); bağlamdan Trit tipini alan literal (`~1`, generic `~S`) aynı kurala gider. Sessiz yanlış düzeltmesi (ADR-0100). | Uygulandı |
| [0146](ADR-0146-indeks-trit-olamaz.md) | İndeks Trit Olamaz — Trit Tutan İndeks E2003, Öteki İndeks Tipleri Değişmez | Bit ya da dizi indeksi, aralık sınırı ve parça seçiminin başlangıcı (ifadede ve sol tarafta) Trit tutan bir tipte olamaz: E2003 (yeni kod yok), yardımı Trit'i açıkça işaretsiz indekse çevirir (`x[(t as i3 + 1) as u3]`). Önce indeks Trit'in kodunu işaretsiz okuyordu, t = -1 için 3. konumu (#465). Kural tip denetiminde tek fonksiyonda (`reject_trit_index`, küme ADR-0142'nin `holds_trit`'i); uN, iN, esnek, literal, `bits<N>`, `bool`, enum ve Trit tutmayan dizi değişmez, kuralları açık karar. Sessiz yanlış düzeltmesi (ADR-0100). | Uygulandı |
| [0147](ADR-0147-indeks-isaretsiz-olmali.md) | İndeks İşaretsiz Olmalı — İşaretli Tamsayı Tipli İndeks E2003, Yardım Tabanın Adres Genişliğinde | Bit ya da dizi indeksi, aralık sınırı ve parça seçiminin başlangıcı (ifadede ve sol tarafta) işaretli tamsayı tipinde (`iN`, esnek `iN`) olamaz: E2003 (yeni kod yok); kural tipe bakar, değeri pozitif olan `iN` indeks de reddedilir. Önce SV indeksi işaretsiz okuyordu, i : i3 = -1 için `x[7]` (#475). Yardım indeksi tabanın adres genişliğinde işaretsize çevirir (`x : u8` için `x[i as u3]`, `[u8; 4]` için `arr[i as u2]`). Kural ADR-0146'nın fonksiyonunda (`reject_index_type`); uN, literal, `bits<N>`, `bool`, enum ve dizi indeksi değişmez. Sessiz yanlış düzeltmesi (ADR-0100). | Uygulandı |
| [0148](ADR-0148-generic-trit-sabiti-trit-kalir.md) | Generic Trit Sabiti Tip Denetiminde Trit Kalır — Generic Argüman Bir Sabit İfadedir | Generic `const S : Trit` parametresinin literali bildirilen tipini taşır (`GenerateInfo::generic_literals`); tip denetimi onu Trit tipler: S'li her ifade aynı yerdeki Trit sinyalinin tipini ve değerini alır (`S * x` iN ve A15 köşesinde sarar, `x[S]` E2003; önce tamsayı çarpımı kuralı, #468). Üretici literalin Trit olduğunu ve genişliğini tip denetiminin tablosundan okur. Generic argüman bir derleme zamanı sabitidir: `M<-1>`, `M<(-1)>`, `M<0 - 1>`, `M<NEG>` (önce E0010 ve E2008, #471); negatif değer adda `n` (`M_n1`). Trit dışı generic tipler değişmez. Sessiz yanlış düzeltmesi (ADR-0100). | Uygulandı |
| [0149](ADR-0149-kaydirma-miktari-isaretsiz-olmali.md) | Kaydırma Miktarı İşaretsiz Olmalı — İşaretli Tamsayı Tipli Miktar E2003, Yardım Aynı Genişlikte | `<<` ve `>>`'in miktarı, kaydırma nerede yazılırsa yazılsın, işaretli tamsayı tipinde (`iN`, esnek `iN`) olamaz: E2003 (yeni kod yok); kural tipe bakar, değeri pozitif olan `iN` miktar, işaretli `const` ve `3i8` de reddedilir. Önce SV miktarı işaretsiz okuyordu, i : i3 = -1 için `x >> i` = `x >> 7`, i : i4 = -1 için 0 (#480). Yardım miktarı aynı genişlikte işaretsize çevirir (`x >> (i as u3)`; 64 bitten genişte `u64`). Değeri derleme zamanında bilinen negatif miktar (`x >> -1`, `x >> (0 - 1)`, `G<-1>` ile `x >> K`) E2024 (Karar 6, #488; önce SV onu 2^32 − 1 okuyordu); değer tip denetiminin sabit değerlendirmesinden, yalnız literal tipli miktarda. Kural `binop.rs` `reject_shift_amount`'ta (sayısal olma kuralıyla, bu sırayla: sayısal, işaretli tip, negatif sabit); uN, esnek uN, negatif olmayan soneksiz literal değişmez, Trit, `bits<N>`, `bool` bugünkü tanısını alır. Sessiz yanlış düzeltmesi (ADR-0100). | Uygulandı |
| [0151](ADR-0151-reset-degeri-sabit.md) | Register'ın Reset Değeri Bir Çalışma Zamanı Değeri Okumaz — ADR-0077 Karar 4 Bütün Register'lara Genişler (E2021) | Register'ın reset değeri bir çalışma zamanı değeri okursa E2021 (yeni kod yok); ADR-0077 Karar 4'ün struct kuralı bütün tiplere genişler. Önce port, `let`, register, ifade, `wire` ya da örnek çıkışı reset değeri olabiliyor, bu okuma CDC (E3001) ve güven (E3009) denetimlerini atlıyordu, async reset'te standart flop üretilmiyordu (#209). Kural yapısal ve tek yerde (`typeck/reset_value.rs`): her adın türü ad çözümlemesinden okunur; izin verilenler pozitif bir liste (`const`, generic const parametresi, enum varyantı, tip ve struct adları, fonksiyon, saf yerleşik). Sabit değerlendiriciye dayanmaz: i128'e sığmayan literal, sabitten seçim (`K[3:0]`) ve örneklenmemiş şablonda `= N` kabul. Help bir çevrim gecikmeli yükleme desenini gösterir. Sessiz yanlış düzeltmesi (ADR-0100). | Uygulandı |

## Zamanlama seviyeleri ve pipeline

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0007](ADR-0007-zamanlama-seviyeleri.md) | L0/L1/L2 Zamanlama Seviyeleri | Zamanlama güvenliği üç seviyelidir: L0 denetimsiz, L1 gecikme tipleri, L2 timeline tipleri. | Kabul edildi |
| [0037](ADR-0037-l1-zamanlama.md) | L1 Zamanlama Seviyesi — `Delayed<T, N>`, `delay<K>` ve `@strict_timing` | `Delayed<T, N>` ve `delay<K>` gecikmeyi tipte taşır; `@strict_timing` uyuşmazlığı E5010 yapar. | Kısmen yerini aldı: ADR-0127 |
| [0038](ADR-0038-pipeline-sozdizimi.md) | Pipeline Sözdizimi — `pipeline`, `stage`, `stall`, `flush` | `pipeline` / `stage` / `stall` / `flush` aşamalı tasarımı L1 zamanlamasıyla ifade eder. | Uygulandı |
| [0126](ADR-0126-bildirilen-gecikme-denetimi.md) | Bildirilen Gecikme Denetlenir — `let`, `wire` ve Çıkış Portundaki `Delayed<T, N>` (#354) | `let`, `wire` ve çıkış portundaki `Delayed<T, N>`, değerin gecikmesi tam biliniyorsa N ile karşılaştırılır, uyuşmazlık bildirimde E5010; kural register'ınkiyle aynı fonksiyonda. Çıkış portunun bildirimi çıkarımla ezilmez. Aşamaları karıştıran değerin üstündeki bildirim yeniden zamanlama iddiası olarak kalır (v0.2.0'da kaçış, #358). Sessiz yanlış düzeltmesi, v0.1.3. | Uygulandı |
| [0127](ADR-0127-e5010-asama-registeri-tavsiyesi.md) | E5010'un Tavsiyesi Gerçek Aşama Register'ıdır — `delay<K>` Bir İddiadır, Hizalama Değildir (#232) | E5010'un help'i ve `volt explain E5010` genç değer için gerçek bir aşama register'ını kodu ve bedeliyle gösterir; `delay<K>` en son, donanım eklemeyen ve Volt'un denetlemediği bir iddia olarak anılır. Tanı metni değişir; tetikleyici ve SV aynı kalır (v0.1.3). | Uygulandı |

## Saat alanı, CDC ve RDC

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0002](ADR-0002-domain-semantigi.md) | Domain Semantiği — `@Domain` Anotasyonu ve Birleşik Domain (Saat + Sıfırlama + Güç + Güven) | Saat, sıfırlama, güç ve güven tek bir `@Domain` anotasyonunda birleşir; saat alanı uyuşmazlığı tip denetiminde yakalanır. | Kabul edildi |
| [0047](ADR-0047-extern-domain-anotasyonu.md) | Extern Modül Sınırında Domain Anotasyonu — Sembolik Saat Alanları | Extern modül sınırındaki portlar sembolik saat alanlarıyla anotasyonlanır. | Kısmen yerini aldı: ADR-0114 |
| [0065](ADR-0065-rdc-ve-hedefli-sdc.md) | RDC Denetimi ve Hedefli SDC Kısıtları — İki Güvenlik Ağı, İki Ayrı Yırtık | RDC denetimi (E3003) ve üretilen reset bırakma senkronizörü gelir; SDC'de hedefli kısıtlar varsayılan olur. | Uygulandı |
| [0103](ADR-0103-extern-ham-reset-uyarisi.md) | Senkronize Reset'li Modülde Ham Reset'in Extern'e Gidişi — W3011 | Ham reset portu register'lara senkronizörle bırakılırken aynı port bir extern'e bağlanınca W3011; çıktı değişmez, senkronize kopyanın extern'e verilmesi v0.2'de ayrı karar. | Uygulandı |
| [0088](ADR-0088-bildirimde-alan-aciklamasi.md) | Sinyal Bildirimlerinde Saat Alanı Açıklaması | `wire` / `let` / `reg` bildirimleri denetlenen bir `@Alan` saat alanı açıklaması taşıyabilir. | Uygulandı |
| [0114](ADR-0114-modul-ozeti.md) | Modül Özeti — Örnek Sınırında Kombinasyonel Bağımlılık: Saatsiz Modülün Çıkışı Girişlerinin Alanını Taşır, E4007 Alt Modülün İçinden Geçer | Her modül için bir kez, çocuktan başlayarak çıkış → kombinasyonel bağlı girişler özeti çıkarılır (port başına; `on`, register ve `sync()` keser). Saatsiz modülün ve saatsiz extern'in (en kötü durum) çıkışı örnek sitesinde bağlı girişlerinin alanını taşır; iki alan aynı çıkışta birleşirse E3001 örnek sitesinde. E4007 alt modül, saatsiz extern ve yerleşik primitiften (Yosys ile denetlenen tablo) geçer; saatli extern opak; `@no_protocol_check` yalnız saatsiz extern varsayımına dayanan yolu kapatır. | Uygulandı |
| [0124](ADR-0124-reset-yolu-sync-ve-baglama.md) | Reset'in Örneğe Yolu — `sync()` Reset Taşımaz, Reset Portuna Yalnız Reset Giriş Portu Bağlanır (#340) | `sync()`/`sync3()` kaynağı reset ise E2003; reset tipli porta ebeveynin reset giriş portunun adından başka bir değer (tipsiz/tipli `let`, `if`, `match`, `sync()` sonucu) bağlanırsa E2003 (ADR-0065 §1'in kuralı). Volt alt modülüne makine önerisi: reset portunu yazma, otomatik port senkronize reset'i alır; extern'e öneri yok, ham reset (W3011) ya da içte senkronlama. active_low'da tesadüfen çalışan `sync()` yazımı da reddedilir. Sessiz yanlış düzeltmesi, v0.1.3. | Uygulandı |
| [0140](ADR-0140-domain-alani-bir-kez.md) | Domain Bildiriminde Her Alan Bir Kez — İkinci Yazım E1003, Alanlar Tek Okuyucudan | Bir `domain` bildiriminde her alan anahtarı (`clock`, `frequency`, `reset`, `reset_cycles`, `reset_sequence`, `trust_level`) en çok bir kez yazılır; ikinci yazım E1003'tür ve iki alanı gösterir (ayrıştırıcıda, tek yerde). Bildirimi okuyan beş yer (tip denetimi, RDC, kısıt modelinin iki yeri, SV) alanları ortak `volt_ast::domain_fields`'tan alır; önce yinelenen `reset` alanında SV senkronizör üretiyor, XDC onun `ASYNC_REG` satırını yazmıyordu (#420). Sessiz yanlış düzeltmesi, yeni kod yok. | Uygulandı |
| [0150](ADR-0150-saat-kimligi.md) | Saat Kimliği — CDC'de ve Reset Paylaşımında Saat Alandır, Örneğin Saat Çıkışı Kendi Alanını Açar, R6'da Saat Ağdır | Bir örneğin açıklamasız ya da bağlanmamış sembolik alanlı saat çıkışı (PLL'in `out c0 : clock`) (örnek, port) başına yeni bir saat alanı açar (`p.c0`); senkronizörsüz kesişmeler E3001 alır (önce `Timeless`, tanısız, #208). Reset paylaşımı (R5/R5', E3003/W3010) saatleri alan olarak sayar ve örnek çıkışı saatlerini de sayar; aynı alandaki iki saat portu tek saattir (önce yanlış W3010, async'te yanlış E3003, #79), yalnız atanan saat çıkış portu sayılmaz. R6 ağ saymaya, E3010 port saymaya devam eder. Örnek saatine `sync()` ya da reset senkronizörü önermeyen help'ler; yeni kod yok. Sessiz yanlış düzeltmesi (ADR-0100). | Uygulandı |

## Yerleşik primitifler (stdlib)

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0027](ADR-0027-stdlib-mimarisi.md) | Stdlib Mimarisi — CDC Primitifleri Derleyicide Yerleşik | CDC primitifleri (AsyncFifo, HandshakeSync, …) derleyicide yerleşik stdlib bileşenleridir. | Uygulandı |
| [0029](ADR-0029-stdlib-gunluk-yapi-taslari.md) | Stdlib Genişletmesi — Tek Saatli Günlük Yapı Taşları | Tek saatli günlük yapı taşları (FIFO, RAM, kaydırma yazmacı, arbiter …) yerleşik primitif olur. | Uygulandı |
| [0049](ADR-0049-domain-aware-bellek.md) | Domain-Aware Bellek — `AsyncDualPortRam<T, DEPTH>` | `AsyncDualPortRam<T, DEPTH>` iki saat alanlı yerleşik bellektir. | Uygulandı |
| [0050](ADR-0050-handshake-primitifi.md) | `Handshake<T>` — Yerleşik Tek Saatli El Sıkışma Bundle'ı | `Handshake<T>` valid/ready el sıkışmasını otomatik protokol kontratlarıyla yerleşik bundle olarak sunar. | Kısmen yerini aldı: ADR-0114 |
| [0087](ADR-0087-primitif-struct-ogeleri.md) | Yerleşik Primitiflerde Struct / Enum Öğe Tipi | Yerleşik primitifler struct/enum öğe tipini tek paketlenmiş sözcük olarak saklar. | Uygulandı |
| [0102](ADR-0102-stdlib-adli-kullanici-modulu.md) | Standart Kütüphane Adını Taşıyan Kullanıcı Modülü — E1016 | Yerleşik adlı `extern module` bildirimde, yerleşik adlı Volt modülü örneklendiği yerde E1016; yerleşik artık sessizce yerine geçmez. Üst modül olarak bu ad geçerli kalır. | Uygulandı |

## Güven ve bilgi akışı

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0020](ADR-0020-guvenlik-akis-denetimi.md) | Güvenlik Akış Denetimi — `trust_level` Domain'in Dördüncü Boyutu | `trust_level` domain'in dördüncü boyutudur; güvenlik akışı domain denetimiyle yapılır. | Uygulandı |
| [0052](ADR-0052-guven-seviyeleri.md) | Güven Seviyeleri — `trust_level`, Bilgi Akışı Denetimi (E3009) ve `declassify` | `trust_level` kafesinde bilgi akışı denetlenir (E3009); `declassify` iz bırakarak seviyeyi düşürür. | Uygulandı |

## Kontratlar ve formal doğrulama

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0011](ADR-0011-kontrat-sistemi.md) | Kontrat Sistemi — `requires` / `ensures` / `invariant` / `cover` | Modüller `requires` / `ensures` / `invariant` / `cover` kontratları taşır; SVA ve SymbiYosys ile doğrulanır. | Kısmen yerini aldı: ADR-0097 |
| [0014](ADR-0014-kontrat-kademeli-benimseme.md) | Kontrat Sistemi Kademeli Benimseme — Hiçbir Kontrat Zorunlu Değil | Hiçbir kontrat zorunlu değildir; kontratsız tasarım uyarısız derlenir. | Uygulandı |
| [0016](ADR-0016-hook-kontrat-uyumu.md) | Hook Mekanizması — Kontrat Altında Politika Enjeksiyonu (`hook` Rezerve) | `hook` anahtar kelimesi kontrat altında politika enjeksiyonu için ayrıldı; mekanizma yok. | Rezerve |
| [0040](ADR-0040-ardisik-kontratlar.md) | Ardışık Kontratlar — `prev()` Yerleşiği | `prev()` yerleşiği bir önceki çevrime bakan ardışık kontratları yazdırır. | Uygulandı |
| [0055](ADR-0055-paralel-formal-dogrulama.md) | Paralel Formal Doğrulama — `volt verify -j`, Modül Başına sby Görevi, Kaynak Sıralı Rapor | `volt verify -j` modül başına sby görevlerini paralel koşar, raporu kaynak sırasında verir. | Kısmen yerini aldı: ADR-0097 |
| [0066](ADR-0066-otomatik-fsm-sayac-kontratlari.md) | Otomatik FSM ve Sayaç Kontratları | FSM ve sayaçlar için geçiş/durum cover'ları ve sınır invariant'ları otomatik üretilir. | Kısmen yerini aldı: ADR-0074, ADR-0086 |
| [0082](ADR-0082-varsayilan-formal-motoru.md) | Varsayılan Formal Motoru — boolector; bitwuzla Seçeneği, Portföy ve Otomatik Seçim Reddedildi | Varsayılan formal motoru boolector olur; `--engine bitwuzla` seçeneği eklenir. | Uygulandı |
| [0086](ADR-0086-otomatik-cover-erisilebilirligi.md) | Otomatik Cover'ların Yapısal Erişilebilirliği — Cover Kipinde Yanlış E5001 Yok | Otomatik cover yapısal olarak ölü değilse cover kipinde E5001 sayılmaz. | Uygulandı |
| [0097](ADR-0097-alt-ornek-yukumlulukleri.md) | Alt Örnek Yükümlülükleri — Örneğin `requires`/`assume`'u Üst Görevde `assert`, Saatsiz Kontrat E5005, Boş Doğrulama E5006 | Bir örneğin ön koşulu onu süren üst modülün görevinde denetlenir; saatsiz modülün kontratı ve hiçbir şey denetlemeyen koşu başarı sayılmaz. | Uygulandı |

## Simülasyon ve test dili

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0033](ADR-0033-test-bloklari-ve-simulasyon.md) | Test blokları ve Verilator simülasyon köprüsü | Modüle `test` blokları yazılır; `volt test` bunları Verilator tezgâhına çevirip koşar. | Kısmen yerini aldı: ADR-0089 |
| [0058](ADR-0058-test-dili-genisletme.md) | Test Dili Genişletme — Yerel Değişken, Dizi, `for`, `read_hex`, `load` | Test dili yerel değişken, dizi, çalışma zamanı `for`, `read_hex` ve `load` kazanır. | Kısmen yerini aldı: ADR-0080 |
| [0059](ADR-0059-test-port-genislik-kontrolu.md) | Test Bloğunda Port Genişlik Denetimi (E8512) | Test bloğunda porta sığmayan sabit E8512 olur, hesaplanmış değer koşuda testi düşürür. | Uygulandı |
| [0060](ADR-0060-test-sabit-yayilimi.md) | Test Bloğunda Sabit Yayılımı | Sabit `let` ve literal `const` değerleri E8512 denetimine derleme zamanında ulaşır. | Uygulandı |
| [0064](ADR-0064-simulasyonda-kontratlar.md) | Simülasyonda Kontratlar — İzleyici Olarak `volt test` | `volt test` kontratları izleyici olarak çalıştırır; assume ihlali testi düşürür, cover özeti basılır. | Uygulandı |
| [0089](ADR-0089-volt-test-proje-kesfi.md) | `volt test` — Proje Kökünden Özyinelemeli Test Keşfi | `volt test` testleri proje kökünden özyinelemeli olarak keşfeder. | Kısmen yerini aldı: ADR-0101 |
| [0092](ADR-0092-dalga-formunda-enum-adlari.md) | Dalga Formunda Enum ve Trit Adları — GTKWave Oturumu ve Çeviri Tabloları | `volt run --vcd` ve `volt verify` karşı örneği enum/Trit sinyallerini adlarıyla gösteren bir GTKWave oturumu yazar; RTL değişmez. | Uygulandı |
| [0101](ADR-0101-check-ve-test-ortak-kesif.md) | `volt check` ve `volt test` Ortak Keşif — Tek Keşif Fonksiyonu, Aynı Yol Biçimi, Kardeşsiz Test Dosyasında Tam Denetim | Argümansız `volt check` test dosyalarını `volt test`'in keşfiyle bulur; iki komut aynı öneksiz göreli yolu basar; `*_test.volt` kardeşi olmasa da `volt test` ile aynı tam denetimden geçer (editör dahil). | Uygulandı |
| [0130](ADR-0130-benzetimin-beklenmedik-bitisi.md) | Benzetimin Beklenmedik Bitişi — `volt test` Çıkış Kodunu ve Eksik Test Sonucunu Uzlaştırır, Başlamayan Test "not run" Olur (#377) | Grup koşusu yalnız her test sonucunu yazdıysa ve süreç 0 (hepsi geçti) ya da 1 (biri kaldı) ile çıktıysa olağandır; başka her bitişte (`$fatal`, `$error`, `$stop`, başarısız `assert`, çökme) yarıda kalan test kalır, başlamayanlar `not run` olur, koşu 5 ile çıkar; simülatör iletileri rapora girer. Olağan koşunun raporu değişmez. `$finish` kapsam dışı (#382). Sessiz yanlış düzeltmesi, v0.1.3. | Uygulandı |
| [0131](ADR-0131-struct-karsilastirmasinda-alan-degeri.md) | Bütün-Struct Karşılaştırmasında Literal Alanı, Alanın Tipinin Bir Değeri Olarak Denetlenir (#375) | `assert_eq(dut.q, P { .. })` literalinin her alanı, bütün-struct yazımındaki kuralla (`PortWidth::accepts`) denetlenir: sabit sığmayan alan E8512, hesaplanmış alan koşuda `port_overflow`; testbench artık maskelemez. İşaretli alanda `0 - 1` geçerlidir. Sessiz yanlış düzeltmesi, v0.1.3. | Uygulandı |
| [0132](ADR-0132-test-dilinde-takma-ad-ve-sabit-genislik.md) | Test Dilinde Port Genişliği — Takma Ad ve Sabit İfadesi SV Üreticisiyle Aynı Tek Yerden Çözülür (#376) | Takma ad zinciri (`volt_ast::alias`) ve derleme zamanı sabiti (`volt_ast::const_eval`, `Emitter::eval_const`'ın anlamı, tek sınır 64) tek yerde; SV üreticisi, düzenler, testbench, test dili ve LSP aynı fonksiyonları çağırır, port genişliği `const_eval::width` ile. Takma adlı, `uint<W>` (`const W = 2 + 2`) ve uzun sabit zincirli portlarda E8512, `port_overflow` ve `load` E8510 çalışır; sınırı aşan sabit E2005 (tahmin yok). Üretilen SV bayt bayt aynı. Sessiz yanlış düzeltmesi, v0.1.3. | Uygulandı |

## SV üretimi

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0008](ADR-0008-sv-cikti-stili.md) | SV Çıktı Stili — `always_ff`, Açık Genişlik, Yasak Liste (x/z Üretilmez) | Üretilen SV `always_ff` ve açık genişlik kullanır; x/z ve yasak listedeki yapılar üretilmez. | Uygulandı |
| [0010](ADR-0010-arka-uc-circt-ertelendi.md) | Arka Uç — CIRCT Dialect Seçimi Ertelendi, Doğrudan SystemVerilog Üretimi | CIRCT arka ucu ertelendi; SystemVerilog doğrudan metin şablonlarıyla üretilir. | Uygulandı |
| [0012](ADR-0012-sv-cikti-ongorulebilirlik.md) | SV Çıktı Öngörülebilirlik Garantisi — 1:1 Modül, İsim Korunumu, ECO Uyumu | Her Volt modülü tek SV modülüne iner ve adlar korunur; çıktı okunabilir ve ECO'ya uygundur. | Uygulandı |
| [0024](ADR-0024-sv-cikti-adlandirma.md) | SV Çıktı Dosyası Adlandırması — DECLFILENAME Çakışması | Her modül kendi adını taşıyan SV dosyasına yazılır (Verilator DECLFILENAME). | Uygulandı |
| [0026](ADR-0026-uretilen-kod-dili.md) | Üretilen Kodun Dili — Her Zaman İngilizce | Üretilen kodun başlıkları ve yorumları her zaman İngilizcedir. | Uygulandı |
| [0057](ADR-0057-sv-operator-onceligi.md) | SV Üretiminde Operatör Önceliği — Parantez Kararı Hedef Dilin Tablosuyla Verilir | SV'de parantez kararı IEEE 1800 öncelik tablosuyla verilir (sessiz yanlış derleme düzeltmesi). | Uygulandı |
| [0062](ADR-0062-trit-sv-eslemesi.md) | Trit SV Eşlemesi — İşaretli 2 Bit ve Çarpansız Ternary MAC | `Trit` SV'de `logic signed [1:0]` olarak eşlenir; `Trit * x` çarpansız seçiciye iner. | Uygulandı |
| [0071](ADR-0071-extern-sv-eslemesi.md) | `extern module` Örneklemesinin SV Eşlemesi ve ui/pass Build Denetimi | `extern module` örnekleri SV'ye bildirilen portlarıyla iner; ui/pass fixture'ları build'den de geçer. | Uygulandı |
| [0076](ADR-0076-extern-kaynaklari.md) | extern Modül Kaynakları — `@source`, Extern İçi CDC ve Flop'suz Modülün Reset Portu | `@source` extern modülün SV kaynağını bağlar (E1012); extern içi CDC gizlenmez, raporlanır. | Uygulandı |
| [0078](ADR-0078-hedef-dil-ayrilmis-sozcukleri.md) | Hedef Dillerin Ayrılmış Sözcükleri — SV Anahtar Sözcüğü Ad Olamaz | Hedef dillerin (SV, Rust, C/C++) ayrılmış sözcükleri ad olamaz (E1013); sessiz yeniden adlandırma yok. | Uygulandı |
| [0090](ADR-0090-uretilen-ad-carpismalari.md) | Üretilen Ad Çarpışmaları ve `let x = sync(...)` | Üretilen SV adı başka bir adla çakışırsa E1003 olur; `let x = sync(...)` desteklenir. | Uygulandı |
| [0111](ADR-0111-orneklenmemis-generic-modul.md) | Hiç Örneklenmemiş Generic Modül — SystemVerilog Üretilmez, W1006 | Monomorfizasyondan sonra generic parametreli kalan modül şablondur: SV'si, SVA'sı ve kısıtları üretilmez; ana dosyadaki şablon W1006 alır (metni parametreli çıktı önerisini, #171, gösterir). Generic olmayan örneklenmemiş modül değişmez. | Uygulandı |

## Zamanlama kısıtları (SDC/XDC)

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0048](ADR-0048-zamanlama-kisitlari.md) | Zamanlama Kısıtları — Uygulanmayan Nitelikler W0021 Üretir, SDC Üretimi V1 Planı | Uygulanmayan nitelikler W0021 üretir; SDC üretimi için V1 planı çizildi. | Kısmen yerini aldı: ADR-0054 |
| [0054](ADR-0054-sdc-uretimi.md) | SDC/XDC Üretimi — `@timing` Uygulanıyor, Zamanlama Kısıtları Domain Bilgisinden Türetiliyor | `@timing` uygulanır; SDC/XDC kısıtları domain bilgisinden türetilir. | Kısmen yerini aldı: ADR-0065 |

## HW-SW köprüsü (`@mmio`)

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0044](ADR-0044-mmio-register-haritasi.md) | `@mmio` Register Haritası — Bellek Eşlemeli Register Blokları | `@mmio` bellek eşlemeli register bloklarını tanımlar ve RTL'e açar. | Uygulandı |
| [0053](ADR-0053-hw-sw-koprusu.md) | HW-SW Köprüsü — `@mmio` Haritasından Sürücü, Başlık, `regmap.json` ve Belge Üretimi | `@mmio` haritasından Rust/C sürücüsü, başlık, `regmap.json` ve belge üretilir. | Uygulandı |
| [0063](ADR-0063-regmap-tutarlilik-denetimi.md) | Register Haritası Tutarlılık Denetimi — `check-regmap` ve `--check-regmap` | `check-regmap` bayat sürücüyü, `build --check-regmap` sürücü ile SV uyuşmazlığını yakalar (E9003/E9004). | Uygulandı |

## Modüller, paketler ve proje

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0017](ADR-0017-modul-sistemi-ve-paket-semantigi.md) | Modül Sistemi ve Paket Semantiği — `package` / `use` / `pub` | `package` / `use` / `pub` ile modül sistemi ve görünürlük kuralları tanımlanır. | Uygulandı |
| [0022](ADR-0022-semver-donanim-kurallari.md) | SemVer Donanım Kuralları — `@version`, `@abi_version`, Anlamsal Diff (Rezerve) | `@version` / `@abi_version` ile donanım için SemVer ve anlamsal diff planlandı. | Rezerve |
| [0042](ADR-0042-coklu-dosya-derleme.md) | Çoklu Dosya Derleme ve Import Sistemi | Birden çok dosya `use` ile tek derleme birimi olur; her modül ayrı SV dosyasına yazılır. | Uygulandı |
| [0061](ADR-0061-volt-toml-arama-tavani.md) | Volt.toml Aramasına Tavan | Volt.toml araması git kökünde ve ev dizininde durur; `VOLT_MANIFEST_DIR` geçersiz kılar. | Uygulandı |

## Araç zinciri, CLI ve LSP

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0021](ADR-0021-artifact-uretim-ve-cli-sozlesmesi.md) | Artifact Üretim Mimarisi ve CLI Sözleşmesi — Tek Kaynak, `build/` Dizini, Çıkış Kodları | Tüm çıktılar tek kaynaktan `build/` altına üretilir; çıkış kodları ve stdout/stderr ayrımı sözleşmedir. | Kabul edildi |
| [0084](ADR-0084-doctor-ve-new.md) | `volt doctor` ve `volt new` / `volt init` — Kurulum Teşhisi, Tek Kaynaklı Araç Keşfi, Doğrulanmış Şablonlar | `volt doctor` kurulumu teşhis eder; `volt new` / `volt init` doğrulanmış şablonlardan proje kurar. | Uygulandı |
| [0091](ADR-0091-lsp-inlay-quick-fix.md) | LSP — Inlay İpuçları, Quick Fix ve Protokol Testleri | LSP tip, saat alanı ve gecikme inlay ipuçları ile tek öneriden quick fix sunar. | Uygulandı |
| [0095](ADR-0095-proje-kipi-test-dalga-formu-watch.md) | Proje Kipi — Argümansız check/build/run/verify, Düşen Testin Dalga Formu ve `volt test --watch` | Dosyasız komutlar Volt.toml projesinde çalışır, üst modül `top` ya da tek adaydan gelir; düşen test izle yeniden koşup `Waveform` satırı verir; `--watch` kayıtta yeniden koşar. | Uygulandı |
| [0138](ADR-0138-cikti-koku-ve-baglantilar.md) | Çıktı Yazımı Kökün Altında Kalır — Bağlantının Üzerinden Yazılmaz, Tek Yazma Kapısı | Her komutun bir çıktı kökü vardır (çalışma dizini; `--target-dir`, `volt new`'in dizini ya da `--vcd`'nin dizini verildiyse o): kökün altındaki yolda ya da hedefte bir sembolik bağlantı (Windows'ta junction: yönlendiren, name surrogate reparse point; OneDrive yer tutucusu bağlantı değildir) ya da kök dışına çıkan hedef yazımı reddeder, çıkış kodu 3, yeni tanı kodu yok. volt-driver'ın bütün yazımları tek yardımcıdan geçer; izin listesi testi başka bir doğrudan yazımı düşürür (#221, #427). | Uygulandı |

## Tanılar ve sağlamlık (fuzz, sınırlar)

| No | Başlık | Özet | Durum |
|---|---|---|---|
| [0004](ADR-0004-tani-sozlesmesi.md) | Tanı Sözleşmesi — Hata Kodu Formatı, 5 Parçalı Mesaj, Tanı Dili | Her tanı kod, konum, açıklama, öneri ve spec referansından oluşan beş parçayı taşır; varsayılan dil İngilizcedir. | Uygulandı |
| [0067](ADR-0067-bundle-dongu-ve-duzlestirme-butcesi.md) | Özyineli Bundle Tespiti ve Düzleştirme Bütçesi | Kendini içeren bundle E4009, düzleştirme bütçesi aşımı E4010 ile reddedilir. | Kısmen yerini aldı: ADR-0068 |
| [0068](ADR-0068-tani-katlama-ve-ust-sinir.md) | Açılan Kopyalarda Özdeş Tanı Katlama, Tanı Üst Sınırı ve Açılım Düğüm Bütçesi | Açılan kopyalardaki özdeş tanılar katlanır, tanı sayısı sınırlanır (W0023) ve açılım düğüm bütçesi konur. | Uygulandı |
| [0070](ADR-0070-tani-tutarliligi.md) | Tanı Tutarlılığı — `check`, LSP ve `build` Aynı Şeyi Söyler | `check`, LSP ve `build` tek ortak boru hattından geçer ve aynı tanıları üretir. | Uygulandı |
| [0072](ADR-0072-kucuk-tani-duzeltmeleri.md) | Küçük Tanı Düzeltmeleri — Kaynak Adı, E4011, Yerleşik Argüman Sayısı, Ölü Reset Zinciri | Açılmış kopyalarda kaynak adı, yeni E4011, yerleşik argüman sayısı ve ölü reset zinciri düzeltilir. | Uygulandı |
| [0075](ADR-0075-yaniltici-rapor-ve-tani-temizligi.md) | Yanıltıcı Raporlar ve Tanı Kalitesi — verify Durumları, Tek Kod Tek Bulgu, Kapı Arkasında E0014 | `verify` sby'nin beş durumunu ayrı raporlar (E5002, zaman aşımı); bir bulgu tek kodla bildirilir. | Uygulandı |
| [0079](ADR-0079-cikti-dogrulama-agi.md) | Çıktı Doğrulama Ağı — Her Çıktı Gerçek Tüketicisiyle Denetlenir | Her çıktı testte gerçek tüketicisiyle (Verilator, Yosys, OpenSTA, C/Rust derleyicileri) denetlenir. | Kısmen yerini aldı: ADR-0107 |
| [0107](ADR-0107-arac-testleri-atlanamaz.md) | Araç İsteyen Testler CI'da Atlanamaz — Araç Defteri, Tek Araçlı İş, Sıfır SKIP | Testlerin her araç sorgusu deftere (`VOLT_TOOL_LEDGER`) yazılır; araçlı iş bütün testleri `VOLT_REQUIRE_TOOLS=all` ile, elle liste olmadan koşturur; araçlı işte tek SKIP işi düşürür; araçsız işte görülen her araçlı testin araç zorunluyken koştuğu denetlenir. SDC taramasının istisnaları gerekçeli ve günlükte görünür. | Uygulandı |
| [0121](ADR-0121-hakem-verilator-5054.md) | Hakem Verilator 5.054 — Docker Arka Ucunun İmajı ve CI'ın Verilator'ı 5.054'e Geçer (#309) | Docker arka ucunun simülasyon imajı ve CI'ın hakemi `verilator/verilator:v5.054` (özetle sabit): 5.050–5.052'nin işaretli `>>>` hatası Volt'un sabit göremediği, sabite bağlı port miktarında da kapanır. `-fno-dfg` kalır (Verilator #9060 açık); 5.054'te kalan dar hata (Verilator #9256: geniş, w mod 32 = 1, bileşik, sabite bağlı port) bilinen sınırdır. Kanaryalar DFG açık sonucu ve #9256'yı sürüm başına ölçer. | Uygulandı |
| [0108](ADR-0108-fark-ve-metamorfik-test.md) | Aritmetik Anlam için Fark ve Metamorfik Test — Derleyiciden Bağımsız Referans Model, Araçlı İşte Sabit Tohumlu Koşu | Volt ifade anlamı spesifikasyondan bağımsız bir modelle yazılır; rastgele ifadeler dokuz biçimde (satır içi, `let`, alt ifade `let`'e çıkarılmış, ek parantez, yer değişimi, karşılaştırma, literal karşılaştırma, geniş hedef, sözleşme) Verilator'da modelle karşılaştırılır; araçlı işte sabit tohumlu 2000 ifade, büyük koşu elle. `as` sonucunun SV işareti hedefin işaretidir; değeri genişliğe bağlı alt ifade geniş bağlama doğal değeriyle girer. | Uygulandı |
| [0109](ADR-0109-mutasyon-testi.md) | Mutasyon Testi — cargo-mutants, Yalnız Elle Tetiklenen Parçalı Koşu, Kapsam ve Hariç Tutma Kuralı | Testlerin kendisi cargo-mutants ile ölçülür: kapsam `.cargo/mutants.toml`'da (1. aşama: SV ifade üretimi, genişlik ve tür çıkarımı), her mutant için bütün çalışma alanının testleri nextest ile; yalnız `workflow_dispatch`, parça sayısı ölçülen mutant süresinden (parça 4 saati geçmesin; şimdi 15), her parçada araçlar zorunlu; missed mutantlar eşdeğer (gerekçeli `exclude_re`), kör nokta ve şüpheli (issue) olarak ayrılır; kodda `#[mutants::skip]` yok, skor rozeti yok. | Kısmen yerini aldı: ADR-0128, ADR-0129, ADR-0133 |
| [0117](ADR-0117-metamorfik-test-ve-gercek-hata-derlemi.md) | Metamorfik Test ve Gerçek Hata Derlemi — Aynı Tasarımın İki Yazımı Aynı Tanıyı ve Aynı Donanımı Verir | Şartnamenin eşdeğer dediği iki yazım arasında yeniden yazımlar (her biri dayanağı olan şartname cümlesini taşır, derleyiciden bağımsız metin düzeyinde çalışır) derleme uygulanır; `volt check` ve `volt build` üzerinden aynı kodlar, hatalarda yeniden yazıma göre aynı birincil konum, aynı güvenlik kararları ve Verilator'da rastgele uyaranla aynı çıkışlar beklenir. `tests/real_bugs/` kapanan her sessiz hatanın en küçük yeniden üretimidir. Açık issue'nun yeniden ürettiği başarısızlık issue numarasıyla katı listededir; issue kapanınca ya da PR onu kapatınca kayıt durursa iş akışı düşer. PR katmanı `cargo test`'te, bütün derlem gecelik. | Uygulandı |
| [0123](ADR-0123-gecelik-fark-testi.md) | Fark Testinin Büyük Koşusu Her Gece; Gecelik İşler Akşam Saatinde, Tohum Gecenin Tarihinden (#255) | Büyük koşu her gece ve elle; fark testi, metamorfik ve fuzz geceleri 17:03, 18:21, 18:40 UTC. Gecelik tohum koşunun başlangıcından 12 saat önceki UTC tarihinden (fark testinde `YYYYMMDD00 + k`), günlüğe ve iş özetine yazılır. Kırmızı gece sabit başlıklı issue'yu açar ya da yorum ekler (elle koşu yalnız `issue=on` ile); ccache yalnız iş içinde; bütçe 4 × 12 500. Gecikmeler ve saat 2026-11-25'te yeniden ölçülür. | Uygulandı |
| [0128](ADR-0128-mutasyon-kapisinin-suresi.md) | Mutasyon Kapısının Süresi — Test Sırası, Koşu Başına Tek Temel Koşu, Sabit Zaman Aşımı Tabanı ve Parça Sayısı; Sonuçlar Birebir Aynı Kalır | Kapının süresi sonucu değiştirmeden kısalır (aynı mutantlar, aynı testler, her mutantın sonucu aynı; #366 ölçümü). nextest profili `mutants`: PR'ın dokunduğu test ikilileri önce, `volt-driver` dışındaki crate'ler sonra, yavaş Verilator ikilileri en sonda; `volt-sv-emit/build.rs` var olmayan git dosyasını izlemez. Sonraki adımlar: koşu başına tek temel koşu ve sabit zaman aşımı tabanı, ölçülen t ile parça sayısı. Her ayar sabit bir referans koşuyla `mutants_compare.py` ile karşılaştırılır; değişen mutant ayarı geri aldırır. | Kabul edildi |
| [0129](ADR-0129-kapinin-yeniden-denemesi.md) | Mutasyon Kapısının Yeniden Denemesi — Yalnız Test Dosyası Değişen Push'ta Yalnız Sonucu Değişebilecek Mutantlar Yeniden Sınanır | PR'ın son tam kapı koşusundan beri mutantlar ve ortam aynıysa ve değişen her yol bir paketin `tests/`'indeyse kapı yalnız şunları yeniden sınar: o koşunun missed, timeout ve bellek sınırı mutantları, sınamadıkları ve yakalayan test ikilisi (mutantın günlüğündeki nextest hata satırı) bu push'ta değişen caught mutantlar; kalanın sonucu taşınır ve özet "retest: run …" der. Başka her durumda kapı tam koşar. | Uygulandı |
| [0133](ADR-0133-kaymayan-haric-tutma-kayitlari.md) | Mutasyon Hariç Tutma Kayıtları Satıra Değil Fonksiyona ve Değişikliğe Bağlıdır — Ayırt Edici İpucu Sütundur, Satır Bilgidir | `exclude_re` kaydı `<dosya>\.rs:\d+:\d+: <değişiklik> in <fonksiyon>$` biçimindedir, satırı hiç sabitlemez; aynı değişiklik aynı fonksiyonda birden çok kez geçiyorsa ayırt edici ipucu sütundur (üste satır eklenince değişmez). `# expect:` adları dosya, sütun, değişiklik ve fonksiyonla karşılaştırılır, satır numarası bilgidir (`check --fix-lines` yazar); belirsiz kayıt denetimi düşürür. Denetim `just check`'te de koşar (`--offline`; sabitlenen cargo-mutants kurulu değilse atlar ve bunu söyler). Hariç tutulan küme birebir aynı. | Uygulandı |
| [0134](ADR-0134-mutasyon-ozeti-basarisizlikta-kapali.md) | Mutasyon Kapısının Özeti Başarısızlıkta Kapalı Kalır — Önceki İşlerden Biri Planlandığı Gibi Bitmezse Özet Kırmızıdır | "Mutation test summary" koşu iptal edilmedikçe koşar ve önce önceki işlerin sonucunu denetler (`mutants_summary.py --needs`): tools işi geçti ve ya parça planlamadı (temel koşu ve parçalar atlandı) ya da temel koşu ve her parça geçti; başka her bileşim kırmızıdır, ileti ne olduğunu, neden kırmızı olduğunu ve ne yapılabileceğini söyler (ADR-0125). Önceden tools işi düşünce özet atlanıyor ve GitHub bunu geçmiş sayıyordu (#398). Mutant listesi ve sonuçları aynı. | Uygulandı |
| [0143](ADR-0143-fuzz-basarisizlikta-kapali.md) | Fuzz Başarısızlıkta Kapalı Kalır — Gerçek Fuzz Süresi Ölçülür, Gece Derlemi Küçültülür, PR Tohumlardan Fuzz Eder | `fuzz_health.py` zaman damgalı libFuzzer logundan yeniden oynatma ve gerçek fuzz süresini (`INITED` → `Done`) ölçer; `INITED` ya da `Done` yoksa ya da gerçek fuzz bütçenin yarısından azsa iş kırmızıdır, ölçümler iş özetine yazılır. Gece derlemi 4 KB'a kesilip `-merge=1` ile küçültülür, kapsamı aynı ikiliyle korunduysa kaydedilir. PR işi yalnız `tests/ui` ve `tests/fuzz_regressions`'tan 120 s fuzz eder. `-timeout=10`, `-report_slow_units=2`; artifact her koşuda. | Uygulandı |
| [0144](ADR-0144-fark-testinin-kapsami-ve-beklenen-ret.md) | Fark Testinin Kapsamı Ölçülür, Trit Üretilir, Tanımsız İşlemler Beklenen Retle Sınanır | Her koşu üretilen tipleri, işlemleri ve biçimleri sayar; dilin ifade düzeyindeki listesi tek tabloda, hiç üretilmeyenler raporda; sabit tohumlu test bir tür sıfıra düşünce kırmızı. Model ve üreteç Trit'i taşır (`-t`, `t * u`, `t ± u` → i3, `t * x` → iN, `t as iN`, karşılaştırma); varsayımlar A15 (Trit çarpımının taşması) ve A16 (Trit sıralaması). Beklenen ret ölçütü her tipin tanımsız işlemlerini tek tablodan üretir ve tam kodunu bekler (Trit'te `~ & \| ^ << >>`, bit seçme E2003); Verilator'suz, `--volt` ile eski ikiliye de uygulanır (v0.1.3'te #434'ü bulur). | Uygulandı |
| [0113](ADR-0113-tohumlanmis-hata-testi.md) | Tohumlanmış Hata Testi — Güvenlik Denetimleri Güvensiz Tasarımı Kaçırıyor mu? | Temiz derlenen her tasarıma (örnekler, kitap, fikstürler) tek noktalı tehlike mutasyonları uygulanır; beklenen kod şartnameden elle belirlenir, derleyici çıktısından alınmaz; yakın ıskalar hiçbir güvenlik kodu üretmemelidir. Kaçırılan, farklı kodla reddedilen ve yanlış alarm veren mutantlar issue numaralarıyla katı listelerdedir: listede olmayan sonuç da düzelen liste satırı da testi düşürür. `cargo test` içinde, araçsız koşar. | Uygulandı |
| [0080](ADR-0080-ozyineleme-derinligi.md) | Özyineleme Derinliği — Parser Ağacı Sınırlar, Derleyici Bilinen Yığında Koşar | Parser ağaç derinliğini 256 ile sınırlar (E0018); derleyici 64 MB'lık yığında koşar. | Uygulandı |
| [0098](ADR-0098-sessiz-kabul-ikinci-tur.md) | Sessiz Kabul, İkinci Tur — Register'a `=` E0019, Etkisiz Nitelik W0024, Ayrılmış Reset Anahtarları, Gerçek Reset Portlu Testbench, Joker Kol Kuralı | `for` içinde yazılan register reset alır; register'a `on` dışında `=` E0019; bağlanmayan ya da okunmadığı yerdeki nitelik W0024; `reset_cycles`/`reset_sequence` E0003; testbench yalnız var olan reset portlarını sürer; HIR, SV üretimi ve alçaltmada joker enum kolu yasak. Ek: tele `on` bloğunda `<=` E0020; kenarsız (`clock = none`) alanda `on` bloğu E3016; kontrat toplayıcıları parça seçimine ve dizi literaline iner. Ek 2: üretici varsayım yapmaz — kenarsız saatin her flop kullanımı (`sync()`, yerleşik primitif, alt modül saat portu, kontrat) E3016; çıkış portuna `on` bloğunda `<=` E0020; SV üretiminden önce flop denetimi. | Uygulandı |
| [0099](ADR-0099-oneri-ileti-aciklama-kalitesi.md) | Öneri, İleti ve Açıklama Kalitesi — Gidiş-Dönüş Denetimi, Okura Dönük Metin, W0025, Derleme Damgası, Ön Uç E3002 | Her derleyici önerisi uygulanınca tanı gider ve yeni tanı çıkmaz (birebir kapsamalı test); öneri birden çok düzenleme olabilir. Okura dönük metin ADR numarası ve ölü bağlantı taşımaz; Volt.toml'un bilinmeyen anahtarı W0025; Verilator obj dizini damgalı; `on <veri>` ve saat açıklama döngüsü ön uçta E3002; testlerde araç arka ucu açık. | Kısmen yerini aldı: ADR-0135 |
| [0118](ADR-0118-kacis-yollari.md) | Kaçış Yolları — Dar, Bilinçli, Gerekçeli, Görünür ve Denetlenebilir | Derleyicinin kanıtlayamadığını kullanıcının beyan ettiği her yer (kaçış) yedi kurala uyar: dar, bilinçli, gerekçeli, iz bırakan, `volt check` raporunda toplanan, Volt.toml `[escapes]` politikasıyla sınırlanabilen, kanıtlanabilen kısmı denetlenen. Hepsi v0.2.0'da (ADR-0100: son hanede yeni kod ve seçenek yok): çok alanlı extern ve saatsiz extern'in anotasyonlu çıkışı açık, gerekçeli kaçış işareti ister (yoksa otomatik düzeltmeli hata, varsa iz uyarısı), kaçış raporu, `[escapes]` politikası (tanınmayan değer yapılandırma hatası), E6003/E6004 kanıtı (#231, #292, #293). | Kısmen yerini aldı: ADR-0125 |
| [0125](ADR-0125-tani-ilkesi.md) | Tanı İlkesi — Ne Oldu, Neden, Ne Yapabilirsin; Kaçış Son Çaredir | Her tanı ne olduğunu, neden olmadığını (`= neden:` satırı) ve ne yapılabileceğini söyler; help üç durumdan birini bildirir (yol var; yol yok, resmi kaçış var; ikisi de yok), kaçış güvenli yoldan sonra ve bedeliyle anılır, makine önerisi kaçışı gerekçesiyle tek adımda uygulamaz. Öneriler ve explain örnekleri testte derlenir, üretilmeyen kodun explain'i denetimin bugün olmadığını söyler; beş CI kontrolü yalnız küçülen izin listeleriyle açılır. Tanı metni koşullu olarak son hanede değişebilir. Yedi aşama. | Kabul edildi |
