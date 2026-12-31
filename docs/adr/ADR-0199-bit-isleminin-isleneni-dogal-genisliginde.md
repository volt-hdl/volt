# ADR-0199: `& | ^` İşleminin İşleneni Doğal Genişliğinde Girer — v0.2.0 Kuralı ve Geçiş Uyarısı W2019 (#818)

> Statü: Önerildi — seçenek (a) bakımcının kararı (2026-12-31), metin onay bekliyor; uyarı v0.1.28'de, kural v0.2.0'da
> İlgili: ADR-0188 (K1: esnek işlenen işlemden önce kesilmez; bu ADR aynı kuralı `& | ^`'ye uygular), ADR-0198 (seçimin aynı kuralı ve W2018), ADR-0116 (W2016: aritmetiğin kesilen işleneni, aynı yapı), ADR-0145 (Trit çarpımının genişliği), ADR-0119 (İ3: geçiş uyarısı), ADR-0100 (son hane), ADR-0025 (esnek aralık), ADR-0200 (büyüyen toplamın W2016'sı; iç içe uyarıların ilişkisi)
> Issue: #818
> Tarih: 2026-12-31
> Etkilenen: uyarı için `crates/volt-hir/src/typeck/` (`bitwise_cut.rs`, `arm_cut.rs`, `literal_tree.rs`), `crates/volt-diagnostics` (W2019); kural için ayrıca `crates/volt-sv-emit`, `crates/volt-difftest`, type-inference.md §3.3 (spec yaması bakımcının)

## Sorun

`&`, `|` ve `^` iki işlenenin aralıklarının kesişiminde yapılır
(type-inference.md §3.3). Doğal genişliği kesişimin üst ucundan büyük
işlenen işlemden önce o genişliğe kesilir; hedefin genişliği bunu
değiştirmez. Ölçüm: yayımlanmış 0.1.27'nin davranışı, Verilator 5.054;
`a, b, c : u8`, `s, r : i8`, `t : Trit`. Birinci grupta a = b = 16, c = 3
(a * b = 256); ikincide a = 255, b = 200, c = 3 (a + b = 455); üçüncüde
s = 100, r = -20, t = 1 (s * r = -2000).

| Biçim | Bugün | Doğal genişlikte |
|---|---|---|
| `y : u16 = (a * b) \| c`, `(a * b) ^ c` | **3** | 259 |
| `y : u16 = ((a * b) \| c) + c` | **6** | 262 |
| `y : u16 = ((a * b) \| c) / c` | **1** | 86 |
| `y : u16 = ((a * b) \| c) as u16` | **3** | 259 |
| `y : u16 = ~((a * b) \| c)` | **252** | 65276 |
| `let v = (a * b) \| c`, sonra `v as u16` | **3** | 259 |
| `((a * b) \| c) == c` | **doğru** | E2031 |
| `y : u9 = (a + b) \| c` | **199** | 455 |
| `y : u8 = ((a + b) \| c) >> 1` | **99** | 227 |
| `y : i16 = (s * r) & r` | **32** | -2016 |
| `y : i16 = (t * (s * r)) & r` | -2016 | -2016 |
| `y : u8 = (a * b) \| c` | 3 | 3 |

Kesilen satırların hiçbirinde tanı yoktur. Son iki satırdan üstteki,
kuralın harfine göre 32'dir: üretici Trit çarpımının bölgesini çarpımın
genişliğinde hesaplar. İşaretsiz `&` değeri hiç değiştirmez, çünkü dar
işlenenin üst bitleri sıfırdır.

## Seçenekler

- **(a)** İşlenen doğal genişliğinde girer; ADR-0188 K1'in aritmetik kuralı
  `& | ^` için de geçerli olur. Bedel: tipsiz `let`'in teli ve kimi
  işlemler genişler, kimi karşılaştırma ve `as bits<N>` hata olur.
- **(b)** Kesme kuralın parçası kalır, bir uyarı kalıcı olur. `(a * b) + c`
  taşmayı korurken `(a * b) | c` korumaz; üretici Trit çarpımlı satırda
  bugünkünden başka bir değer yazar.

## Karar

**(a).** (bakımcı, 2026-12-31)

1. **Kural (v0.2.0).** İşlenenlerin aralıkları kesişmelidir; kesişmezse
   bugünkü gibi E2001. `l` kesişimin alt ucu, `W` işlenenlerin doğal
   genişliğinin büyüğüdür; sonucun aralığı `[l, W]`'dir. Dar işlenen kendi
   işaretiyle `W` bite genişletilir, hiçbir işlenen kesilmez. İç içe işlem
   ve seçim (ADR-0198) kendi aralığıyla girer.
