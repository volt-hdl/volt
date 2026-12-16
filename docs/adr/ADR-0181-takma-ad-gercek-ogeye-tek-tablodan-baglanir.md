# ADR-0181: Takma Ad Gerçek Öğeye Tek Tablodan Bağlanır — Çözücüden Sonraki Geçitler `as` Adını Görmez

> Statü: Önerildi
> İlgili: ADR-0042 (§3: `as` yerel adı değiştirir, öğe aynıdır; "Ad eşleyen geçitler" ekindeki "takma ad … #161" satırları kapanır), ADR-0066 (otomatik kontrat adı kopyalar; bağlama kopyaya geçer), ADR-0081 (Karar 12.1: üreticinin kök kapsamlı yolları; takma adla bağlanmış yol da onlardandır), ADR-0137 (anlamsal karar ad çözümlemeden gelir: değer, fn ve saat alanı adları çözücünün sonucuyla bağlanır)
> Issue: #161
> Tarih: 2026-12-16
> Etkilenen: `crates/volt-ast/src/visibility.rs` (`AliasTable` YENİ, `RootFilter`), `crates/volt-ast/src/lib.rs` (`SourceFile::import_aliases`), `crates/volt-ast/src/struct_signals.rs`, `crates/volt-syntax/src/parser/import_alias.rs` (YENİ), `crates/volt-syntax/src/parser/auto_contract/`, `crates/volt-syntax/src/unit.rs`, `crates/volt-hir/src/import_alias.rs` (YENİ), `crates/volt-hir/src/unit_load.rs`, `crates/volt-hir/src/resolve/` (`lookup_name`), `crates/volt-sv-emit/src/` (`scope.rs`, `inline/`, `structs/value.rs`), `crates/volt-driver/tests/import_alias_tests.rs` (YENİ), `tests/real_bugs/161_import_alias/` (YENİ), `book/src/limitations.md` (#161 kalktı), `CHANGELOG.md`
> DOKUNULMADI: tanı kodları ve ileti biçimleri; `as` sözdizimi; takma ad kullanmayan her girdinin çıktısı; `docs/spec/`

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
   desendeki sabit), generic argümandaki çıplak ad ve `@Alan`. Bunlar bir
   yereli ya da saat portunu da adlandırabilir; hangisi olduğunu çözücü
   söyler.
5. **Gölgeleme yazılan adladır** (§6). Çözücü bağlı adı yerel kapsamlarda
   yazıldığı hâliyle, kökte gerçek adıyla arar (`lookup_name`).
6. **Yakalanma yoktur.** Bağlanmış yol kök öğeyi adlandırır; gerçek adı
   taşıyan bir port, `let`, döngü değişkeni ya da fn parametresi onu
   yakalamaz. `y = X ^ J`'de (`X` port, `J` sabit `X`) iki ad ayrı
   kalır.
7. **Tanılar var olan düzeni korur.** Öğeyi tanımından anlatan ileti
   gerçek adı, kullanıcının yazdığı yolu alıntılayan ileti ve yazılacak
   kaynağı veren öneri yazılan adı gösterir (`SourceFile::written_name`).

## Davranış

Takma adla yazılan tasarım, gerçek adla yazılanın tanılarını ve SV'sini
verir. Yeni tanı kodu yoktur. Önce çıkış 0 veren bir tasarım artık
reddedilebilir: gerçek adla reddedilen kullanım takma adla da reddedilir
(ör. standart kütüphane adı taşıyan modülün takma adla örneklenmesi,
E1016). Sessiz yanlış düzeltmesidir, son haneye girer (ADR-0100).

## Sınırlar

- Bir adın iki dosyada tanımlanması E1003 olarak kalır (ADR-0042 §4);
  takma ad bunu aşmaz.
- Test bloğunda gerçek adı taşıyan bir test yereli varsa aynı testte takma
  adlı sabit bağlanmaz ve E8506 verir: test dili değişkeni metniyle arar,
  bağlamak yerelin değerini sessizce okuturdu.
- Editörün `T::` tamamlaması enum'u metinle arar ve takma adda öneri
  vermez; derleme sonucunu etkilemez.

## Doğrulama

- `import_alias_tests.rs`: her konumda takma adlı ve gerçek adlı yazım aynı
  SV'yi ve SVA'yı verir; gerçek adı taşıyan yerel yakalamaz; takma adı
  taşıyan yerel gölgeler.
- `tests/real_bugs/161_import_alias/`: elle hesaplanmış değerler,
  Verilator'da `volt test` ile.
- ADR-0113'e göre yeni bir seeded-bug türü gerekmez: değişiklik bir
  güvenlik denetimi ya da tanı kodu eklemez.
