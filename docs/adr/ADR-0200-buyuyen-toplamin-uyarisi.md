# ADR-0200: Sonucu Geniş İşlenenden Büyüyecek `+ - *` de W2016 Alır — Geçiş Uyarısının Kapsamı (#824)

> Statü: Önerildi — W2016'nın büyüyen toplamları göstermesi bakımcının kararı (2026-12-31), metin onay bekliyor; uyarı v0.1.28'de, kural v0.2.0'da
> İlgili: ADR-0188 (K1: v0.2.0'ın kuralı; "yeni bir uyarı gerekmez" cümlesini bu ADR düzeltir), ADR-0116 (W2016'nın bugünkü kapsamı; bu ADR ona ikinci bir kapsam ekler), ADR-0112 ve ADR-0196 (W2015; Karar 6), ADR-0198 (W2018), ADR-0199 (W2019), ADR-0145 (Trit çarpımının genişliği), ADR-0119 (İ3: geçiş uyarısı), ADR-0025 (esnek aralık)
> Issue: #824; bağlı: #266, #150
> Tarih: 2026-12-31
> Etkilenen: `crates/volt-hir/src/typeck/` (`growing_sum.rs` YENİ, `literal_tree.rs`, `arm_cut.rs`, `bitwise_cut.rs`, `arith_cut.rs`, `division_cut.rs`, `region.rs`), `crates/volt-diagnostics` (W2016'nın `volt explain` metni), `crates/volt-difftest/src/model.rs` (W2015'in işareti), `book/src/limitations.md`

## Sorun

`+ - *` sonucunun genişliği bugün iki yanın **ortak** genişliğinden büyür
(ADR-0025): `a + b` (u8) 9 bittir, `c` ile 8 bitte buluşur, `a + b + c`
yine 9 bittir. v0.2.0'da **geniş** olan yandan büyüyecek (ADR-0188 K1) ve
10 bit olacak. Dört `u8`'in toplamı 1020'ye çıkar; 9 bitlik ara toplam onu
tutmaz.

W2016 bunu göstermez: işleneni işlemin genişliğiyle karşılaştırır, 9
bitlik işlenen 9 bitlik işlemde kesilmez. Yiten, işlemin **sonucunun**
eldesidir. ADR-0188 "Uygulama" 1'in "yeni bir uyarı gerekmez" cümlesi bu
yüzden eksiktir.

Ölçüm: yayımlanmış 0.1.27'nin davranışı, Verilator 5.054; `a, b, c, d : u8`
hepsi 255, `e : i8` 127, `t : Trit` 1. Son sütun K1'e göre elle hesaplandı.

| Biçim | Bugün | v0.2.0 |
|---|---|---|
| `y : u16 = a + b + c + d`, `a + (b + (c + d))` | **508** | 1020 |
| `y : u8 = (a + b + c + d) >> 2` | **127** | 255 |
| `let v = a + b + c`, sonra `v as u16`; `(a + b + c) as u16` | **253** | 765 |
| `a + b + c > 500` | **yanlış** | doğru |
| `(a * b * c) as u24` | **767** | 16581375 |
| `y : u32 = a * b * c * d` | **195585** | 4228250625 |
| `y : i16 = e + e + e + e` | **-4** | 508 |
| `y : i16 = (e + (t * (e + e))) + e` | **-4** | 508 |
| `a + b + c == a + b` | **yanlış** | E2031 |
| `y : u16 = a + b + c` | 765 | 765 |
| `y : u16 = (a + b) + (c + d)` | 1020 | 1020 |
| `y : u8 = a + b + c + d` | 252 | 252 |

Kalın satırların hiçbirinde tanı yoktu.

## Seçenekler

- **(a)** W2016'nın kapsamı genişler: işleneni kesilen işlem gibi, sonucu
  büyüyecek işlem de gösterilir.