2. **Trit çarpımının tipi.** `t * x`'in tipi `x`'in tipidir; `x` esnekse
   aralığı da `x`'in aralığıdır. `s, r : i8` iken `t * (s * r)` `i8..i16`
   aralığındadır ve doğal genişliği 16'dır: `let v = t * (s * r)` bugün de
   `i16`'dır. Çarpım `& | ^`'ye 16 bitle girer, `x` ne kadar girerse o
   kadar.
3. **Değişmeyenler.**
   - Hedef: `y : u8 = (a * b) | c` geçerlidir (`l` = 8) ve 3 verir.
   - Literal öteki işlenenin tipine uyarlanır: `(a * b) & 0xFF`.
   - Aynı doğal genişlikteki iki işlenen: `(a * b) ^ (b * c)`.
   - Kesişmeyen iki tip: `u8` ile `u9` E2001 kalır.
   - Kaydırmalar, `~` ve karşılaştırmanın kendi kuralı.
4. **Sonuç: yeni hatalar.** Sonucun doğal genişliği büyüdüğü için, bugün
   kabul edilen kimi biçim v0.2.0'da görünür bir hata alır:
   - E2031: dar bir sinyalle karşılaştırma, `((a * b) | c) == c`.
   - E2009: `((a * b) | c) as bits<8>`.
   - E2001: işlemi hedefe yazılması kabul ettiriyorsa ve geniş işlenen
     hedefe sığmıyorsa, `y : i9 = r - ((-s) & (s * r))`.
