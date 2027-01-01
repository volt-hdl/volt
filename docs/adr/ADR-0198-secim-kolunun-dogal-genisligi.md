# ADR-0198: `if` ve `match` İfadesinin Değeri Kollarının Doğal Genişliğindedir — v0.2.0 Kuralı ve Geçiş Uyarısı W2018 (#802)

> Statü: Kabul edildi — 2026-12-29 (bakımcı kararı); uyarı v0.1.28'de, kural v0.2.0'da
> İlgili: ADR-0188 (K1: bir değer hedefine yazılana dek kesilmez; bu ADR aynı ilkeyi seçime uygular), ADR-0187 (hedefe yazılan kolun kuralı; değişmez), ADR-0119 (İ3: geçiş uyarısı), ADR-0100 (son hane), ADR-0116 (W2016: kesilen işlenenin uyarısı, aynı yapı), ADR-0083 (match ifadesi çok kollu `if`'tir), ADR-0025 (esnek aralık), ADR-0199 (aynı kural `& | ^`'nin işleneninde ve W2019), ADR-0200 (aynı geçişin büyüyen toplam uyarısı; "natural width" sayısı v0.2.0'ınki)
> Issue: #802
> Tarih: 2026-12-29
> Etkilenen: uyarı için `crates/volt-hir/src/typeck/`, `crates/volt-diagnostics` (W2018); kural için ayrıca `crates/volt-sv-emit`, `crates/volt-difftest`, type-inference.md §3.7 ve §3.9 (spec yaması bakımcının)

## Sorun

Hedef tipi olmayan (sentez kipindeki) bir `if` ya da `match` ifadesinde
kollar ortak aralıkta buluşur (type-inference.md §3.9) ve daha geniş kol o
genişliğe kesilir. Aynı işlem ifadenin dışında kesilmez. Ölçüm: yayımlanmış
0.1.27'nin davranışı, Verilator 5.054; a = 255, b = 200, c = false,
a + b = 455.

| Biçim | Bugün | Doğal genişlikte |
|---|---|---|
| `let x = a + b`, sonra `x as u16` | 455 | 455 |
| `y : u16 = if c { b } else { a + b }` | 455 | 455 |
| `(if c { b } else { a + b }) as u16`, `… + z` (z : u16) | 455 | 455 |
| `let v = if c { b } else { a + b }`, sonra `v as u16` | **199** | 455 |
| `let v = match k { 0 => b, _ => a + b }`, sonra `v as u16` | **199** | 455 |
| `let v = if c { b } else { a * b }`, sonra `v as u16` | **56** | 51000 |
| `let v = if c { a + b } else { a * b }`, sonra `v as u32` | **312** | 51000 |
| `(if c { b } else { a + b }) >> 1` | **99** | 227 |
| `(if c { b } else { a + b }) / 3`, `u8` hedefte | **66** | 151 |
| `(if c { b } else { a + b }) % 7`, `u8` hedefte | **3** | 0 |
| `(if c { b } else { d - b }) as u16`, d = 0 | **56** | 312 |

Üçüncü satır kuralın harfine göre 199'dur: üretici kolu hedefin genişliğine
iter (#802). Hiçbir satırda tanı yoktur.

## Seçenekler

- **A.** Seçimin değeri kollarının doğal genişliğindedir. ADR-0188 K1'in
  ilkesi seçimde de geçerli olur; #802'nin iki yazımı aynı değeri verir.
  Bedel: tipsiz `let`'in teli ve seçici genişleyebilir.
- **B.** Kesme kuralın parçası kalır, üretici üçüncü satırda 199 yazar.
  Bir değer `if` içine girince bit kaybeder; K1 ile çelişen tek yer olur.

## Karar

**A.** (bakımcı, 2026-12-29)

1. **Kural (v0.2.0).** Sentez kipinde kolların aralıkları kesişmelidir;
   kesişmezse bugünkü gibi E2003. `l` kesişimin alt ucu, `W` kolların doğal
   genişliğinin büyüğüdür; seçimin aralığı `[l, W]`'dir. Dar kol kendi
   işaretiyle `W` bite genişletilir, hiçbir kol kesilmez. `if` ve `match`
   aynı kuraldadır; iç içe seçim kendi aralığıyla girer.
2. **Değişmeyenler.** Hedefe yazılan kol hedefe itilir (ADR-0041, ADR-0187):
   `y : u8 = if c { b } else { a + b }` geçerlidir ve 199 verir. Somut iki
   tipin farklı genişliği (`u8` ile `u9`) E2003 kalır. Literal kol öteki
   kola uyarlanır.
3. **Sonuç: yeni E2031.** Seçimin doğal genişliği büyüdüğü için dar bir
   sinyalle karşılaştırması (`(if c { b } else { a + b }) == a`), bugün
   `a + b == a`'da olduğu gibi, v0.2.0'da E2031 alır. Bu görünür bir
   hatadır. Aynı nedenle `(if c { b } else { a + b }) as bits<8>`, bugün
   `(a + b) as bits<8>`'de olduğu gibi, v0.2.0'da E2009 alır.
4. **Geçiş uyarısı W2018 (v0.1.28).** Bugün kesilen bir kolun değeri
   v0.2.0'da değişebilecekse, o kolun yerinde uyarı. Uyarı reddetmez,
   yazılan SV değişmez.
   - Çıkar: tipsiz `let` (W2016 gibi, sonradan nasıl okunduğuna bakılmaz);
     seçimin bütün bitini okuyan bağlam: `/`, `%`, `>>`, karşılaştırma,
     kaydırma miktarı, indeks, `match`'in sınananı, `~`; üreticinin kolu
     yalıttığı `as` ve geniş işlem (`d - b` satırı); v0.2.0'da E2031
     alacak karşılaştırma.
   - Çıkmaz: seçim somut bir hedefe yazılıyorsa; bugünkü SV zaten doğal
     genişlikteki değeri veriyorsa (tablonun üçüncü satırı); yalnız
     kesilmeyen alt bitler okunuyorsa; kolun değer aralığı ortak genişliğe
     sığıyorsa ve okuyan bağlamın ne değeri ne de kabulü seçimin genişliğine
     bağlıysa (bağlı olanlara örnek: işaretsiz `-`, işaretsiz `~`, tipsiz
     `let`, v0.2.0'da E2031 alacak karşılaştırma, `as bits<N>`).
   - Sınıflandırılmamış bir bağlamda uyarı çıkar: yersiz uyarı bir ileti,
     eksik uyarı habersiz değişen donanımdır.
5. **İleti.**

   ```
   warning[W2018]: this arm is cut to 8 bits, the width that the arms share (its natural width is 9); from v0.2.0 it keeps its natural width (#802)
     = help: put the 'if' in a 'let' with an explicit width: 'let v : u9 = …' gives the v0.2.0 value now, 'let v : u8 = …' keeps today's value
   ```

   `match` için "the 'match'". Yardımdaki iki genişlik ölçülmüş yollardır:
   u9 ile 455, u8 ile 199. Genişlik 64'ü aşıyorsa yardım W2016'nınki gibi
   kaçınma yolu olmadığını söyler. Makine önerisi yoktur (yeni ad ister,
   ADR-0116 Karar 5).
6. **Sıra şartı.** W2018 0.2 sınırından önce bir 0.1.x sürümünde
   yayımlanmazsa kural v0.3.0'a kayar (ADR-0119 İ3, ADR-0184).
7. **#802 bugün düzeltilmez.** Üçüncü satırın bugünkü değeri (455)
   v0.2.0'ın da değeridir; 199'a çevirmek değeri iki kez değiştirir. Kitabın
   bilinen hatalar listesinde kalır.

## İlke denetimi

- **İ2 (çıkarım):** seçimin tipinin üst ucu değişir, çıkarım tek cevaplı
  kalır.
- **İ3 (anlam değişikliği):** (1) yanlış okuma: aynı toplam `if` dışında
  kesilmez, derleyicinin kendisi de iki biçimde iki değer yazar (#802);
  yaygınlığı ölçülmedi, uyarının derlemdeki sayısı bunu gösterecek. (2)
  Güvenli yön: kesme kalkar. (3) Maliyet görünür: iletide iki genişlik de
  yazar, v0.2.0'ın sürüm notu tellerin genişlediğini söyler. (4) Geçiş
  uyarısı: Karar 4.
- **İ1, İ4:** uygulanmaz.

## Uygulama

1. **v0.1.28:** W2018, iki dilde kısa açıklama ve `volt explain`; testler;
   kitabın bilinen hatalarındaki #802 satırı; CHANGELOG'da "**Davranış
   değişikliği.**" (uyarıları hata sayan derlemeler düşebilir).
2. **v0.2.0:** kural, ADR-0188 K1 ile aynı PR'da ya da hemen ardından. W2018
   kalkar, #802 kapanır, fark testinin üreteci `if` ve `match` üretir, spec
   yaması §3.7 ve §3.9'a Karar 1'i yazar.

## Doğrulama (v0.1.28)

- Karar 4'ün her maddesi için uyarının çıktığı ve çıkmadığı test; tablonun
  değerleri Verilator'da.
- Tarama: kol, bağlam, genişlik ve işaret bileşimleri. Her biçimde
  v0.2.0'ın değeri derleyiciden bağımsız hesaplanır, bugünkü değer
  Verilator'dan okunur: değeri değişen ve uyarı almayan biçim 0 olmalı;
  uyarı alan ve değeri değişmeyenler sınıf sınıf sayılır.
- Derlemde (examples, templates, kitap, tests) W2018'in çıktığı yerler
  listelenir.