- **(b)** Yeni bir kod. İki kod aynı kuralın (K1) aynı günde kalkacak iki
  yüzünü ayırırdı; kullanıcının yapacağı şey aynıdır.
- **(c)** Uyarı yok, sürüm notu yeter. ADR-0119 İ3'ün dördüncü koşuluna
  aykırıdır: anlamı değişecek yer önce uyarı alır.

## Karar

**(a).** (bakımcı, 2026-12-31) Kural K1'dir ve değişmez; kod W2016 kalır.

1. **Kapsam.** Bir `+`, `-` ya da `*`'nın v0.2.0'daki doğal genişliği (K1;
   içindeki seçim ADR-0198'in, `& | ^` ADR-0199'un kuralıyla) bugünkünden
   büyükse ve fark değeri ya da kabulü değiştirebilecekse W2016. Uyarı
   reddetmez; girdi, tip ve yazılan SV değişmez.
2. **Çıkar, çıkmaz.**
   - Çıkar: sonuç daha geniş bir işlemin işleneniyse (tablonun üstteki
     satırları); geniş `as`; tipsiz `let` (sonradan nasıl okunduğuna
     bakılmaz); sonucun bütün bitini okuyan bağlam (`/`, `%`, `>>`,
     karşılaştırma, kaydırma miktarı, dizin, `match`'in sınananı); `if` ya
     da `match` kolunun ve Trit çarpımının içinde de.
   - Çıkar, kabul değişeceği için: E2031 (`a + b + c == w`, `w : u9`),
     E2009 (`(a + b + c) as bits<9>`), E2001 (`y : i10 = -(e + f + g)`).
     Bu üçünde değerin sığması uyarıyı susturmaz.
   - Çıkmaz: işlem hedefinin genişliğinde yapılıyorsa (`u16`'ya
     `a + b + c`); yalnız kesilmeyen alt bitler okunuyorsa (`u8` hedef,
     `as u8`, `& 15`); biriktirici (`acc <= acc + a * b`); sonucun değer
     aralığı bugünkü genişliğe sığıyorsa ve okuyan genişliğe bağlı değilse
     (`y * (N + 1) + N` dizini); literal öteki yana uyarlandığı için büyüme
     iki kuralda aynıysa (`a + b + 1`).
   - Geniş bir Trit çarpımının yanındaki işlem bugün tipinden dar
     yapılabilir (çarpanlarının genişliğinde; bir yanı kaydırma, `~` ya da
     `as` ise iki yanın ortak genişliğinde). Okunan bit o genişlikle
     karşılaştırılır: `(e * (t * (e + e))) as i16` uyarı alır, `as i8`'i
     almaz.
   - Sınıflandırılmamış bir bağlamda uyarı çıkar: yersiz uyarı bir ileti,
     eksik uyarı habersiz değişen donanımdır.
3. **Zincirde bir uyarı.** Uyarı, bir şey yitiren en içteki işlemde
   durur; üstündekiler onun sonucunu taşır ve susar.
   `a + b + c + d + e + f` bir uyarı alır, `(a + b + c) + (b + c + d)`
   iki: iki ayrı kayıp.
4. **İleti.** İşlenenin değil sonucun dar kaldığını söyler:

   ```
   warning[W2016]: the result of this '+' is 9 bits wide: it grows from the width that its operands share; from v0.2.0 it grows from the wider operand and is 10 bits wide (#824)
     = help: put the result of this '+' in a 'let' with an explicit width: 'let v : u10 = …' computes it at 10 bits and gives the v0.2.0 value now
   ```

   `let`'in genişliği, farkın görüldüğü en dıştaki işlemin v0.2.0'daki
   genişliğidir. O işlem uyarının kendisi değilse (`(a + b + c + d) >> 2`)
   yardım 11 bit der ve "write 'as u11' on the operands that 'v' then
   meets" ekler. Ölçülmüş yollar (dördü 255, hedef `u16`):
   `let v : u10 = a + b + c`, sonra `v + d` 1020; `let v : u11 = …`, sonra
   `v + (d as u11)` 1020; `let w : u16 = (a + b) + (c + d)` 1020. Genişlik 64'ü aşıyorsa
   kaçınma yolu olmadığı yazar. Makine önerisi yoktur: yeni bir ad ister
   (ADR-0116 Karar 5).
5. **Öteki uyarılarla ilişki.** İçinde W2015, W2016 (kesilen işlenen),
   W2018 ya da W2019 çıkan bir işlem susar: kaybın yeri zaten gösterildi.
   `(a * b) + c + d` tek uyarı alır, `a * b`'de. Bu uyarıların
   "natural width" sayısı v0.2.0'daki genişliktir: içteki kesme de kalkar
   (`(s + r) + r` için 10, 9 değil). Generic `S : Trit` ile kurulan ağaç
   (`S + 1`, i3) hiçbirinde literal sayılmaz (#626).
6. **W2015'in eksik biçimi.** Bölmenin iki yanı da literal değilse W2015
   yalnız ortak genişlikten geniş işlenene bakıyordu. `y : u8 =
   (a + b) / (c + d)`'de iki yan da 9 bittir, bölme hedefin 8 bitinde
   yapılır ve ikisi de kesilir: a = b = 255, c = 1, d = 2 için bugün 84,
   v0.2.0'da 170. ADR-0196 Karar 2'nin genişliği (saran bağlamların en
   küçüğü) bu bölmeye de uygulanır; iki işlenen de uyarı alır. İletisi ve
   önerisi değişmez.
7. **Sıra şartı.** Bu kapsam 0.2 sınırından önce bir 0.1.x sürümünde
   yayımlanmazsa K1 v0.3.0'a kayar (ADR-0119 İ3).
8. **#824 bugün düzeltilmez.** 0.1.x'te değer değişmez; kitabın bilinen
   hatalar listesinde geçici çözümüyle durur.

## İlke denetimi

- **İ3 (anlam değişikliği):** kural değişmiyor; v0.2.0'da anlamı değişecek
  yerlerin eksik kalan geçiş uyarısı veriliyor. Yeni kod yok (ADR-0100).
- **Belirsizlikte hata:** kabul edilen girdi kabul edilmeye devam eder.
- **İ1, İ2, İ4:** uygulanmaz.

## Uygulama

1. **v0.1.28:** kapsam, iki dilde `volt explain W2016`, testler, kitabın
   bilinen hatalarındaki #824 satırı, CHANGELOG'da "**Davranış
   değişikliği.**" (uyarıları hata sayan derlemeler düşebilir).
2. **v0.2.0:** K1 ile birlikte W2015 ve W2016 kalkar, #824 kapanır.

## Doğrulama (v0.1.28)

- Karar 2 ve 3'ün her maddesi için uyarının çıktığı ve çıkmadığı test;
  tablonun ve yardımdaki yolların değerleri Verilator'da.
- Tarama: `+ - * / % & | ^ << >> ~ as if match` ve Trit çarpımı, derinlik
  2-4, iki işaret, altı hedef genişliği. v0.2.0'ın değeri ve kabulü
  derleyiciden bağımsız, sınırsız tam sayıyla hesaplanır, bugünkü değer
  Verilator'dan okunur. K1, ADR-0198 ya da ADR-0199 yüzünden değişip
  uyarı almayan biçim 0 olmalı. Bugünkü değeri bugünkü kuraldan da ayrılan
  biçimler (başka bir hata) ayrı sayılır. Depoda kalan kısa hâli
  `growing_sum_scan_tests`.
- `arith_cut_property_tests`'in B okuması K1'in kuralıdır.
- Derlemde (examples, templates, kitap, tests) çıktığı yerler listelenir;
  örneklerde, şablonlarda ve kitapta çıkmaz.
- main ile karşılaştırma: yazılan SV ve kabul aynı, tanı farkı W2015,
  W2016, W2018 ve W2019'dadır.