5. **Geçiş uyarısı W2019 (v0.1.28).** Bugün kesilen bir işlenen v0.2.0'da
   değeri ya da kabulü değiştirebilecekse, o işlenenin yerinde uyarı.
   Uyarı reddetmez; girdi, tip ve yazılan SV değişmez.
   - Çıkar: geniş hedef (`u16`'ya `(a * b) | c`); geniş `as`; tipsiz `let`
     (sonradan nasıl okunduğuna bakılmaz); sonucun bütün bitini okuyan
     bağlam (`/`, `%`, `>>`, karşılaştırma, kaydırma miktarı, indeks);
     genişliğin kendisini okuyan bağlam (işaretsiz `-` ve `~`,
     `as bits<N>`); Karar 4'ün biçimleri. `if` ya da `match` kolunun
     içinde de aynıdır.
   - Çıkmaz: yalnız kesilmeyen alt bitler okunuyorsa (`u8` hedef, `as u8`,
     `& 15`); bugünkü SV zaten doğal genişlikteki değeri veriyorsa
     (tablonun Trit çarpımlı satırı); sonucun değeri hesaplandığı genişliğe
     sığıyorsa ve okuyanın ne değeri ne de kabulü genişliğe bağlıysa.
     İşaretsiz `&` bu son kuralla, genişliği okunmadıkça uyarı almaz.
   - Sınıflandırılmamış bir bağlamda uyarı çıkar: yersiz uyarı bir ileti,
     eksik uyarı habersiz değişen donanımdır.
   - Trit çarpımının geniş bölgesini, işlemin tipiyle aynı genişlikteki bir
     `as` bugün kesmez (`(r ^ (t * (s * r))) as i8`, 8 bitten geniş
     hedefte). v0.2.0'da keser; uyarı çıkar.
   - Generic `S : Trit` ile kurulan ağaç (`S + 1`, i3) literal değildir
     (#626): işlem Trit sinyalli eşiyle aynı uyarıyı alır.
6. **Öteki uyarılarla ilişki.** İşlem başına bir işlenen gösterilir: doğal
   genişliği büyük olan; eşitse bugün de kesilen, o da eşitse soldaki. W2015
   ve W2016 aritmetiğin işleneninde, W2018 seçimin kolunda, W2019 `& | ^`
   işleneninde durur. Bir ifadenin tek ebeveyni vardır: iki uyarı aynı yerde
   çıkamaz, birini ötekine yeğleyen bir kural gerekmez. İç içe iki ayrı
   kesme iki uyarı alır ve ikisi de kalır, çünkü biri giderilince öteki
   kesme sürer.
7. **İleti.**

   ```
   warning[W2019]: this operand of '|' is cut to 8 bits before the operation (its natural width is 16); from v0.2.0 it keeps its natural width (#818)
     = help: put this operand in a 'let' with an explicit width: 'let v : u16 = …' with 'as u16' on the other operand gives the v0.2.0 value now, 'let v : u8 = …' keeps today's value
   ```

   Yardım W2016'nınkinden farklıdır. Orada sonucu geniş bir `let`'e almak
   yeter; burada yetmez, `o : u16 = (a * b) | c` de keser. Ölçülmüş iki yol
   (a = b = 16, c = 3): `let v : u16 = a * b`, sonra `v | (c as u16)` 259;
   `let v : u8 = a * b`, sonra `v | c` 3.
   - İkinci yol, işlenenin bugünkü genişliği kesin bilinmiyorsa söylenmez:
     bölgesinde Trit çarpımı varsa, işlem ortak genişlikten geniş
     hesaplanıyorsa ya da işlenenin içinde ayrıca kesilen bir toplam varsa.
   - İşlem bağlam yüzünden ortak genişlikten geniş hesaplanıyorsa işlenen
     bugün kesilmiyordur; ileti değişeni, işlemin genişliğini söyler:
     "this '&' is 9 bits wide, the width that its operands share, and this
     operand is 16 bits wide; from v0.2.0 the '&' is as wide as its widest
     operand (#818)".
   - Genişlik 64'ü aşıyorsa W2016'daki gibi kaçınma yolu olmadığı yazar.
   - Makine önerisi yoktur: yeni bir ad ister (ADR-0116 Karar 5).
8. **Sıra şartı.** W2019 0.2 sınırından önce bir 0.1.x sürümünde
   yayımlanmazsa kural v0.3.0'a kayar (ADR-0119 İ3).
9. **#818 bugün düzeltilmez.** 0.1.x'te değer değişmez; kitabın bilinen
   hatalar listesinde geçici çözümüyle durur.

## İlke denetimi

- **İ2 (çıkarım):** sonucun tipinin üst ucu değişir, çıkarım tek cevaplı
  kalır.
- **İ3 (anlam değişikliği):** (1) Yanlış okuma: `(a * b) + c` ile
  `(a * b) | c` bugün iki ayrı kurala uyar, geniş hedefe yazan bitlerin
  yittiğini görmez (#818); derlemde beş eski dosya uyarı aldı, beşi de
  test dosyasıdır. (2) Güvenli yön: kesme kalkar. (3) Maliyet görünür: iletide
  iki genişlik de yazar, v0.2.0'ın sürüm notu tellerin genişlediğini
  söyler. (4) Geçiş uyarısı: Karar 5.
- **İ1, İ4:** uygulanmaz.

## Uygulama

1. **v0.1.28:** W2019, iki dilde kısa açıklama ve `volt explain`; testler;
   kitabın bilinen hatalarındaki #818 satırı; CHANGELOG'da "**Davranış
   değişikliği.**" (uyarıları hata sayan derlemeler düşebilir). Kesmenin
   kaydı `bitwise_cut.rs`'tedir; değer aralığı W2016'nın (`arith_cut.rs`),
   okunan genişlik W2018'in (`arm_cut.rs`) hesabıdır.
2. **v0.2.0:** kural, ADR-0188 K1 ve ADR-0198 ile aynı PR'da ya da hemen
   ardından. W2019 kalkar, #818 kapanır, fark testinin modeli yeni kuralı
   uygular, spec yaması §3.3'e Karar 1 ve 2'yi yazar.

## Doğrulama (v0.1.28)

- Karar 5'in her maddesi için uyarının çıktığı ve çıkmadığı test; tablonun
  ve yardımdaki iki yolun değerleri Verilator'da.
- Tarama: işlem, işlenen, bağlam, okuyan, genişlik ve işaret bileşimleri
  (`bitwise_cut_scan_tests`). v0.2.0'ın değeri ve kabulü derleyiciden
  bağımsız hesaplanır, bugünkü değer Verilator'dan okunur: `& | ^` yüzünden
  değişip uyarı almayan biçim 0 olmalı; uyarı alan ve değişmeyenler sınıf
  sınıf sayılır.
- Derlemde (examples, templates, kitap, tests) W2019'un çıktığı yerler
  listelenir; örneklerde, şablonlarda ve kitapta çıkmaz.
- main ile karşılaştırma: yazılan SV ve kabul aynı, tanı farkı W2019.
