# ADR-0181: Takma Ad Gerçek Öğeye Tek Tablodan Bağlanır — Çözücüden Sonraki Geçitler `as` Adını Görmez

> Statü: Önerildi
> İlgili: ADR-0042 (§3: `as` yerel adı değiştirir, öğe aynıdır; "Ad eşleyen geçitler" ekindeki "takma ad … #161" satırları kapanır), ADR-0066 (otomatik kontrat adı kopyalar; bağlama kopyaya geçer), ADR-0081 (Karar 12.1: üreticinin kök kapsamlı yolları; takma adla bağlanmış yol da onlardandır), ADR-0137 (anlamsal karar ad çözümlemeden gelir: değer, fn ve saat alanı adları çözücünün sonucuyla bağlanır), ADR-0154 (kısıt hedefleri üreticinin adlarıyla aynı yerden: `sync()` köprüsünün adı `SyncNames`'ten, Karar 9)
> Issue: #161, #718, #722
> Tarih: 2026-12-16 (Karar 8-10: 2026-12-17)
> Etkilenen: `crates/volt-ast/src/visibility.rs` (`AliasTable` YENİ, `RootFilter`), `crates/volt-ast/src/lib.rs` (`SourceFile::import_aliases`), `crates/volt-ast/src/struct_signals.rs`, `crates/volt-syntax/src/parser/import_alias.rs` (YENİ), `crates/volt-syntax/src/parser/auto_contract/`, `crates/volt-syntax/src/unit.rs`, `crates/volt-hir/src/import_alias.rs` (YENİ), `crates/volt-hir/src/unit_load.rs`, `crates/volt-hir/src/resolve/` (`lookup_name`), `crates/volt-ast/src/sync_names.rs` (YENİ), `crates/volt-hir/src/constraints/walk.rs`, `crates/volt-sv-emit/src/` (`lib.rs`, `scope.rs`, `sva.rs`, `flop_audit.rs`, `inline/`, `structs/`), `crates/volt-driver/tests/import_alias_tests.rs` (YENİ), `tests/real_bugs/161_import_alias/`, `718_sync_of_a_constant.volt`, `722_untyped_let_with_the_name_of_a_constant.volt` (YENİ), `book/src/limitations.md` (#161 kalktı), `CHANGELOG.md`
> DOKUNULMADI: tanı kodları ve ileti biçimleri; `as` sözdizimi; `docs/spec/`; takma ad kullanmayan girdinin çıktısı, Karar 8'in iki tip düzeltmesi ve Karar 10 dışında

## Sorun

`use other::X as J` yerel adı değiştirir, öğe aynıdır (name-resolution.md
§3.3, ADR-0042 §3). Bunu yalnız ad çözücü uyguluyordu. Sonraki geçitler
öğeyi AST'deki metinle arıyor ve `J` adında bir öğe bulamıyordu:

- değer konumunda sabit SV'ye yazıldığı gibi iniyordu (`assign y = J;`),
  çıkış 0, tanı yok (sessiz yanlış);
- genişlik, dizi uzunluğu, fn çağrısı, struct, enum, tip, modül ve saat
  alanı yanlış kodla reddediliyordu (E2005, E0003, E2021, E3002);
- test bloğu takma adlı modülü ve sabiti bulamıyordu (E8501, E8506).

Kök: takma adın anlamı her geçitte ayrı bir soruydu ve tek geçit
cevaplıyordu.

## Seçenekler

1. Her geçide takma ad kuralı eklemek. Yirmiye yakın arama yeri var;
   unutulan her yer yeni bir sessiz yanlıştır. Reddedildi.
2. Bütün adları ayrıştırma sonunda bağlamak. Tek parçalı değer yolu bir
   yereli de adlandırabilir; doğru bağlama ikinci bir kapsam gezgini
   isterdi (ADR-0137'ye aykırı). Reddedildi.
3. Bütün adları çözücüden sonra bağlamak. Monomorflaştırma, bundle ve
   payload açılımı çözücüden önce koşar ve tip, modül ve enum adlarını
   metinle arar; geç kalırdı. Reddedildi.
4. Takma adlı sabitin yanına üretilmiş bir `const J` koymak. Yalnız
   sabitleri çözer, öteki öğeler kalırdı. Reddedildi.
5. **Seçilen:** tek tablo, iki bağlama adımı; her ad, anlamının
   bilindiği en erken yerde bağlanır.

## Karar

1. **Takma ad tablosu tek yerde kurulur.** `AliasTable`
   `volt_ast::visibility`'dedir. Onu yalnız `parse_unit` kurar, bir kez,
   dosya kapsamlarından; `SourceFile::import_aliases`'ta durur. İki
   bağlama adımı, kök kapsam süzgeci (`RootFilter`), çözücü ve üretici bu
   tabloyu okur; hiçbiri yeniden hesaplamaz. `FileScope` artık takma ad
   taşımaz: sürücünün ve editörün yeniden koştuğu `check_imports` ikinci
   bir tablo üretemez.
2. **Bağlamak, yoldaki metni gerçek ad yapmaktır.** Öğeyi adıyla arayan
   her geçit onu bulur. Yazılan ad, kullanımın konumuyla tabloda kalır.
3. **Birinci adım ayrıştırıcıdadır** (`parser/import_alias.rs`; birim sonu
   adımlarından önce): yalnız kök öğe adlandırabilen konumlar. Tip yolu,
   örnek hedefi, struct literalinin ve çok parçalı yolun başı, desen yolu,
   test bloğunun adları. Öğenin aynı adlı generic parametresi gölgeler.
4. **İkinci adım çözücünün sonucuyladır** (`volt_hir::import_alias`;
   `load_unit` sonunda): tek parçalı değer yolu (sabit, fn çağrısı,
   desendeki sabit), generic argümandaki çıplak ad ve port ya da alan
   bildiriminin `@Alan`'ı. Bunlar bir yereli ya da saat portunu da
   adlandırabilir; hangisi olduğunu çözücü söyler. Gövde bildiriminin
   `@Alan`'ı (`reg r : u8 @F`) yazıldığı gibi kalır: geçitler o alanı
   metinden değil, çözücünün sonucundan (`use_spans`) okur.
5. **Gölgeleme yazılan adladır** (§6). Çözücü bağlı adı yerel kapsamlarda
   yazıldığı hâliyle, kökte gerçek adıyla arar (`lookup_name`).
6. **Yakalanma yoktur.** Bağlanmış yol kök öğeyi adlandırır; gerçek adı
   taşıyan bir port, `let`, döngü değişkeni ya da fn parametresi onu
   yakalamaz. `y = X ^ J`'de (`X` port, `J` sabit `X`) iki ad ayrı
   kalır.
7. **Tanılar var olan düzeni korur.** Öğeyi tanımından anlatan ileti
   gerçek adı, kullanıcının yazdığı yolu alıntılayan ileti ve yazılacak
   kaynağı veren öneri yazılan adı gösterir (`SourceFile::written_name`).
8. **"Bu yol bir yereli adlandırıyor mu" tek yerde sorulur.**
   Ayrıştırılmış ağaçta `SourceFile::local_name`, açılmış ağaçta
   `SourceFile::local_name_in`. İkincisi birincisini çağırır ve bir küme
   daha bakar: fn açılımının ve struct indirgemesinin kullanım yerine
   taşıdığı kök kapsam yolları (`root_paths`, #154). Veri iki yerde durur,
   çünkü iki olgu farklı zamanda ve farklı şeye aittir: takma ad bağı
   kaynaktaki konuma aittir ve düğümün kopyasında da geçerlidir; taşınmış
   yol ise açılımda üretilen düğüme aittir, aynı konumdaki özgün yol
   yerel olabilir. Konumla tek tabloya yazmak bu ikisini karıştırırdı.
   Soruyu soran yerler: struct tipleri ve indirgeme, `Emitter::resolve`,
   argüman tipi (`DeclTypes::type_of`), SVA'nın port listesi, kısıt
   modeli. Argüman tipi bu kuralla iki sessiz yanlıştan kurtulur: tipi
   yazılmamış `let`, `reg` ya da örnek aynı adlı sabitin tipini almaz
   (#722), fn gövdesinin okuduğu sabit de çağıranın aynı adlı sinyalinin
   tipini almaz.
9. **Köprü adı tek yerden gelir ve çakışmaz.** `sync()`/`sync3()`
   register'ları kaynağın adını taşır (`sync_X_stage0`); takma adlı sabit
   gerçek adıyla anılır. Aynı modülde `X` adlı bir sinyal (struct'ta bir
   yaprağı) ya da aynı sabite ikinci bir takma ad da köprüleniyorsa sinyal
   adını korur, sabitinki `sync_X_2_stage0`, `sync_X_3_stage0` olur
   (sv-mapping.md §19'un eki). Ad `volt_ast::sync_names::SyncNames`'ten
   okunur; üretici ve kısıt modeli aynı adı yazar (ADR-0154). Aynı yazılan
   kaynağın ikinci `sync()`'i E1003 olarak kalır.
10. **`sync()`'in sabit kaynağı değeriyle yazılır** (#718), takma adlı
    olsun olmasın. Dayanak sv-mapping.md §10: "Skaler const: SV'de
    bildirilmez; kullanıldığı yerde değeriyle, bildirilen tipin
    genişliğinde yazılır." (Issue #718'in "spec söylemiyor" cümlesi bu
    satırı görmemişti.) Sabitin saati yoktur: yakalama register'ı
    üretilmez ve `set_false_path` yalnız `-to` taşır.

## Davranış

Takma adla yazılan tasarım, gerçek adla yazılanın tanılarını, SV'sini,
SVA'sını ve SDC/XDC kısıtlarını verir; ölçülen kapsam "Doğrulama"dadır.
Gerçek ad bir yerelle çakışıyorsa ölçü, yerelin adının farklı olduğu
yazımdır; `sync()` köprüsünün adı bu durumda Karar 9'a göre değişir. Yeni
tanı kodu yoktur. Önce çıkış 0 veren bir tasarım artık reddedilebilir:
gerçek adla reddedilen kullanım takma adla da reddedilir (ör. standart
kütüphane adı taşıyan modülün takma adla örneklenmesi, E1016). Sessiz
yanlış düzeltmesidir, son haneye girer (ADR-0100).

`sync()`'in sabit kaynağında çıkış baştan sabitin değeri **değildir**:
aşamalar register'dır ve reset'te 0 alır. Verilator'da ölçüldü (modülün
reset senkronizörüyle, `rst` bırakıldıktan sonraki kenarlar): `sync`'in
çıkışı 3. kenardan sonra hâlâ 0, 4. kenardan sonra sabitin değeri;
`sync3`'ünki 4. kenardan sonra 0, 5. kenardan sonra sabitin değeri.
Sabiti hemen isteyen tasarım onu doğrudan yazar (`y = K`).

## Sınırlar

- Bir adın iki dosyada tanımlanması E1003 olarak kalır (ADR-0042 §4);
  takma ad bunu aşmaz.
- Test bloğunda gerçek adı taşıyan bir test yereli varsa aynı testte takma
  adlı sabit bağlanmaz ve E8506 verir: test dili değişkeni metniyle arar,
  bağlamak yerelin değerini sessizce okuturdu.
- Struct sabitiyle aynı adlı, tipi struct olmayan bir port ya da modül
  `let`'i, tipi sorulduğunda sabitin struct'ı sayılır
  (`StructTypes::struct_of_expr`). Takma adla ilgisizdir, bu karardan önce
  de vardı ve ayrı bir issue'nun konusudur.
- Editörün `T::` tamamlaması enum'u metinle arar ve takma adda öneri
  vermez; derleme sonucunu etkilemez.

## Doğrulama

- `import_alias_tests.rs`: sınanan her biçimde takma adlı ve gerçek adlı
  yazım aynı SV, SVA, SDC ve XDC'yi verir; gerçek adı taşıyan yerel
  yakalamaz; takma adı taşıyan yerel gölgeler; köprü adları kısıtlardaki
  hücrelerle eşleşir; iç adlar (#154) çıktıya ve tanılara sızmaz.
- Elle koşulan matris (öğe türü × kullanım ifadesi × kullanım yeri × aynı
  gerçek adı taşıyan yerel), takma adlı yazım ile yerelin adı farklı,
  gerçek adlı yazımın SV, SVA, SDC ve XDC'si: 2187 birleşimin 1710'u ve
  genişletilmiş 3591 birleşimin 1569'u derlenir, hepsi aynıdır. Kalanı
  gerçek adla da derlenmez; bu girdilerin çıktısı karşılaştırılamaz.
- `tests/real_bugs/` 161, 718 ve 722: elle hesaplanmış değerler,
  Verilator'da `volt test` ile.
- Derlem (depodaki 1186 `.volt` dosyası; `volt check --format json` ve
  `volt build --emit=sva,sdc,xdc,rust,c,regmap`): önceki derleyiciden
  ayrılan dört dosya bu kararın kendi girdileridir.
- ADR-0113'e göre yeni bir seeded-bug türü gerekmez: değişiklik bir
  güvenlik denetimi ya da tanı kodu eklemez.
