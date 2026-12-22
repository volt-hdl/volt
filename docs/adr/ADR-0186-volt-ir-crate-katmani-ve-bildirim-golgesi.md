# ADR-0186: `volt-ir` Crate'i Katmana Girer — RTL IR'nin Bildirimleri, Doğrulayıcı ve IR Gölgesi Yalnız Testte

> Statü: Önerildi
> İlgili: ADR-0005 (crate katmanları: `volt-ir` `volt-hir`'in üstüne, arka uçların yanına girer; ADR-0005'in katman maddesi değişmez), ADR-0136 (§4: kurucu kullanıcı ikilisine girmez; gölgenin üç sınıfı), ADR-0139 (§3: değer kümesi ve kodlama ayrı alanlar; kodlama katmanı taşınmaz, IR ondan doldurulur), ADR-0171 (RTL IR'nin yeri yeni crate; tasarım notunun Aşama 2'si başlar), ADR-0194 (IR doğrulayıcısı ve gölgesi fuzz'da kâhin olarak önerilir)
> Issue: #443 (IR gölgesinde bilinen (a) olarak görünür; bu PR kapatmaz)
> Tarih: 2026-12-20 (bakımcı kararları 2026-12-19, "IR: sıradaki kararlar": §10.10 A, §10.13 A)
> Etkilenen: `Cargo.toml` (workspace üyesi), `crates/volt-ir/` (YENİ: `lib.rs`, `build.rs`, `verify.rs`, `tests/build_tests.rs`, `tests/verify_tests.rs`), `crates/volt-sv-emit/Cargo.toml` (`ir-shadow` özelliği), `crates/volt-sv-emit/src/ir_shadow.rs` (YENİ, yalnız özellikte), `crates/volt-sv-emit/src/lib.rs` (özellik açıkken modül başına bir kayıt çağrısı), `crates/volt-driver/Cargo.toml` (dev-dependency), `crates/volt-driver/tests/ir_shadow_tests.rs` ve `tests/ir_shadow/mod.rs` (YENİ), `crates/volt-driver/examples/ir_check.rs` (YENİ, elle denetim), `crates/volt-driver/tests/signal_class_callers_tests.rs` (`ALLOWED_TRIT`'e iki satır)
> DOKUNULMADI: üretilen SV, SVA, SDC, XDC, Rust, C ve register haritası; tanılar ve metinleri; `volt` ikilisinin bağımlılıkları; `docs/spec/`; ADR-0005'in ve ADR-0171'in karar metni

## Sorun

ADR-0171 RTL IR'nin yeni bir crate'te duracağına karar verdi, adını ve
katmandaki yerini bıraktı. Tasarım notunun (`docs/design/rtl-ir-taslagi.md`)
Aşama 2'si o crate'i, kurucuyu, doğrulayıcıyı ve IR gölgesini ister:
kimse IR'yi okumaz, kurucu yalnız testte koşar, gölge IR'nin söylediğini
üreticinin bugün yazdığıyla karşılaştırır. ADR-0005 crate katmanlarını
yazar; yeni bir crate o katmanda bir yer alır.

## Karar

### 1. Crate ve katmandaki yeri

Crate'in adı `volt-ir`. Bağımlılıkları `volt-span`, `volt-ast` ve
`volt-hir`; geliştirme bağımlılığı `volt-syntax` (yalnız kendi testleri).
Katmandaki yeri:

```
volt-span → volt-diagnostics → volt-ast → volt-syntax → volt-hir → volt-ir
                                                         volt-hir → {sv-emit, sw-emit, sdc-emit, lower}
```

`volt-ir` hiçbir arka uca bağımlı değildir ve hiçbir derleyici crate'i ona
bağımlı değildir: bu aşamada yalnız `volt-driver`'ın
`[dev-dependencies]`'inde durur. Döngü yoktur. ADR-0005'in katman maddesi
değişmez; arka uçların `volt-ir`'e bağımlı olması tasarım notunun Aşama
3'ünde, kendi ADR'siyle gelir.

### 2. Bu adımın kapsamı: bildirimler

Tasarım notunun §6'sından yalnız `Design`, `Module`, `Signal`, `ValueSet`,
`Encoding` ve `Origin`. Kurucu yalnız bildirimleri kurar: her örneklenmiş
modülün portları (yön ve konum), `wire`, `reg` ve `let` bildirimleri.
Süreçler, ifadeler, örnekler, köprüler, reset senkronizörleri, zaman
modeli (`Domain`), `sv_name` ve açılım kökeni sonraki adımlardır; ifade
düğümleri tasarım notunun Aşama 4'üne, v0.2.0'ın ifade kararlarından
sonraya kalır.

Kurucu hesap yapmaz, okur:

| Bilgi | Kaynak |
|---|---|
| Bildirimin tipi | `ResolveResult::decl_spans` → `TypeckResult::def_types` |
| Genişlik, işaret | `TypeArena::bit_width`, `is_signed`, `width_of` (ADR-0137 §1); esnek tip doğal genişliğinde |
| Enum kodları | `TypeckResult::enum_codes` (tip denetiminin `enum_layout` sonucu) |
| Struct alanları ve yuvaları | `TypeArena::struct_fields`; `volt_ast::struct_layout::layout`, genişlik sabitleri tip denetiminin `consts` tablosundan |
| Trit kodları | `volt_ast::trit_code` (ADR-0062) |
| Genişlik sınırı | `volt_hir::MAX_WIDTH` |

IR'nin kodlaması `volt-ast`'in bugünkü kodlama katmanından doldurulur;
katman taşınmaz (tasarım notu §10.13, karar A). Dizi tipli register
paketsiz dizidir (ADR-0035), öteki her dizi ve dizinin elemanı paketlidir
(ADR-0056). Tablonun bir değer vermediği bildirim kurulmaz, nedeniyle
listelenir (tipi yok, sinyal tipi değil, düzeni yok); kurucu yerine
hesaplamaz. `DomainResult` bu adımda okunmaz.

### 3. Doğrulayıcının bu adımdaki kuralları

| Kural | Ne | Karşılığı |
|---|---|---|
| V16 (bildirim kısmı) | Bir modülde kaynak adları tekil | E1003 (`sv_name` kısmı ad geçişiyle gelir) |
| V18 | Her kodlamanın genişliği 1..=`MAX_WIDTH` | E2025 |
| D1 | Kodlama değer kümesine uyar: genişlik, yorum, düzen türü; struct ve dizi iç içe | ADR-0139 §2; `bit_width`/`is_signed`'ın ikinci denetimi |
| D2 | Struct yuvaları genişliği boşluksuz, örtüşmesiz döşer | ADR-0077 Karar 3 |
| D3 | Enum kodları ayrık, negatif değil, genişliğe sığar | ADR-0074; E2030 |
| D4 | Port konumları sinyal sırasında kesin artar (kurulamayan port boşluk bırakır) | port sırası |
| D5 | Her kimlik kendi tablosunda; ihlal varsa öteki kurallar denetlenmez | yapı kuralı |

Doğrulayıcı çıktı üretmez, yalnız reddeder. Her kural için IR'yi bilerek
bozan bir test vardır (`crates/volt-ir/tests/verify_tests.rs`) ve derlemin
her birimi temizdir. Kurallar bir güvenlik özelliğini (saat alanı, reset)
korumadığı ve kullanıcıya bir denetim eklemediği için tohumlu hata
derlemine (ADR-0113) tür eklenmez; V9–V12 kendi düğümleriyle geldiğinde
eklenir.

### 4. Yalnız testte: `ir-shadow` özelliği

Kurucu ve doğrulayıcı kullanıcı ikilisine girmez (tasarım notu §10.10,
karar A; ADR-0136 §4'ün gerekçesi). `volt-ir` `volt-driver`'ın normal
bağımlılıklarında değildir. Üreticinin kaydı `volt-sv-emit`'in
`ir-shadow` özelliğindedir; özelliği yalnız `volt-driver`'ın
dev-dependency satırı açar (genişlik ve sabit gölgeleri gibi). Özellik
kapalıyken üretilen her çıktı bayt bayt aynıdır.

Büyük yerel tasarımlarda elle denetim için tek komut, kaynaktan:

```
cargo run -p volt-driver --example ir_check -- path/to/top.volt
```

IR'yi kurar, doğrular, gölgeyi koşturur, özet yazar; ihlal, bilinmeyen
ayrışma ya da kurucunun kaçırdığı sinyal varsa 1 ile çıkar. Kullanıcıya
açık bir anahtar (ortam değişkeni ya da seçenek) yeni bir ayardır ve
#735'te bekler; 0.1.x'te yol bu komuttur.

### 5. IR gölgesi

`ir_shadow_tests` derlemin her biriminde her sinyalin IR kodlamasındaki
genişliği ve işareti üreticinin `symbols` tablosundaki `Sig` ile
karşılaştırır (struct sinyali yaprak yaprak, üreticinin yaprak adlarıyla).
Sınıflar ADR-0136 §1'inkilerdir:

- **(a) ayrışma.** Bilinen tek ayrışma #443: dizi tipli register'ın
  sembolü elemanın genişliğindedir (IR'de eleman × uzunluk). Derlemde 32
  örnek; sayı kilitlidir. Başka bir (a) yeni bir sessiz yanlış adayıdır:
  `silent-wrong` issue'su açılır, bilinen listeye o issue'yla girer
  (ADR-0171 §1.5).
- **(b) bir tarafta yok.** IR'nin kurup üreticinin bildirmediği sinyal ve
  üreticinin bildirip IR'nin kuramadığı sinyal: ikisi de 0 ve öyle kalır.
- **Üreticiye özgü adlar.** Bu adımın kapsamı dışındakiler ayrı sayılır:
  otomatik reset portu, reset senkronizörünün aşamaları, fn açılımının
  telleri. Kaynağı bunların hiçbiri olmayan bir ad ya da özgün modülde
  bildirilip IR'de olmayan bir sinyal testi düşürür.

Otomatik reset portlarının kuralı bugün üreticinin kendi alan tablosundan
(`reset_port_set`) gelir; IR'ye reset senkronizörleri adımında girer ve
gölge o adımda onları karşılaştırır.

### 6. Mutasyon kapsamı

`crates/volt-ir/src/` `examine_globs`'un içindedir (ADR-0109); dışarıda
bırakılan dosya yoktur. Kurucunun ve doğrulayıcının mutantlarını
`crates/volt-ir/tests/` ve IR gölgesi öldürür.

## Sonuçlar

- Yeni crate ve testler; üretim yolu ve kullanıcı ikilisi değişmez.
  Crate silinirse önceki hâle dönülür.
- #443 IR gölgesinde görünür; düzeltilmesi kendi PR'ındadır.
- Sonraki adımlar (süreçler, köprüler, reset senkronizörleri) bu crate'e
  eklenir; gölge köprüleri ve reset senkronizörlerini de karşılaştırır
  (tasarım notu, Aşama 2).
