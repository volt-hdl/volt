# ADR-0182: Sabit Tablosu Blok İçi `for`'un Her Yinelemesindeki Değeri Taşır — Anahtar İfade ve Yineleme Zinciri, Zinciri Tek Yardımcı Kurar

> Statü: Önerildi
> İlgili: ADR-0171 (§5'in bilinen boşluğu ve §6'nın katı ölçütünün "bilinen boşluk = 0" maddesi; tablo yineleme başına değeri taşır), ADR-0172 (Sınırlar'ın "Sabit tablosu yineleme başına değer taşımaz" maddesini kapatır; §7'nin düz tablosunun anahtarı değişmez, yineleme başına değer ayrı bir zincirli kayıttır)
> Issue: #644
> Tarih: 2026-12-19 (bakımcının E3 kararı 2026-12-19: anahtar ifade ve yineleme zinciri; zinciri volt-ast'te tek bir yardımcı kurar. Bakımcı kararı 2026-12-19, #736: bütçe sınırındaki bellek ve süre artışı aynı PR'da giderilir, hedef `main`'in en çok 1,5 katı; §4)
> Etkilenen: `crates/volt-ast/src/checked.rs` (YENİ: `LoopChain`, `LoopChain::reads`, `LoopChain::of`, `LoopConsts`, `CheckedTypes::set_loop_consts`, `const_value_in`), `crates/volt-hir/src/consteval.rs` (döngü yığını sıralı ve bildirim konumlu; `loop_chain`, `note_loop_value`, `take_loop_values`), `crates/volt-hir/src/typeck/{mod,checked,literal_fold,block_for}.rs` (`TypeckResult::loop_consts`), `crates/volt-sv-emit/src/{const_shadow,expr,generate,scope}.rs` ve `structs/mod.rs` (yalnız `const-shadow` özelliğinde: okumanın zinciri), `crates/volt-driver/tests/const_shadow_tests.rs` (bilinen boşluk katı), `crates/volt-ast/tests/loop_chain_tests.rs` (YENİ), `crates/volt-hir/tests/const_table_loop_tests.rs` (YENİ)
> DOKUNULMADI: üretilen SV, SVA, SDC, XDC, Rust, C ve register haritası; tanılar ve metinleri; `CheckedTypes::const_value`'nun anahtarı; üretim yolu tablodan okumaz; `docs/spec/`; kitap

## Sorun

`comb` ve `on` içindeki `for`'un gövdesini tip denetimi her yineleme
değeriyle denetler (ADR-0172), ama sabit değer tablosu
(`CheckedTypes::const_value`, ADR-0171) bir düğüme tek değer taşır:
anahtarı ifadenin indeksi ve konumudur. Döngü değişkenini okuyan ifadenin
değeri yinelemeden yinelemeye değişir; tabloya yazılmıyordu (ADR-0172 §7).
Sabit gölgesi bu okumaları "bilinen boşluk" sayıyordu: `main` 7a2fbed2'de
297 okuma, 11 dosya (`tests/ui/pass/652` 120, `examples/fir_filter.volt`
87, `tests/ui/pass/6311` 22, `51_const_array` 21, `52_generic_instantiation`
12, `examples/hybrid_accel/hybrid_top.volt` 18, `6312` 6, `6313` 6,
`137_literal_arith_folded` 3, `115_fn_on_block` 2). ADR-0171 §6'nın katı
ölçütü bu sayının 0 olmasını ister; değerin tabloya nasıl yazılacağını
ikinci PR'a bırakır.

## Karar

### 1. Anahtar: ifade ve yineleme zinciri

Döngü değişkeni okuyan ifadenin değeri (ifade, yineleme zinciri)
anahtarıyla yazılır. Yineleme zinciri, tanının yineleme etiketindeki
(ADR-0172 §4) zincirdir: dıştan içe (değişken, değer) çiftleri. Değişken
adıyla değil bildirildiği konumla (`ForStmt::var`'ın aralığı) kimliklenir:
ad iki tarafta ayrı biçimde normalize edilir (tip denetimi kaynak adını,
üretici yazılan adı kullanır) ve aynı adı taşıyan iç döngü değişkeni
dıştakini gölgeleyebilir; bildirim konumu bir değişkeni tek anlamlı
adlandırır.

Düz tablo (`const_value`) değişmez; yineleme başına değer ayrı bir
tablodadır (`LoopConsts`, §4). Okuma
`const_value_in(ifade, konum, zincir)`'dir: zincirli kayıt varsa o, yoksa
düz tablonun değeri. Düz tabloya yalnız döngü değişkeni okumadan
değerlendirilen değer girer; o değer her yinelemede aynıdır.

### 2. Zinciri tek bir yardımcı kurar ve normalize eder

`volt_ast::checked::LoopChain::of(okunanlar, açık döngüler)` zinciri
kuran ve normalize eden tek yerdir. Tip denetimi tabloya yazarken,
üreticinin gölgesi okurken onu çağırır. İfadenin okuduğu değişkenleri
`LoopChain::reads(ast, ifade, okur)` alt ağaçtan bulur; iki taraf da
yalnız kendi ad çözümünü verir (`okur`: bir yolun okuduğu döngü
değişkeninin bildirimi; tip denetiminde çözüm tablosu, üreticide kapsam
zinciri). Okunanlar ifadenin alt ağacıyla sabittir: tip denetimi onları
ifade başına bir kez arar, her yinelemede yalnız `of` çalışır (#736).

Normalize kuralı: zincir, açık döngülerden ifadenin alt ağacının
okuduklarıdır, açık döngülerin sırasıyla (dıştan içe).

- Okunmayan değişken zincire girmez: ifadenin değeri ona bağlı değildir
  (const-eval.md §3: değerlendirme alt ifadelerdendir; §8: değişken o
  yinelemede bir literaldir). `for i { for j { a[i * 2] } }`'de `i * 2`'nin
  zinciri yalnız `i`'dir; `j`'nin turları aynı kaydı okur.
- Sıra okuma sırası değil iç içe geçme sırasıdır: `k + i`'nin zinciri
  (i, k)'dir.
- Gölgeleme: iç `i` ile dış `i` iki ayrı bildirimdir; bir ifade lexik
  olarak bunlardan birini okur, zinciri onu taşır.
- Hiçbir açık değişkeni okumayan ifadenin zinciri boştur: düz tablo.

### 3. Tip denetimi her yinelemenin değerini yazar

`ConstEvaluator`'ın döngü yığını sıralıdır ve değişkenin bildirim
konumunu taşır (`bind_loop_var`). Değerlendirme bağlı bir döngü
değişkenini okuduğunda değer önbelleğe ve düz tabloya girmez (ADR-0172),
o yinelemenin zinciriyle yazılır (`note_loop_value`). Literal aritmetiği
(`literal_fold`: check kipindeki `i + 1`, `as`'ın kaynağındaki `i * 3`)
değerini o yinelemenin ortamıyla hesaplar ve aynı yoldan yazar;
değerlendiricinin aynı yinelemedeki değeri onun yerine geçer, literalin
değeri var olan kaydı değiştirmez (düz tablodaki sıra). Değerlendirme
hata verdiyse ya da değer skaler değilse kayıt değersizdir: okuma düz
tabloya düşer. Gövdesi bir kez,
değişkeni değersiz denetlenen döngünün (boş, sınırı sabit olmayan ya da
E2027 alan) ifadesi yazılmaz. Tablo hesap yapmaz: değerler tip denetiminin
değerlendirmesinden gelir (ADR-0171).

### 4. Tablonun büyüklüğü ve kaydın biçimi

Bir ifadenin kayıt sayısı okuduğu döngülerin yineleme bileşimidir; iç
içe kümenin bileşim sayısı en çok 65 535'tir (ADR-0174), tek döngü en çok
4096. Tip denetimi gövdeyi zaten bu kadar kez denetler. Ayrı bir kesme
sınırı konmaz: kesme tablonun sessizce eksik kalması olurdu. Bu yüzden
kaydın maliyeti bileşimle çarpılır; kayıt sıkıdır (#736):

- Bir ifadenin aynı değişkenleri taşıyan zincirleri bir gruptadır;
  değişkenler (bildirim konumları) grupta bir kez durur. Kayıt yalnız
  zincirin değerleri, değerin türü (bir bayt) ve sayısıdır.
- Değerler hepsi `i64`'e sığdıkça dar dizide, sığmayan ilk değerle geniş
  (`i128`) dizidedir. Kayıtlar yazılış sırasıyla durur; zincir değerlerine
  göre sıralı bir indeks (`u32`) ikili aramayı verir.
- Tablonun tek kopyası vardır: tip denetimi yazar, `TypeckResult` ve
  `CheckedTypes` onu paylaşır (`Arc<LoopConsts>`), `checked_types`
  kopyalamaz.

Bütçe sınırında iki değişkenli bir kaydın maliyeti 29 bayttır (Ölçüm).

### 5. Gölgenin bilinen boşluğu katıdır

Gölge her okumayı okumanın zinciriyle arar; bilinen boşluk (üretici
değer veriyor, tablo o yinelemede vermiyor) sınırsızdır ve tek bir okuma
testi düşürür, (b1) gibi.

## Ölçüm

2026-12-19, `main` 7a2fbed2 ve bu dal, Windows, release ikilileri.

- **Sabit gölgesi** (642 dosya, kitabın 27 bloğu, 493 birim): bilinen
  boşluk 297 → 0; uyuşan 3 697 → 3 994; (a) 0, (b1) 0, (b2) 143, (c) 2,
  kökü olmayan kopya 462 değişmedi; karşılaştırma 7 540 → 7 540.
  Okuma yerine göre 297: `emit_plain_text` 63, `fold_const_path`'in döngü
  kolu 52, `is_selectable_base` 50, `index_width_mismatch` 49,
  `sized_index` 46, `try_emit_const_array_index` 16, `own_width` 12,
  `fold_literal_arith` 5, `width_dependent` 4.
- **Derlem dışı biçimler** (`LOOP_FORMS`, `main`'de bilinen boşluk /
  karşılaştırma): iç içe iki `for` 14/23, üç `for` 16/26, sınırı `const`
  olan `for` (`0..N`, `0..(N - i)`) 12/21, gölgelenen ad 3/14, döngüye
  bağlı olmayan ifade 0/7, farklı yinelemelerde aynı değer
  (`a[i / 4 + 2]`) 1/7; dalda hepsi uyuşan ya da iki tarafta değersiz.
- **Çıktı**: 1 116 girdi (`tests/fixtures`, `tests/ui/{pass,fail,multifile}`,
  `tests/real_bugs`, `examples`, `templates`, `demo`, kitabın `volt`
  blokları); `volt check --format json` ve `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap` çıkış kodu, stdout, stderr ve 1 465
  üretilen dosya bayt bayt aynı (süre alanları dışında).
- **Süre ve bellek, derlem** (sıkı kayıt): `check` toplamı 14,84 s →
  14,49 s, `build` 15,79 s → 15,64 s; tepe bellek `check` 13,7 → 13,7 MiB,
  `build` 15,6 → 15,5 MiB (en büyüğü iki tarafta `tests/ui/pass/6432`,
  bütçenin tam sınırındaki küme). `volt check`, beş koşunun ortancası:
  `6431` 0,15 s ve 13,5 MiB → 0,12 s ve 13,6 MiB; `6432` 0,13 s ve
  13,9 MiB → 0,13 s ve 13,8 MiB.
- **Süre ve bellek, bütçe sınırında yapay gövde** (255 × 257 = 65 535
  bileşim, gövdede `if a[(i * k + j) % 256] { w[i] = true }` satırından
  n tane; `volt check`, beş koşunun ortancası, tepe çalışma kümesi). İlk
  sürüm kaydı `HashMap<LoopChain, değer>` olarak iki kopyada tutuyordu;
  sıkı kayıt (§4) onun yerine geçti:

  | n | `main` | ilk sürüm | sıkı kayıt | sıkı / `main` (süre, bellek) |
  |---|---|---|---|---|
  | 1 | 0,27 s, 26,2 MiB | 0,52 s, 71,9 MiB | 0,31 s, 30,0 MiB | 1,14, 1,15 |
  | 10 | 2,51 s, 193,5 MiB | 5,50 s, 624,2 MiB | 3,07 s, 231,7 MiB | 1,22, 1,20 |
  | 20 | 5,04 s, 379,4 MiB | 10,95 s, 1 238,6 MiB | 6,14 s, 454,6 MiB | 1,22, 1,20 |

  İlk sürümün sütunu ayrı bir koşudandır (aynı gün, aynı makine; `main`
  o koşuda 0,28 s, 2,60 s ve 5,02 s).

- **Bellek profili** (sayan bir global ayırıcı, `parse` → `analyze` →
  `checked_types`, n = 20, 2 642 095 kayıt): `main`'de tip denetiminin
  canlı yığını 0,1 MiB, tepesi 1,9 MiB; `volt check`'in 379 MiB'ı
  tablodan değil, `check`'in de koştuğu üreticiden gelir (açılmış gövde).
  İlk sürümde `TypeckResult::loop_consts` 650,1 MiB (kayıt başına 258
  bayt), `CheckedTypes`'ın kopyası 488,2 MiB (194 bayt) tutuyordu; tepe
  `checked_types` anında, iki kopya birlikteyken 1 141,9 MiB'tı. Sıkı
  kayıtta tablo 73,1 MiB'tır (kayıt başına 29 bayt), `checked_types` 0
  bayt ekler; tip denetiminin ayırma sayısı 73,5 milyondan 34,2 milyona
  iner (`main` 25,0 milyon).

## Doğrulama

- `crates/volt-ast/tests/loop_chain_tests.rs`: normalize kuralı (iç içe,
  sıra, iki kez okunan değişken, açık olmayan değişken, gölgeleme) ve
  tablonun zincirli okuması; sıkı kayıt: sıra dışı yazım, iki değişkenli
  anahtar, `i64`'e sığmayan değer, yerine geçen ve kalan yazım, değersiz
  kayıt, farklı değişkenli gruplar.
- `crates/volt-hir/tests/const_table_loop_tests.rs`: tip denetiminin
  değerleri spec'ten elle (iç içe iki döngünün her bileşimi, alt ifadenin
  normalize zinciri, check kipindeki literal, `as`'ın kaynağı, gölgeleme,
  bir kez denetlenen döngü, döngü değişkeni okumayan ifadenin kaydı yok).
- `crates/volt-driver/tests/const_shadow_tests.rs`: derlemde bilinen
  boşluk 0 ve katı; derlem dışı biçimler (`LOOP_FORMS`); tek bir bilinen
  boşluk okuması `verdict`'i düşürür.
- Derlem: `main` ve dalın ikilileri ayrı hedef dizinlerinde;
  `volt check --format json` ve `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap` bayt bayt aynı.

## Sınırlar

- Modül düzeyi `for`'un gövdesi `comb`/`on` taşımaz: generate `for`'un
  içinde blok içi `for` yazılamaz (E0001); bu biçim ölçülemedi.
- fn parametresinin (c) kuralı (ADR-0081) değişmez: açılmış fn gövdesinin
  döngü değişkenini argümanla okuyan kopyası fn gövdesinin kök düğümüne
  eşlenir, tip denetimi gövdeyi bir kez denetler.
- Üretim yolu tablodan okumaz; okuma yerlerinin geçişi ayrı bir PR'dır
  (ADR-0171 §6).
- Bellek: kayıt ifade ve bileşim başınadır (§4); bütçe sınırındaki yapay
  gövdede tepe bellek ve süre `main`'in en çok 1,5 katıdır (Ölçüm).
  Üretim yolu tablodan okumadığı sürece bu maliyetin kullanıcıya karşılığı
  yoktur; okuma yerlerinin geçişi (ADR-0171 §6) onu karşılığa çevirir.

## Reddedilenler

- **(ifade) → yineleme sırasıyla değer listesi** (bakımcının E3 B
  seçeneği). Üreticinin okuma sırasına bağlanır; bir okuma yerinin
  eklenmesi ya da atlanması bütün sonraki değerleri kaydırır.
- **Döngü değişkenli ifade tabloya girmez, üretici kendi açılımından
  okur** (E3 C). Tek değerlendirici kuralına (ADR-0171 §1.3) kalıcı
  istisna olurdu; bilinen boşluk kapanmazdı.
- **Zincire bütün açık döngüleri koymak** (normalize etmeden). Değeri
  okumadığı değişkene bağlı olmayan ifade her bileşim için ayrı kayıt
  alırdı; tablo bileşim sayısıyla çarpılırdı.
- **Kaydı `HashMap<LoopChain, değer>` olarak tutmak, `CheckedTypes`'a
  kopyalamak** (bu ADR'nin ilk sürümü). Bütçe sınırındaki yapay gövdede
  (n = 20) tepe bellek 1 239 MiB, süre 11,0 s'ydi (`main` 379 MiB, 5,0 s):
  zincir her kayıtta değişkenleriyle birlikte yığında, tablo iki kopyada.
- **Kaydı yalnız üreticinin okuduğu ifadeler için tutmak ya da düz tabloya
  düşen ifadeleri yazmamak** (#736'da bakımcının yedek seçenekleri). Sıkı
  kayıt hedefi bunlarsız tuttu; ilki tabloyu üreticinin bugünkü okuma
  yerlerine bağlardı.
- **Değişkeni adıyla kimliklemek** (tanı etiketindeki gibi). İki taraf
  adı ayrı normalize ediyor (`source_name`, `written_name`); gölgelemede
  ad tek başına değişkeni adlandırmaz.
