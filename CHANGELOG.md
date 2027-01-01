# Değişiklik Günlüğü

Biçim [Keep a Changelog](https://keepachangelog.com/tr/) esaslıdır;
sürümleme [SemVer](https://semver.org/lang/tr/) izler; 1.0 öncesinde orta
hane yeni özellik ve olası bozucu değişiklik, son hane düzeltme demektir
(ADR-0100). Her sürüm bölümü `### Behavior changes` ile başlar.

## [Yayımlanmadı]

### Behavior changes

- **Davranış değişikliği.** Yeni uyarı W2018 (ADR-0198, #802, #809):
  hedefi olmayan bir `if` ya da `match` ifadesinin kolu, kolların ortak
  genişliğinden genişse ve v0.2.0 kuralı bu yerde değeri ya da kabulü
  değiştirebilecekse uyarı çıkar: "this arm is cut to 8 bits, the width
  that the arms share (its natural width is 9); from v0.2.0 it keeps its
  natural width (#802)". `a, b : u8` ile
  `let v = if c { b } else { a + b }` bugün `a = 255`, `b = 200`,
  `c = false` için 199 verir; v0.2.0'da ifade en geniş kolu kadar geniştir
  ve 455 verir. 0.1.27 bu kolu tanısız derliyordu. Kabul edilen girdi ve
  üretilen SystemVerilog değişmez, uyarı reddetmez. Yardım iki yolu verir:
  `let v : u9 = …` v0.2.0'ın değerini bugünden alır, `let v : u8 = …`
  bugünkü değeri korur. Kolunda bir Trit çarpımı olan seçimde yardım yalnız
  v0.2.0'ın yolunu verir. Uyarı almayanlar: bir porta, register'a ya da
  tipli `let`'e yazılan ifade; bugün de doğal genişlikteki değeri veren
  yerler (`(if c { b } else { a + b }) as u16`); kesilen bitleri sonuca
  ulaşmayan ifade (`& 15`); değeri ortak genişliğe sığan ve genişliği
  sonuca girmeyen kol. Değeri sığsa da genişliği sonuca giren kol uyarı
  alır: işaretsiz `-` ve `~`, tipsiz `let`, iki sinyalin karşılaştırılması,
  `as bits<N>`. Uyarı kimi yerde fazladan çıkar: derleyici, kolun değerinin
  değişmediğini her ifadede kanıtlayamaz. Kimi etkiler: uyarıları hata
  sayan derlemeler (CI betikleri) böyle bir kol içeren tasarımda düşer.
  Yapılacak: yardımın iki yolundan birini seçin. Kitabın "Limitations"
  sayfası ve `volt explain W2018` kuralı anlatır.
- **Davranış değişikliği.** Yeni uyarı W2019 (ADR-0199, #818): `&`, `|` ya
  da `^` işleminin bir işleneni iki yanın ortak genişliğinden genişse ve
  v0.2.0 kuralı bu yerde değeri ya da kabulü değiştirebilecekse uyarı
  çıkar: "this operand of '|' is cut to 8 bits before the operation (its
  natural width is 16); from v0.2.0 it keeps its natural width (#818)".
  `a, b, c : u8` ile `u16`'ya yazılan `(a * b) | c` bugün `a = b = 16`,
  `c = 3` için 3 verir; v0.2.0'da işlenen doğal genişliğinde girer ve sonuç
  259 olur. 0.1.27 bunu tanısız derliyordu. Kabul edilen girdi ve üretilen
  SystemVerilog değişmez, uyarı reddetmez. Sonucu geniş bir `let`'e almak
  yetmez, işlenen `let`'e alınır: `let v : u16 = a * b`, sonra
  `v | (c as u16)` v0.2.0'ın değerini bugünden verir; `let v : u8 = a * b`,
  sonra `v | c` bugünkü değeri korur. Uyarı almayanlar: kesilen bitleri
  okunmayan işlem (`u8` hedef, `as u8`, `& 15`); literalle işlem
  (`(a * b) & 0xFF`); aynı doğal genişlikteki iki işlenen
  (`(a * b) ^ (b * c)`); bugün de doğal genişlikteki değeri veren yerler.
  İşaretsiz `&` değeri değiştirmez, genişliği okunuyorsa uyarı alır (tipsiz
  `let`, iki sinyalin karşılaştırılması, `as bits<N>`). Uyarı kimi yerde
  fazladan çıkar: derleyici, sonucun değişmediğini her ifadede
  kanıtlayamaz. Kimi etkiler: uyarıları hata sayan derlemeler (CI
  betikleri) böyle bir işlem içeren tasarımda düşer. Yapılacak: yardımın
  yollarından birini seçin. Kitabın "Limitations" sayfası ve
  `volt explain W2019` kuralı anlatır.
- **Davranış değişikliği.** W2016 artık sonucu v0.2.0'da genişleyecek
  `+`, `-` ve `*`'yı da gösterir (ADR-0200, #824): "the result of this '+'
  is 9 bits wide: it grows from the width that its operands share; from
  v0.2.0 it grows from the wider operand and is 10 bits wide (#824)".
  `a, b, c, d : u8`, hepsi 255 iken `u16`'ya yazılan `a + b + c + d` bugün
  508 verir, v0.2.0'da 1020; `(a + b + c) as u16` bugün 253, v0.2.0'da 765.
  0.1.27 bunları tanısız derliyordu. Kabul edilen girdi ve üretilen
  SystemVerilog değişmez, uyarı reddetmez. Bir zincir, bit yitiren en
  içteki işlemde tek uyarı alır. Yapılacak: `let v : u10 = a + b + c`,
  sonra `v + d`. Uyarı almayanlar: hedefinin genişliğinde yapılan işlem
  (`u16`'ya `a + b + c`), kesilen bitleri okunmayan sonuç (`u8` hedef,
  `as u8`, `& 15`), biriktirici (`acc <= acc + a * b`), değeri bugünkü
  genişliğe sığan ve genişliği okunmayan sonuç. Uyarı kimi yerde fazladan
  çıkar: derleyici, sonucun değişmediğini her ifadede kanıtlayamaz. Kimi
  etkiler: uyarıları hata sayan derlemeler (CI betikleri) böyle bir zincir
  içeren tasarımda düşer.
- **Davranış değişikliği.** W2015, iki yanı da literal olmayan bölmede,
  bölmeyi dar bir hedef kestiğinde de çıkar (ADR-0200, #150): `u8`'e
  yazılan `(a + b) / (c + d)` 8 bitte bölünür, iki toplamın taşma biti
  bölmeden önce düşer. 0.1.27 bunu yalnız literal bölende söylüyordu.
- W2015 ve W2016'nın "natural width" sayısı v0.2.0'daki genişliktir: işlenenin
  içindeki kesme de sayılır (`((a + b) - c) / d`'de 10, 9 değil; ADR-0200).
- W2016, W2018 ve W2019 kaydırılan bir eksiyi de görür (#824): `-x`'in
  tipi esnemez, v0.2.0'da hedefe sığmayan genişliği reddedilir.
  `const KS : i8 = 3` ile `i10`'a yazılan `(-((KS + KS) + KS)) >> 2` uyarı
  almıyordu, kaydırmasız hâli alıyordu.
- **Davranış değişikliği.** Sınırı aşan bir iç `for`, dış döngünün her
  kopyası için ayrı bir E2027 vermez (#806): `for i in 0..3` içindeki
  `for j in i..5000` tek tanı alır; ileti sınırı ilk aşan kopyanın
  sayısını söyler, not kaç kopyada aştığını ("reported once; occurs in 3
  unrolled 'for' iterations (i = 0..2); the values differ, the message
  shows those of i = 0"). 0.1.27 burada üç tanı veriyordu. Reddedilen girdi
  aynıdır. Kimi etkiler: tanı sayısını okuyan betikler.
- **Davranış değişikliği.** Hedefinden geniş bir Trit çarpımı bir porta
  yazılan dizi literalinin elemanıyken sonraki elemanları bir bit
  kaydırıyordu (#812): `g = [t * (s + s), s]` (`g : [i8; 2]`) `t = 1`,
  `s = 100` için `g[1]`'i 200 veriyordu, şimdi 100 verir. Tekrar biçimi
  (`[t * (s + s); 2]`) ve `if` kolundaki dizi literali de düzeldi. 0.1.27
  bunları tanısız derliyordu; `volt test` ise Verilator'ın WIDTHTRUNC
  uyarısıyla duruyordu. Kimi etkiler: bu biçimi `volt build` ile üretip
  SV'sini başka bir akışta kullananlar.
- **Davranış değişikliği.** Geniş bir Trit çarpımının yanındaki `<<` kendi
  tipinde hesaplanır (#816). `(t * (s * r)) & (r << 2)` (`t : Trit`,
  `s, r : i8`, hedef `i16`) `t = 1`, `s = r = 100` için 272 veriyordu;
  `r << 2` bir `i8`'dir (-112), doğru değer 10000'dir. Hedefe yazılan `&`,
  `|`, `^` ile `as` içindeki `+`, `-`, `*`, `/`, `%`, `&`, `|`, `^`, bir
  toplamın ya da `if`/`match` kolunun içindeki `<<` de düzeldi. Değer,
  kaydırma `let q : i8 = r << 2` ile ayrıldığında çıkan değerdir. İşlemin
  ortak genişliğine kesilen daha geniş kaydırma (`(s + r) << 1`) bölmede
  ve iç içe işlemde 0.1.27'deki gibi kesilir. 0.1.27
  bunları kaydırmayla ilgili bir ileti vermeden derliyordu; `volt test`
  çoğu yerde Verilator'ın WIDTHEXPAND uyarısıyla duruyordu. Kimi etkiler:
  bu biçimleri yazan herkes.
- **Davranış değişikliği.** Aynı kural, kaydırılan değer dar bir Trit
  çarpımı içerdiğinde de geçerlidir (#817): `(t * (s + r)) | ((t * s) << 1)`
  (`t : Trit`, `s, r : i8`, hedef `i16`) `t = 1`, `s = 100`, `r = 20` için
  248 veriyordu; `t * s` bir `i8`'dir, `(t * s) << 1` de (-56), doğru değer
  -8'dir. Çarpım, tamsayı yanının tipi tek bir genişlikse dardır: `t * s`,
  `t * (s & r)`, `t * (s / r)`, `t * (-s)` (i9).
  Tamsayı yanı büyüyen bir toplam, fark ya da çarpım olan çarpımın
  (`t * (s + r)`, `t * (s * r)`) kaydırması 0.1.27'nin değerini korur
  (#818). Değer, kaydırma `let q : i8 = (t * s) << 1` ile ayrıldığında
  çıkan değerdir. 0.1.27 bunu tanısız derliyordu; `volt test` Verilator'ın
  WIDTHEXPAND uyarısıyla duruyordu. Kimi etkiler: dar bir Trit çarpımını
  daha geniş bir Trit çarpımının yanında sola kaydıran tasarımlar.
- **Davranış değişikliği.** İşleneninde geniş bir Trit çarpımı olan `as`
  sonucunu hedefinin genişliğine keser (#825). `(q ^ (t * (s * r))) as i8`
  (`t : Trit`, `s, r, q : i8`) `i16` hedefe yazılınca `t = 1`,
  `s = r = 100`, `q = 1` için 10001 veriyordu; `as i8` sekiz bitlik bir
  değerdir, doğrusu 17'dir. `+`, `-`, `*`, `~`, `>>`, `if` ve `match` ile
  kurulan işlenen, `as u8`, iç içe `as` ve sonucun karşılaştırılması da
  düzeldi. Değer, işlenen `let g : i8 = …` ile ayrıldığında çıkan değerdir.
  İşlenenin tipi hedefle aynı genişlikteyken dönüşüm bir şey kesmeden
  yazılıyordu; daha geniş bir tipten daraltan `as` zaten kesiyordu ve
  aynı kalır. 0.1.27 bunu kesmeyle ilgili bir ileti vermeden derliyordu;
  `volt test` çoğu yerde Verilator'ın WIDTHEXPAND uyarısıyla duruyordu.
  Kimi etkiler: Trit çarpımı içeren bir ifadeyi `as` ile daraltıp daha
  geniş bir yerde kullanan tasarımlar.

### Changed

- `examples/riscv_core.volt` ve `examples/riscv_pipeline.volt`: W2018 alan
  yedi tipsiz `let`'e `: u32` yazıldı; üretilen SystemVerilog aynıdır.

### Fixed

- Sınırı aşan iç döngünün denetimi dış döngünün kopya sayısının karesiyle
  uzuyordu (#806): her kopyadan sonra o ana dek biriken bütün tanılar
  yeniden özetleniyordu. Tanı artık bir kez özetlenir; 2000 kopyada süre
  1,5 saniyeden 0,05 saniyeye indi.
- Trit çarpımının içinde büyüyen bir toplam varken sonuç hedefe açık
  dönüşümle iner (#803): `y = t * (s + s)` (`s, y : i8`). 0.1.27 hedeften
  geniş bir ifade yazıyordu, Verilator WIDTHTRUNC ya da WIDTHEXPAND veriyor
  ve `volt test` duruyordu. Düzeltme çarpımın bir aritmetik ya da bit
  işleminin, kaydırmanın, `~`'nin, `as`'ın işleneni ve `if`/`match` kolu
  olduğu yerleri ve karşılaştırmayı da kapsar: çarpımın yanındaki dar
  işlenen onun genişliğine açıkça genişletilir, işlemin kesmesi olduğu
  gibi kalır. Dizi literali (#812), çarpımın yanındaki `<<` (#816, #817) ve
  çarpımı kesen `as` (#825) dışında değerler değişmez; sol işleneninde geniş çarpım olan `<<`
  (`(r * (t * (s * 3))) << 1`) 0.1.27'nin değerini verir.

### Tests

- W2018 (ADR-0198): `arm_cut_scan_tests` kol, bağlam ve okuyan
  bileşimlerinde v0.2.0'ın değerini ve kabulünü derleyiciden bağımsız bir
  modelle hesaplar; uyarı almayan her biçim kabul edilmeyi sürdürmeli ve
  Verilator'da o değeri vermelidir. `arm_cut_warning_tests` uyarının çıktığı
  ve çıkmadığı yerleri, iletiyi, öteki geçiş uyarılarıyla ilişkisini,
  derlemdeki yerleri ve yardımın iki yolunun değerini sınar.
- W2019 (ADR-0199): `bitwise_cut_scan_tests` aynı ölçümü `& | ^`'nin geniş
  işleneni için yapar; iki taramanın modeli `cut_scan` modülündedir.
  `bitwise_cut_warning_tests` uyarının çıktığı ve çıkmadığı yerleri, iki
  iletiyi, yardımın söylemediği yolu, derlemdeki yerleri ve değerleri
  sınar.
- `trit_product_target_sim_tests` (#803, #812, #816, #817, #825): çarpımın yazıldığı hedef
  biçimleri, dizi literalleri de içinde, elle hesaplanan değerlerle
  Verilator'da; işlenen, kol ve karşılaştırma içinde kalan çarpım uyarısız
  derlenir ve 0.1.27'nin değerini verir, yanındaki `<<` ise kendi tipininkini
  (#816, #817), çarpımı kesen `as` da (#825);
  `tests/real_bugs/812_trit_product_array_element.volt`,
  `tests/real_bugs/816_shift_beside_a_trit_product.volt`,
  `tests/real_bugs/817_shift_of_a_narrow_trit_product.volt` ve
  `tests/real_bugs/825_cast_of_a_wide_trit_product.volt`.
- `narrowing_cast_yosys_tests` (#825): çarpımı kesen `as`'ın yanındaki
  işlem Yosys'te de kendi genişliğinde hesaplanır.
  #806: katlama işini sayan test,
  `tests/fuzz_regressions/slow_for_diag_fold_82b_6aba8392.volt`.
- Gece fuzz'ının #815'te durduğu girdi `tests/fuzz_regressions/` altındadır.
  Adı struct olmayan bir struct literali (`const Q` varken `Q { a: 5 }`)
  derleyicide bugün de tanısız kabul edilir; `compile_never_panics`'in tip
  kâhini bu literali #815 kapanana dek bulgu saymaz
  (`compile_oracles/struct_name.rs`, issue'su `known-failures.yml`'de).

## [0.1.27] - 2026-12-28

### Behavior changes

- **Davranış değişikliği.** Yalnız soneksiz literallerden oluşan bir
  ifadenin değeri, içinde `&`, `|`, `^`, `~`, `if` ya da `match` de olsa,
  yazıldığı yerin tipine sığmıyor ve kesilen bitler sonuçta görülüyorsa
  E2010 alır (#793): `u8` hedefe `300 | 1`, `a == (300 | 1)`,
  `(a | (300 | 1)) >> 1`. 0.1.26 bunları tanısız kabul edip literalleri
  kesiyordu: `a == (300 | 1)`, `a = 45` için Verilator'da doğru çıkıyordu
  ve `300 | 1` 45 veriyordu. Kesilen bitleri sonuca ulaşmayan ifade
  (`a & (300 | 1)`, `u8` hedefe `a + (300 | 1)`) ve işlemin genişliğine
  sığan ifade (`let v = (300 | 1) - a`) kabul edilmeye devam eder;
  SystemVerilog'ları aynıdır. Kimi etkiler: bu biçimi yazan tasarımlar.
  Yapılacak: ifadeyi sığacağı genişlikte hesaplayın
  (`a as u16 == (300 | 1)`) ya da literali sığan bir değerle yazın.
- **Davranış değişikliği.** Aynı kural, 0.1.26'nın doğru hesapladığı
  biçimleri de reddeder. Karşılaştırmada (`a * b == (1 | 2) - 5`,
  `s & ~200 == s`), `match`'in sınananında (`match a | (300 | 1) { .. }`)
  ve kaydırma miktarında (`b >> (a | (300 | 1))`) sonuç sayıların denk
  gelmesiyle doğruydu. Bölmede (`((a - (300 | 1)) / 3) as u8`) ve tipsiz
  `let`'te (`let v = a - (300 | 1)`) 0.1.26 işlemi 301'in sığdığı 9 bitte
  yapıyordu; literal ise öteki işlenenin tipine, `u8`'e sığmalıdır. Aynı
  ifadeler düz literalle (`a - 301`) 0.1.26'da da E2010 alıyordu.
  `b >> (a | (300 | 1))` (`u8`) kesilen miktarla da 8'den çok kaydırdığı
  için 0 veriyordu; `a * b == (1 | 2) - 5` kesilen -2 bir çarpıma hiç eşit
  olmadığı için yanlış veriyordu. Derleyici bir kesmenin sonucu değiştirmediğini ifade
  ifade kanıtlamaz; `b >> (a | 301)` 0.1.26'da da E2010 alıyordu. Kimi
  etkiler: sığmayan literalle kaydıran, karşılaştıran, bölen ya da `match`
  eden tasarımlar. Yapılacak: yukarıdaki gibi geniş hesaplayın
  (`b >> (a as u16 | (300 | 1))`); `let`'te ve bölmede farkı tipli bir
  `let`'e yazın (`let v : u9 = a - (300 | 1)`), 0.1.26'nın sonucunu verir.
- **Davranış değişikliği.** `~` içeren literal ifadesi de kesin değeriyle
  okunur: `~x`, N bitlik işaretsiz yerde `2^N - 1 - x`, işaretlide
  `-1 - x`'tir. `u8` hedefe `~0 + 1` 256'dır ve `255 + 1` gibi E2010 alır;
  0.1.26 0 veriyordu. `-(~1)`, `~(1 - 2)`, `~300` (`u8`) ve `~200` (`i8`)
  de öyledir; `(a | ~300) as u16`'da da `~300` E2010 alır, 0.1.26 onu 211
  sayıyordu. `~1`, `~0` ve `~255` gibi sığanlar değişmez. Kimi etkiler:
  sarmaya dayanan `~`'li sabit ifadeler. Yapılacak: istenen değeri doğrudan
  yazın (`~0 + 1` yerine `0`).
- **Davranış değişikliği.** `~`'nin işleneni öteki, işaretsiz işlenenin tipine
  sığmıyorsa geniş hedefte de E2010 alır (#793, #798): `u16` hedefe
  `a | ~300`, `a ^ ~256`, `a | -(~300)` (`a : u8`). 0.1.26 `~300`'ü hedefin
  16 bitinde hesaplıyordu (65235). İşaretli tarafta `~x` her genişlikte
  `-1 - x`'tir: `i16` hedefe `s | ~200` (`s : i8`) kabul edilir ve 0.1.26'daki
  gibi `s = 0` için -201'dir. Üst bitleri okunmayan ifade kabul edilir:
  `a & ~300`, `a | (~300 & 255)`, `u8` hedefe `a | ~300`. 0.1.26'nın doğru
  hesapladığı biçimler de aynı kurala takılır: geniş hedef (`u16` hedefe
  `a | ~(~300)`), kaydırma (`u8` hedefe `(a | ~600) >> 1`), karşılaştırma
  (`(a | ~600) > b`), `as` (`(a | ~600) as u9`) ve seçim
  (`(a + ~300)[7]`). Kimi etkiler: dar bir sinyali geniş hedefte `~`'li bir
  maskeyle birleştiren tasarımlar. Yapılacak: geniş hedefte ve seçimde
  sinyali genişletin (`a as u16 | ~300`); 0.1.26'nın sonucunu verir.
  Kaydırmada, karşılaştırmada ve `as`'ta genişletmek sonucu değiştirir;
  0.1.26'nın sonucu için literali sinyalin genişliğinde maskeleyin
  (`(a | (~600 & 255)) >> 1`).
- **Davranış değişikliği.** `Trit` beklenen yerde değeri -1, 0 ya da 1
  olmayan literal ifadesi E2011 alır: `y : Trit = 1 | 2`, `t * (1 | 2)`.
  0.1.26 `1 | 2`'yi tanısız kabul edip 3 yerine -1 yazıyordu. Kimi etkiler:
  bu biçimi yazan tasarımlar. Yapılacak: `-1`, `0` ya da `1` yazın.
- **Davranış değişikliği.** 256'dan çok farklı değer alabilen literal bölen
  ya da bölünen (çok kollu `match`) de denetlenir: en büyük değeri bölmenin
  genişliğine sığmıyorsa E2010 alır. 0.1.26 böyle bir işleneni denetlemeden
  kesiyordu. Kimi etkiler: böyle bir tabloya bölen tasarımlar. Yapılacak:
  yardım metnindeki gibi geniş hesaplayıp daraltın.
- **Davranış değişikliği.** Geniş bir hedefe yazılan toplama, çıkarma ve
  çarpmada `1 | 2`, `~1` ya da `if c { 1 } else { 3 }` gibi bir literal
  ifadesi de `3` gibi davranır: işlem hedefin genişliğinde yapılır (#789).
  `u16` hedefe `a - (1 | 2)` (`a : u8`), `a = 0` için 0.1.26'da 509
  veriyordu, `a - 3` ise 65533; şimdi ikisi de 65533. Kimi etkiler:
  sıfırın altına inen böyle bir farkı geniş hedefe yazan tasarımlar.
  Yapılacak: 9 bitlik eski değeri istiyorsanız `(a - (1 | 2)) as u16` yazın.
- **Davranış değişikliği.** `as` ile daraltılan, böleni ya da bölüneni
  literal olan bir bölmenin işleneni artık bölmeden önce kesilmez (#792):
  `((a + b) / 3) as u7`, `a = 200`, `b = 100` için 100'dür; 0.1.26 toplamın
  taşma bitini atıp 14 veriyordu. İki yanı da sinyal olan bölmede
  (`((a + b) / b) as u7`) kesilme, W2015 uyarısıyla, sürer (#150).
  Literalden kurulan işlenen de kesilmez: `(((255 ^ 69999) % w) * w) as u4`
  (`w : u12`), `w = 7` için 12'dir, 0.1.26'da 7 idi.
  Kimi etkiler: bölümü, toplamın genişliğinden dar bir tipe çeviren
  tasarımlar. Yapılacak: bir şey gerekmez; işlenenleri genişleten geçici
  çözüm (`(a as u16 + b as u16) / 3`) aynı sonucu verir.
- **Davranış değişikliği.** `~` ile yazılan literalin genişliği öteki
  işlenenin genişliğidir (#798): `a : u8` yanında `~1` 254'tür. 0.1.26
  `u16` hedefe `a | ~1`'i `a = 0` için 65534, `(a + ~1) as u16`'yı ve
  `let v = a + ~1`'i 510, `(a + ~1) >> 1`'i 255 hesaplıyordu; şimdi 254,
  254, 254 ve 127. Hedefe doğrudan yazılan toplam değişmez:
  `u16` hedefe `a + ~1`, `a + 65534`'tür. 128 bitten geniş işlenende de
  kural aynıdır: `let v = (p * p + p * p) + ~1` (`p : u64`), `p = 0` için
  `2^129 - 2`'dir; 0.1.26'da `2^130 - 2` idi. Kimi etkiler: `~`'li literali
  kendinden geniş bir hedefte `|`, `^` ya da ara işlemle kullanan
  tasarımlar. Yapılacak: geniş tersi istiyorsanız öteki işleneni genişletin
  (`a as u16 | ~1`).

### Düzeltildi

- Bir `Trit` çarpımının yanındaki, içinde bit işleci olan literal bölmesi
  yeniden kabul edilir (#794): `i8` hedefe `(t * (x + x)) + 200 / (4 ^ 1)`.
  0.1.26 bölmenin genişliğini 9 yerine 8 bit sayıp E2010 veriyordu.
- `/` ve `%`'nin `~` içeren literal işleneni, değeri sığıyorsa kabul edilir
  (#798): `a / -(~300)` (`a : u8`) `a / 45`'tir. 0.1.26 `~`'nin değerini
  bölmenin genişliğinde kesiyor, -211 buluyor ve E2010 veriyordu.
- Bölmenin sığmayan literalinde yardım metni kullanıcının kendi işlecini ve
  adlarını gösterir: `a * b / 1000` için
  `((a as u16 * b as u16) / 1000) as u8`; önce her zaman `a + b` yazıyordu.

### Geliştirici notu — Sabit tablosunda her sabit işlemin değeri (#790)

- Kullanıcıya görünen hiçbir şey değişmez. Tip denetimi, SystemVerilog
  üreticisinin katladığı sabit işlemlerin (`1 & 3`, `K - 1`, döngüde
  `i | 2`, `A[1]`, sabit `if`/`match`) değerini de sabit tablosuna yazar.
  `compile_never_panics`'in "tabloda değer yok" istisnası kalktı: eksik
  değer gece işini kırmızı yapar.

### Geliştirici notu — Bütün derleyiciyi koşan fuzz hedefi (ADR-0194 K2, #387, #459, 2026-12-25)

- Kullanıcıya görünen hiçbir şey değişmez. Yeni `compile_never_panics`
  hedefi metni `volt build`'in aşamalarından geçirir (ayrıştırmadan
  SystemVerilog'a) ve her girdide derleyicinin kendi içindeki
  tutarlılığını denetler: tanıların parçaları, hatasız tasarımda hata
  tipi, iki üretimin eşitliği, IR doğrulayıcısı, IR ve sabit gölgesi.
- `fuzz-compile-nightly.yml` onu her gece 30 dakika koşar; kırmızı gece
  issue açar. PR'larda tohumlar ve 60 saniye koşar, zorunlu değildir.
- Sürücünün yükleme sonrası aşamaları `volt-driver`'ın `stages.rs`
  dosyasına ayrıldı; `volt` ve fuzz hedefi aynı kodu koşar.

## [0.1.26] - 2026-12-26

### Behavior changes

- **Davranış değişikliği.** `/` ve `%`'nin sonek taşımayan literal işleneni,
  işlemin yapıldığı genişliğe sığmıyorsa literalin yerinde E2010 alır
  (#786): `u8` hedefe `(a + b) / 256`, `a * b % 1000`, `300 / (a + b)`,
  `u3` hedefe `~1 / 10`. 0.1.25 bunu tanısız kabul edip literali
  kesiyordu: `(a + b) / 8'h0`; `a = 200`, `b = 100` için Verilator'da 1
  yerine 0, `a * b / 1000` için 20 yerine 0 çıkıyordu ve Verilator
  uyarmıyordu. Üst bitleri sonucu değiştirmeyen literal (`(a + b) + 256`),
  sığdığı geniş hedef (`u9` hedefe `(a + b) / 256`) ve kesmeyle de aynı
  değeri veren literal bölmesi (`(1 & 3) / 10`) kabul edilmeye devam eder;
  onların SystemVerilog'u aynıdır. Bölmenin kendisi yanlışken sonraki
  işlem bunu gizliyorsa da (`((a + b) / 256) * (c - c)`) hata verilir;
  böyle bir tasarımın 0.1.25'teki sonucu doğru çıkıyordu. 0.1.25'in doğru
  hesapladığı dar bir biçim de reddedilir (#794): bir `Trit` çarpımının
  yanında, içinde `^` gibi bir bit işleci olan literal bölmesi (`x : i8`,
  `i8` hedefe `(t * (x + x)) + 200 / (4 ^ 1)`); bölmeyi tipli bir `let`'e
  alın ve toplamı o genişlikte yazın (`let v : i16 = 200 / (4 ^ 1)`,
  `((t * (x + x)) as i16 + v)[7:0] as i8`). Kimi etkiler: bu
  biçimi yazan tasarımlar. Yapılacak: yardım metnindeki gibi geniş hesaplayıp daraltın:
  `((a as u16 + b as u16) / 256) as u8`.
- **Davranış değişikliği.** Değeri olmayan bir ad değer yerinde yazılırsa
  adın yerinde E2003 alır (#778): enum, struct, `type`, modül, extern
  modül, fonksiyon, saat alanı ve `clog2` gibi yerleşik fonksiyon adları
  (`z = X_A`: "'X_A' is an enum, not a value"). 0.1.25 bu adları tanısız,
  çıkış kodu 0 ile kabul edip SystemVerilog'a olduğu gibi yazıyordu. Ad
  üretilen bir ada eşitse sonuç sessizce yanlıştı: `enum X { A = 5 }`
  yanında `enum X_A { .. }` varsa `z = X_A` her girdide 5 veriyordu ve
  Verilator uyarmıyordu; öteki adlarda Verilator "Can't find definition of
  variable" ile duruyordu. Tipsiz `let`, literal desenli `match`'in
  sınananı ve `as` içindeki böyle bir ad E2005 yerine, blok içi `for`'un
  sınırındaki E2021 yerine E2003 alır; yalnız `_` kolu olan `match`'in
  sınananını 0.1.25 tanısız kabul ediyordu. Register'ın başlangıç değerindeki modül, extern modül,
  saat alanı ya da `sync` adı da E2021 yerine E2003 alır. Kimi etkiler: bu
  adları değer gibi yazan tasarımlar. Yapılacak: yardım metnindeki biçimi
  yazın (`X_A::P`, `f(x)`, bir örneğin çıkışı).
- **Davranış değişikliği.** Sinyal olmayan bir ada atama, adın yerinde
  E2003 alır (#781): sabit, enum, struct, `type`, modül, extern modül,
  fonksiyon, saat alanı, yerleşik fonksiyon ve generic parametre adları
  (`K = a`: "'K' is a constant, not a signal"). 0.1.25 bunu tanısız kabul
  edip `assign K = a;` yazıyordu. Ad üretilen bir telin adına eşitse o tel
  **iki sürücü** alıyordu: `const c_b` varken `c_b = d`, `c` örneğinin
  `b` çıkışının teline ikinci bir sürücü bağlıyordu; modül `b`'yi bir
  sabitle sürüyorsa Verilator da uyarmıyordu. Öteki adlarda Verilator
  "Signal definition not found" ile duruyordu. Böyle bir hedefe literal
  atama E2005 yerine, `on` içindeki `K <= a` E0020 yerine E2003 alır;
  döngü değişkenine atamanın E2003'ü artık adı gösterir. Kimi etkiler: bu
  adlara atama yazan tasarımlar. Yapılacak: bir wire, register ya da çıkış
  portu bildirip ona atayın; örneğin girişini örneklemede bağlayın.
- **Davranış değişikliği.** Genişliği 0 ya da 65535'ten büyük olan tamsayı
  tip adı (`u0`, `i0`, `u99999999`) adın yerinde E2025 alır, `uint<0>`
  gibi (#780). 0.1.25 böyle bir tipteki sabiti, struct alanını ve extern
  portunu tanısız kabul ediyordu. Sabit bir `match` deseninde sessizce
  yanlıştı: `const L : u0 = 5` ile `s : u2` üzerinde `L => 1` deseni
  5'in alt iki bitine kesiliyor, `s = 1` için 3 yerine 1 veriyordu ve
  Verilator uyarmıyordu. Port, wire, register ve `as` yerindeki ad da
  "user-defined type 'u0'" diyen E0003 yerine E2025 alır. Genişliği
  geçersiz enum tabanı (`enum E : uint<0>`) artık ayrıca E2030 almaz.
  Kimi etkiler: bu adları yazan tasarımlar. Yapılacak: değeri tutan bir
  tip yazın (`u3`).
- **Davranış değişikliği.** `/` ve `%`'nin aritmetik işleneni bölmeden önce
  kesiliyorsa, öteki işlenen literalken de W2015 çıkar (#787, ADR-0196):
  `u8` hedefe `(a + b) / 2`, `200 / (a + b)`, `u9` hedefe `a * b / 3`.
  0.1.25 bunu yalnız iki yan da literal değilken söylüyordu;
  `(a + b) / 2` için a = 200, b = 100 ile Verilator'da 150 yerine 22
  çıkıyordu ve hiçbir tanı yoktu. Üretilen SystemVerilog değişmedi; değer
  v0.2.0'da değişecek (#150). Hiçbir bit kesilmiyorsa (`u9` hedefe
  `(a + b) / 2`) uyarı yok. Kimi etkiler: bu biçimi yazan tasarımlar yeni
  bir uyarı görür. Yapılacak: genişliği yazın:
  `((a as u16 + b as u16) / 2) as u8`.

## [0.1.25] - 2026-12-25

### Behavior changes

- **Davranış değişikliği.** Bir enum varyantının değeri kendisini okursa,
  doğrudan (`enum E { A = E::A }`), başka varyantlar üzerinden
  (`A = E::B, B = E::A`) ya da iki enum arasında, E2020 alır (#766).
  0.1.24'te derleyici burada tanı vermeden yığın taşmasıyla ölüyordu;
  editörde dil sunucusu da kapanıyordu. Sabitten geçen döngüde
  (`const K : u8 = E::A as u8`, `enum E { A = K }`) not varyantı da
  gösterir (`K → E::A → K`; 0.1.24 `K → K` yazıyordu) ve varyant ayrıca
  E2021 almaz. Kimi etkiler: değeri kendine bağlı enum'lar; bunlar
  0.1.24'te de derlenmiyordu. Yapılacak: döngüdeki her varyanta tamsayı bir
  değer yazın.
- **Davranış değişikliği.** Dizi tipi beklenmeyen yerde boş dizi literali
  `[]`, literalin yerinde E2005 alır (#765): `o = []`, `[] + 1`, `[][0]`,
  `a + [][0 +: 8]`, `[][true -: true]`, `a == []`. 0.1.24 altısını da
  tanısız kabul edip SystemVerilog'a `'{}` yazıyordu; Verilator bu çıktıyı
  reddeder. Kimi etkiler: `[]` yazan tasarımlar; kullanılmayan bir
  `const K : u8 = []` de artık hatadır. Yapılacak: değerin kendisini yazın
  (sayı için `0`, bool için `false`). Dizi hedefinde (`[u8; 4]`) uzunluk
  uyuşmazlığının E2003'ü aynıdır.
- **Davranış değişikliği.** Yayımlanan ikili tamsayı taşması denetimiyle
  derlenir (`[profile.dist]`, `overflow-checks`; ADR-0194 K3). 0.1.24'te
  derleyicinin kendi hesabındaki bir taşma sessizce sarabiliyor ve üretilen
  donanıma yanlış bir adres ya da genişlik olarak geçebiliyordu (#759'un
  sınıfı); şimdi derleyici `attempt to add with overflow` gibi bir iletiyle
  durur (çıkış kodu 101). Kimi etkiler: bilinen bir tasarım yok;
  `examples/` ve `tests/ui/pass` aynı çıktıyı verir. Yapılacak: böyle bir
  durma derleyicinin hatasıdır, kaynağıyla birlikte bildirin.
- **Davranış değişikliği.** Kaynak dosyanın adı üretilen dosyalara artık
  satırından ve yorumundan çıkamayacak biçimde yazılır (#755). 0.1.24'te
  adında satır sonu olan bir dosyada (Linux ve macOS izin verir) adın
  kalanı `.sv`, `.sva`, `.h`, `.rs`, `.sdc` ve `.xdc` dosyalarına tanı
  verilmeden kod olarak giriyordu: C başlığı GCC'den geçiyor ve adın
  içindeki `int injected;` bildirimini taşıyordu. Şimdi satır sonu `\n`
  diye, diğer denetim karakterleri, satır ayırıcılar ve yazı yönü
  denetimleri `\u{...}` diye, sondaki `\` `\u{5c}` diye yazılır; `*/`,
  `/*` ve `??/` bölünür. Aynı kaçış Markdown belgesinde, `volt test`'in
  konum satırlarında, `.sby`'deki `extern` dosya adlarında ve `.gtkw`'deki
  yollarda da vardır; `volt run --vcd` yolundaki `"` testbench'i bozmaz.
  `regmap.json` özgün adı veri olarak vermeye devam eder. Kimi etkiler:
  adında böyle bir karakter olan dosyalar; boşluklu, Türkçe harfli ya da
  `\` ayraçlı adların çıktısı bayt bayt aynıdır. Yapılacak: yok; üretilen
  dosyalar saklanıyorsa yeniden üretin.
- **Davranış değişikliği.** Taban genişliği SystemVerilog'a yanlış inen
  enum artık hatadır (#772; ADR-0074, ADR-0160).
  - *0.1.24:* `enum E : bits<clog2(16)> { X = 1, Y = 2 }` tanısız
    derleniyor, `E` tipli port 4 yerine 2 bit yazılıyordu. Üretici `clog2`,
    `as` ve `~` içeren bir genişliği henüz katlayamaz ve varyantların
    sığdığı en küçük genişliği kullanıyordu. `bits<1 / 0>`, `bits<true>` ve
    `bits<F::A as u8>` taban tipleri de aynı biçimde kabul ediliyordu.
  - *Şimdi:* yazılacak genişlik bildirilenden farklıysa ve enum
    kullanılıyorsa taban tipinde bir kez `E2005`; ileti iki genişliği de
    söyler. Genişliği tip denetiminin de bilmediği üç biçim, aynı tipli
    portun kodunu alır (`E2023`, `E2021`). Bu biçimlerde bildirilen genişlik
    bilinmez; bu yüzden çıktısı rastlantıyla doğru olan bir tasarım da
    reddedilir.
  - *Kimi etkiler:* taban genişliğini `clog2`, `as` ya da `~` ile, doğrudan,
    bir `const` ya da takma ad üzerinden yazanları. İki genişlik eşitse
    (`bits<clog2(4)>` ve en büyük değeri 2 olan varyantlar) tanı yoktur ve
    çıktı aynıdır; kullanılmayan enum da tanı almaz. Bu yüzden bir varyant
    eklemek ya da çıkarmak tanıyı değiştirebilir; kalıcı çözüm #422'dir
    (0.2).
  - *Ne yapmalı:* genişliği sayı olarak yazın: `enum E : bits<4>`. Üretilen
    port genişler; ona bağlanan Volt dışı devreyi de denetleyin.

### Geliştirici notu — LibAFL kalıcı gece işi oldu (#457, ADR-0195, 2026-12-24)

- Kullanıcıya görünen hiçbir şey değişmez; yalnız CI.
  `fuzz-libafl-nightly.yml` her gece fuzz etmeyi sürdürür; `TRIAL_END`
  kalktı.
- libFuzzer ile karşılaştırma yalnız pazartesi gecesinde ve elle
  başlatmada koşar; gün, koşuyu başlatan cron satırından okunur, geç
  başlayan koşu gününü kaybetmez. Tabloya `C − N` satırı eklendi.
  Karşılaştırma gecesinde atlanan adım işi kırmızı yapar.
- Kırmızı gece "Nightly LibAFL fuzzing is red (ADR-0195)" başlıklı
  issue'yu açar ya da açık olanına yazar; kırmızı elle koşu yalnız
  `-f issue=on` ile yazar.

## [0.1.24] - 2026-12-22

### Behavior changes

- **Davranış değişikliği.** Bir birimde iki ya da daha çok `@mmio` modülü
  derlenir; AXI4-Lite bundle'ları (AxiWriteAddr, AxiWriteData,
  AxiWriteResp, AxiReadAddr, AxiReadData) birimde bir kez üretilir ve
  bütün modüller onları kullanır (#220; ADR-0191, ADR-0044 §3). 0.1.23
  ikinci modülde 42 hata (E1001) veriyordu. Birim bu adlardan birini
  bundle'ın kendisi olarak bildirirse (aynı alan, yön ve tipte generic
  olmayan bir `struct port`) modül onu kullanır. O adda başka bir öğe
  (enum, modül, tip takma adı, alanları farklı struct, `const`, `fn`,
  `extern`, `domain`) kendi satırında tek bir E1003 alır (#244). 0.1.23
  burada üretilen kodda 8 E1001 ya da birincil etiketi üretilen kaynakta
  bir E1003 veriyordu. Kimi etkiler: AXI bundle adını kullanan ve
  `@mmio` modülü içeren birimler; bunlar 0.1.23'te de derlenmiyordu.
  Yapılacak: yardımın söylediği gibi öğeyi yeniden adlandırın ya da onu
  bundle olarak bildirin.
- **Davranış değişikliği.** `@mmio` ve `@reg` argümanları ve bu iki
  nitelik bir kez yazılır; ikinci yazım E1003'tür ve iki yeri gösterir
  (#220; sessiz yanlış düzeltmesi, ADR-0100; ADR-0191, ADR-0140'ın
  kuralı). 0.1.23 `@mmio(base = 0x4000_0000, …, base = 0x5000_0000)` ve
  `@reg(offset = 0x00, …, offset = 0x04)` için sonuncuyu, iki `@mmio` ya
  da iki `@reg` niteliği için birincisini tanısız alıyordu: register
  haritası kaynağın açıkça söylemediği bir adrese gidiyordu. Kimi
  etkiler: bir argümanı ya da niteliği iki kez yazan tasarımlar.
  Yapılacak: kastettiğiniz yazımı bırakıp ötekini silin.
- **Davranış değişikliği.** `@mmio` modülünün `base`'i 4'ün katı değilse
  E0015 (#220; sessiz yanlış düzeltmesi, ADR-0100; ADR-0191, ADR-0044
  §1). 0.1.23 `base = 0x4000_0002`'yi tanısız kabul ediyordu: register'lar
  `base + offset` adresinde 32 bitlik sözcüklerdir ve hiçbir hizalı
  32 bitlik erişim onlara ulaşmıyordu. Kimi etkiler: hizasız tabanlı
  `@mmio` modülleri. Yapılacak: 4'ün katı bir taban yazın.
- **Davranış değişikliği.** `base + offset` toplamı 2^64'ü aşan ya da ona
  eşit olan `@reg` offset'i, 32 bite sığmayan öteki offset'ler gibi E0015
  alır (#759; sessiz yanlış düzeltmesi, ADR-0100; ADR-0044 §1). 0.1.23
  toplamı 64 bitte sarıyor ve register'ı tanısız kabul ediyordu:
  `base = 0x4000_0000`, `offset = 0xFFFF_FFFF_FFFF_FFFC` için
  SystemVerilog tabanın altındaki `32'h3FFFFFFC` adresini çözüyordu; sarma
  başka bir `@mmio` modülünün register'ına da denk gelebiliyordu. Kimi
  etkiler: 2^64'e yakın bir offset yazan `@mmio` tasarımları; daha küçük
  offset'lerde tanı değişmez. Yapılacak: `base + offset` adresi 32 bite
  sığan, 4'ün katı bir offset yazın.
- **Davranış değişikliği.** C başlığında yorum metnine yazılan `*/` ve
  `/*` kaçırılır (`*\/`, `/\*`), tek bir CR boşluk olur: bir `///` doc
  yorumu C yorumunu bitiremez ve başlığa kod ekleyemez (#220; ADR-0191,
  ADR-0053). 0.1.23 `/// Control. */ extern int x; /*` için başlığa
  `extern int x;`
  bildirimini yazıyordu; `/// range 1/*/16` başlığı derlenmez
  kılıyordu. Değişen yalnız bu iki işareti taşıyan doc'ların ve kaynak
  yolunun yorum metnidir; regmap-hash, Rust sürücüsü, `regmap.json` ve
  Markdown belge değişmez. `volt check-regmap` yeni başlığa "Match" der;
  aynı sürümün imzasını taşıyan enjeksiyonlu bir başlığa E9003 der.
  Kimi etkiler: doc yorumunda `*/` ya da `/*` geçen `@mmio` tasarımları.
  Yapılacak: başlığı yeniden üretin.
- **Davranış değişikliği.** Generic bir `@mmio` modülü olan birimde
  sürücü istenince (`--emit=c`, `rust`, `regmap`, `regmap-md`,
  `--check-regmap`) `volt build` E0003 ile durur ve çıkış kodu 1 olur
  (#516). 0.1.23 iki şekilde yanılıyordu:
  - örneklenen generic `@mmio` modülü için (`Pwm<8>`) hiçbir sürücü
    yazmıyor, "no @mmio module in the unit" diyordu ve çıkış kodu 0'dı;
  - örneklenmemiş generic modülde ise SystemVerilog'u yazılmayan bir
    donanımın sürücüsünü (`pwm.h`) yazıyordu.
  İleti modülün adını ve #516'yı anar. `volt check`, `volt build` ve
  `--emit=sva` değişmez: register bloğu her örneğin SystemVerilog'una
  yazılır. Kimi etkiler: generic bir modüle `@mmio` yazıp sürücü isteyen
  derlemeler; bunlar 0.1.23'te de sürücü almıyordu. Yapılacak: generic
  mantığı generic bir modülde tutun ve `@mmio`'yu onu örnekleyen,
  generic parametresi olmayan bir modüle yazın (`examples/pwm/` gibi).
  Kural birim düzeyindedir: aynı birimde generic olmayan bir `@mmio`
  modülü de varsa onun sürücüsü de yazılmaz (0.1.23 iki `@mmio` modüllü
  bir birimi hiç derlemiyordu, #220). O sürücüyü almak için generic
  `@mmio` modülünü ayrı bir birime taşıyın.
- **Davranış değişikliği.** Yeni uyarı W2017 (ADR-0187 K2'nin geçiş
  uyarısı, ADR-0119 İ3; ADR-0192, #746): geniş bir işaretli hedefe yazılan
  `if` ya da `match` ifadesinin kolu hedeften dar bir `Trit × iN`
  çarpımıysa, ör. `y = if sel { t * w } else { 0 }` (w : i8, y : i12)
  içinde `t * w`: "this Trit product arm is computed in i8 and gives -128
  when the Trit is -1 and the other operand is -128; from v0.2.0 it is
  computed at the 12 bits of the target and gives +128". 0.1.23 bu kolu
  tanısız derliyordu; kural ve üretilen SV değişmez, uyarı reddetmez:
  t = -1, w = -128'de ifade bugün de 3968 (i12'de -128) verir, deyim
  biçimi `if sel { y = t * w } else { y = 0 }` 128. v0.2.0'da kol hedefe
  itilir ve ifade de 128 verir (ADR-0187). Yardım iki yolu gösterir:
  bugünkü değeri korumak için `(t * w) as i12` (makine önerisi), v0.2.0'ın
  değerini bugünden almak için `t * (w as i12)`. Uyarı almayanlar: çarpımı
  hedef kadar geniş kol, köşesi (Trit -1, öteki işlenen iN::MIN) bir
  sabitle dışlanan kol (`const`, generic parametre, `for` yinelemesi),
  işlenen ya da tipsiz `let` olan `if` ifadesi ve `const` öğesi (tam
  değerle hesaplanır). Depodaki 1220 `.volt` dosyasında ve kitabın
  bloklarında W2017 ADR-0187'nin ölçtüğü üç test dosyasındaki 13 kolda
  çıkar, başka yerde çıkmaz (`trit_arm_warning_tests` kilitler). Kimi
  etkiler: uyarıları hata sayan derlemeler (CI betikleri) böyle bir kol
  içeren tasarımda düşer. Yapılacak: yardımın iki yolundan birini seçin.
  Kitabın "Limitations" sayfası değişikliği anlatır.

### Tests

- W2017 (ADR-0192, #746): `trit_arm_warning_tests` uyarının çıktığı ve
  çıkmadığı biçimleri, iletiyi, derlemdeki yerleri ve Verilator'da
  değerleri (uyarılı kol ve önerinin uygulanmış biçimi 3968, öteki yol ve
  deyim biçimi 128) sınar; öneri `tests/suggestions/w2017_trit_arm.volt`
  ile gidiş-dönüş testli. `tests/real_bugs/463` ve `662` `//~ W2017`
  bekler; ui/pass 667'nin denetim testi W2017'yi bekler. Metamorfik
  testin `match-expr-to-stmt` ve `match-stmt-to-expr` yeniden yazımları,
  `arm-to-typed-let` gibi, kolu `*` taşıyan `match`'i yeniden yazmaz: iki
  biçim Trit çarpımında bugün eşdeğer değildir (ADR-0177 Karar 2).

## [0.1.23] - 2026-12-21

### Behavior changes

- **Davranış değişikliği.** Yerleşik bir CDC primitifinin ya da ham reset
  zincirinin kısıt deseni başka bir register'ı ya da bir örneği seçerse,
  ve kısıtlı bir register'ın deseni bir örneğin adını seçerse E0017
  (#527; sessiz yanlış düzeltmesi, ADR-0100; ADR-0189, ADR-0154'ün
  kuralı). 0.1.22 `AsyncFifo` örneği `fifo`'nun `-to [get_cells
  {fifo_wgray_s0_reg*}]` ve ASYNC_REG desenini, ham reset zincirinin
  `rst_sync_clk_stage0_reg*` ASYNC_REG desenini ve `@multicycle(2) reg
  slow`'un `get_cells {slow_reg*}` desenini denetlemiyordu: adı bu
  desenle başlayan register (`fifo_wgray_s0_regq`,
  `rst_sync_clk_stage0_regx`) ya da örnek (`slow_reg_u`) tanısız aynı
  kısıtı alıyordu; `fifo_wgray_regx → fifo_wgray_s0_regq` gibi alan içi
  bir yol normal zamanlamasını yitiriyordu. Şimdi `volt check` E0017
  verir, yardım yeni bir ad önerir (`fifo_wgray_s0_rq`, `slow_r_u`) ve
  `volt build` kısıt dosyası yazmaz. Primitifin `-from` deseni
  (`fifo_wgray_reg*`) tek başına seçtiği register için tanı vermez:
  `-to` hücresi yalnız kendi kaynağından beslenir. Üretilen dosyalar
  değişmez. Kimi etkiler: adı bir primitif örneğinin ya da
  `rst_sync_<saat>`'in üretilen adıyla `_reg` üzerinden başlayan
  register ya da örnek, ve adı kısıtlı bir register'ın `<ad>_reg`'iyle
  başlayan örnek içeren tasarımlar. Yapılacak: yardımın önerdiği adı
  kullanın.
- **Davranış değişikliği.** Struct tipli porta yazılan ya da onu
  adlandıran `@false_path`, `@multicycle` ve `@timing(max_delay)` her
  alan portunu yazar (#229'un bir maddesi; sessiz yanlış düzeltmesi,
  ADR-0190). 0.1.22 `@false_path in cfg : Cfg` için `set_false_path
  -from [get_ports cfg]` yazıyordu, ama SystemVerilog'da portlar `cfg_a`
  ve `cfg_b`'dir: kısıt hiçbir portu seçmiyordu. Şimdi `set_false_path
  -from [get_ports {cfg_a cfg_b}]` yazılır; alt modülün struct portu
  `-through [get_pins {u/cfg_a u/cfg_b}]` olur. `struct port` bundle'ına
  (ve `Handshake<T>` portuna) yazılan `@false_path` ya da `@multicycle`
  0.1.22'de hiçbir satır yazmıyordu; şimdi E0017 verir (bundle'ın
  alanları kendi yönleri olan ayrı portlardır). Kimi etkiler: struct
  tipli port ucu olan kısıtlar (kısıt dosyasının metni değişir) ve
  bundle portunda bu nitelikleri kullanan tasarımlar. Yapılacak: bundle
  portunda kısıtlanacak girişleri düz port olarak bildirin ya da
  niteliği bir alanın beslediği register'a yazın.
- **Davranış değişikliği.** Bir örnekte aynı porta ikinci bağlama E1003
  (#229'un bir maddesi; sessiz yanlış düzeltmesi, ADR-0190).
  0.1.22 `Child { x: 1, x: a }` için tanı vermiyor, SystemVerilog'a
  `.x(a)` yazıyordu (sonuncusu kazanıyordu). Şimdi `volt check` E1003
  verir ("port 'x' is bound twice in instance 'c' of 'Child'"), iki
  bağlamayı da gösterir. Kimi etkiler: bir portu iki kez bağlayan
  örnekler. Yapılacak: kastettiğiniz bağlamayı bırakıp ötekini silin.

### Geliştirici notu — ifade anlamının v0.2.0 kararları (ADR-0187, ADR-0188, 2026-12-20)

- Kullanıcıya görünen hiçbir şey değişmez: yalnız belge. Kod, spec ve
  testler aynıdır.
- ADR-0187 (Kabul edildi, #668): geniş hedefe yazılan `if`/`match`
  ifadesinin kolundaki Trit çarpımı bugün kendi iN'inde sarar (ADR-0177),
  deyim biçimi hedefe iter; t = -1, w = -128, i12'de ifade 3968, deyim
  128 verir (Verilator 5.054). Karar K2: her kol hedefe itilir.
- ADR-0188 (Kabul edildi, #122): #122'nin kapanmış ifade satırları tek
  satırla, on açık madde ölçümle ve kararla (esnek işlenen #150/#266,
  işaretsiz çıkarma, işaretli daraltma, `iN as bits<N>` ve özdeş
  dönüşümler #464, karşılaştırmada işaret farkının kodu, `bool`/`bits<N>`
  ve Trit sıralaması, sıfıra bölme, işaretli bölmenin yönü,
  `iN::MIN / -1`).
- Bakımcı iki ADR'yi 2026-12-20'de kabul etti; uygulama v0.2.0'da, K2'nin
  geçiş uyarısı v0.1.24'te (#746). Spec yaması bakımcıya ayrı verildi.
- ADR-0108'in "Spesifikasyon belirsizlikleri" tablosundaki A8 satırı
  ("Kabul eder") bugün geçerli değil: derleyici `iN as bits<N>`'e E2009
  verir. ADR-0188 K4 bu dönüşümü v0.2.0'da kabul eder.

### Geliştirici notu — `volt-ir` crate'i: RTL IR'nin bildirimleri, doğrulayıcı ve IR gölgesi yalnız testte (ADR-0186, 2026-12-20)

- Kullanıcıya görünen hiçbir şey değişmez: `volt` ikilisinin
  bağımlılıkları aynıdır (`volt-ir` yalnız `volt-driver`'ın
  dev-dependency'sidir) ve main'in izlediği her `.volt` dosyasında
  `volt check --format json` ve `volt build --emit sva` çıktısı bayt bayt
  aynıdır.
- Yeni crate `volt-ir` (`volt-hir`'in üstünde, döngü yok): RTL IR'nin
  `Design`, `Module`, `Signal`, `ValueSet`, `Encoding`, `Origin` tipleri;
  bildirimleri (port, `wire`, `reg`, `let`) tip denetiminin tablolarından
  ve kodlama katmanından kuran kurucu; doğrulayıcının bu adımdaki
  kuralları (V16'nın bildirim kısmı, V18, D1–D5), her kural için IR'yi
  bozan bir testle.
- `ir_shadow_tests` (YENİ): derlemin her biriminde her sinyalin IR
  kodlamasındaki genişlik ve işaret üreticinin sembol tablosuyla
  karşılaştırılır. Bilinen tek ayrışma #443 (dizi tipli register'ın
  sembolü elemanın genişliğinde; 32 örnek, sayı kilitli); başka ayrışma
  ve bir tarafta olmayan sinyal yok. Üreticinin kaydı yalnız testlerin
  açtığı `ir-shadow` özelliğindedir.
- Büyük bir tasarımda elle denetim, kaynaktan:
  `cargo run -p volt-driver --example ir_check -- path/to/top.volt`.

### Geliştirici notu — dal düzeni ve güvenlik vanası (ADR-0184, 2026-12-20)

- Kullanıcıya görünen hiçbir şey değişmez; yalnız sürüm süreci. ADR-0184
  (Kabul edildi, 2026-12-20): kalıcı dal yalnız main'dir. Son hane kurallarını geçmeyen
  ilk değişiklik main'e girince `## [Yayımlanmadı]`'nın altına sabit bir
  paragraf yazılır ve main'den çıkan sıradaki sürüm 0.2.0 olur. Sonra
  gelen bir sessiz yanlış düzeltmesi, main'deki 0.2 işleri dört soruluk
  ölçütü geçiyorsa erken 0.2.0 ile, geçmiyorsa son etiketten açılan tek
  sürümlük `patch/0.1.Z` dalından (güvenlik vanası) çıkar. 0.2 koduna
  dayanan düzeltme vanaya girmez: ölçüt tutmuyorsa 0.2.0'ı bekler, o
  sürede son sürümün "Known issues"inde sınanmış çözüm yoluyla (yoksa
  "no workaround") durur. `RELEASING.md` "Which branch a patch release
  comes from" buna göre yeniden yazıldı; vananın adımları "The safety
  valve", vananın taşıyamadığı düzeltme "A fix the valve cannot carry"
  alt bölümünde.

### Geliştirici notu — üretici iki sabit okumasında tip denetiminin tablosunu okur; ortak değerlendiricinin çağıranları izin listesinde (ADR-0183, 2026-12-19)

- Kullanıcıya görünen hiçbir şey değişmez: main'in izlediği her `.volt`
  dosyasında `volt check --format json` ve `volt build --emit sva`
  çıktısı bayt bayt aynıdır.
- Üretici sabitin değerini okuma yeri başına tip denetiminin tablosundan
  okumaya başlar (`Emitter::table_const`; tablo cevap vermezse bugünkü
  tanı, ADR-0141 Karar 5). Bu değişiklikte iki yer geçer: yerleşik
  primitifin sabit argümanı (`builtin_inst_info`) ve `prev(x, N)`'nin
  sayısı (`prev_depth`). Her biri ayrı bir committir ve ayrı geri alınır.
- Planın öteki on yeri bu değişikliğe girmedi; nedenleri ve ne zaman
  geçtikleri ADR-0183'tedir. #422'nin biçimlerine (`clog2`, `~`, `as`)
  ulaşan sekiz yer v0.2.0'da #422'nin kabulüyle aynı değişiklikte geçer;
  `part_select_from_value` fn kopyalarının kökünü, `for_bounds` sabit
  zincirinin derinlik sınırına dair kararı bekler.
- `const_eval_callers_tests` (YENİ): ortak değerlendiriciye
  (`volt_ast::const_eval`) başvuran ve üreticinin `eval_const`'ını çağıran
  her (dosya, fonksiyon) gerekçesi ve onu kaldıracak adımla bir listede
  durur; listede olmayan yeni bir çağıran ya da artık çağırmayan bir girdi
  testi düşürür. Aynı test, üreticinin testlerinde tablosuz çağrının
  (`CheckedTypes::default()`) yalnız `typed::defense`'in iç hata testinde
  kaldığını denetler.
- #422'nin bugün reddedilen 11 biçiminin tanısı ve satırı kilitli
  (`emitter_refusal_lock_tests`; YENİ `tests/ui/fail/4221`..`4229`, var
  olan `498` ve `600`). #422 düzeltildiğinde bu dosyaların beklenen
  çıktısı bilerek değişir.
- `multifile_emit_tests`'in iki testi sürücünün yolundan (`check_imports`,
  `analyze_unit`) tip denetimli üretir (`typed::emit_sources`).
- Tip denetimi primitifin kurala uymayan sabit argümanının
  (`AsyncDualPortRam<u8, 12>`) değerini de tabloya yazar; kural ihlali
  E2025 olarak kalır. Ön ucun reddettiği birim üreticiye verilmediği için
  çıktıyı etkilemez.

### Geliştirici notu — üreticinin testleri tip denetiminden geçer, tablosuz girişler kalktı (ADR-0185, 2026-12-19)

- `volt-sv-emit`'in tip denetimini atlayan girişleri (`emit`, `emit_full`,
  `emit_full_opts`) ve `EmitResult` kalktı. Üretici her yolda tip
  denetiminin tablosuyla kurulur (`Emitter::checked` artık seçimli değil);
  ADR-0141 Karar 5'in "varsayılan yok" kuralı her yolda geçerlidir. Bu
  girişleri yalnız crate'in kendi testleri kullanıyordu; sürücü, LSP ve
  öteki crate'ler `emit_unit`'i kullanmayı sürdürür.
- Testler `crates/volt-sv-emit/tests/typed` yardımcısına taşındı:
  `volt_hir::analyze` koşar, ön ucun hata vermediğini doğrular,
  `emit_unit`'i gerçek tabloyla çağırır (36 test dosyası). Ön ucun
  reddettiği girdiyle üreticinin savunmasını sınayan testler
  (ADR-0098 eki 2, ADR-0081 Karar 11) ayrı bir yardımcıdadır,
  `typed::defense`: reddi beklenen tanı koduyla doğrular, sonra gerçek
  tabloyla üretir (30 test; `src/inline/expand.rs`'in bütçe testi de).
  Kazara geçersiz girdi kullanan 9 testin girdisi, iddiası aynı kalarak
  düzeltildi.
- Kaldırılan üç test tablosuz yolu sınıyordu:
  `prev_emit_tests::without_the_type_checker_prev_has_no_width`
  (yerini `a_prev_argument_without_a_width_is_e2005_not_one_bit` tutar),
  `trit_emit_tests::without_the_table_a_trit_product_is_e2005` (sınadığı
  yol yok) ve `::without_the_table_a_trit_product_is_recognized_by_its_shape`
  (yerini `a_constant_copied_into_a_function_keeps_its_declared_type`
  tutar). `precedence_tests`'in taraması 722 durumun tip denetiminden
  geçen 554'ünü üretir; kalan 168'i bool ile tamsayının her tiplemede
  yanlış karışımıdır, ön uç onları reddeder.
- `is_trit_by_shape` (ADR-0185): tablolu yoldan ulaşılan tek kol, fn
  açılımının kopyaladığı global ad yolu, kalır ve tablolu bir testle
  sınanır. Çarpım, eksi, `if` ve match kolları kalktı; bu biçimler gelirse
  üretici iç hataya düşer, sessizce `false` demez.
- Ön ucun eksik kapsamı: `tests/ui/fail/7202_async_fifo_bad_depth.volt`
  ve `7203_async_ram_bad_depth.volt` (E2025), `7204_instance_used_before_its_let.volt`
  (E1002).
- Kullanıcıya görünen bir şey değişmedi. main'in (2c6e9a0a) ve dalın
  ikilisi 1 200 girdide `volt check --format json` ve `volt build
  --single-file --emit=sva,sdc,xdc,rust,c,regmap` ile koştu: çıkış
  kodları, stdout, stderr ve üretilen 1 428 dosya bayt bayt aynı (süre
  alanları dışında). Sabit gölgesinin sayıları aynı.

### Geliştirici notu — sabit tablosu blok içi `for`'un her yinelemesindeki değeri taşır (#644, ADR-0182, 2026-12-19)

- Tip denetiminin sabit değer tablosu (`CheckedTypes`) `comb` ve `on`
  içindeki `for`'un döngü değişkenini okuyan ifadenin değerini her
  yineleme için taşır. Anahtar ifade ve yineleme zinciridir: dıştan içe
  (değişkenin bildirim konumu, değer), ifadenin okuduğu açık döngüler.
  Zinciri `volt_ast::checked::LoopChain::of` kurar; tip denetimi ve SV
  üreticisinin sabit gölgesi yalnız onu çağırır. Okuma
  `CheckedTypes::const_value_in`'dir; düz tablonun (`const_value`) anahtarı
  değişmedi. Üretici tablodan okumuyor; dil, tanılar ve üretilen dosyalar
  değişmedi.
- Sabit gölgesi (`crates/volt-driver/tests/const_shadow_tests.rs`): bilinen
  boşluk 297'den 0'a indi, uyuşan karşılaştırma 3 697'den 3 994'e çıktı;
  (a), (b1), (b2), (c) ve kökü olmayan kopya aynı (0, 0, 143, 2, 462).
  Bilinen boşluk artık katıdır: tek bir okuma testi düşürür. Derlem
  dışındaki biçimler (iç içe iki ve üç `for`, sınırı `const` olan `for`,
  gölgelenen döngü değişkeni) `LOOP_FORMS`'ta; zincirin birim testleri
  `crates/volt-ast/tests/loop_chain_tests.rs`'te, tip denetiminin elle
  hesaplanmış değerleri `crates/volt-hir/tests/const_table_loop_tests.rs`'te.
- Çıktı karşılaştırması: main'in (7a2fbed2) ve dalın ikilisi 1 116 girdide
  `volt check --format json` ve `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap` ile koştu: çıkış kodları, stdout,
  stderr ve üretilen 1 465 dosya bayt bayt aynı (süre alanları dışında).
- Kayıt sıkıdır (#736): zincirin değişkenleri ifade başına bir kez, kayıt
  yalnız değerlerdir (`LoopConsts`); tablonun tek kopyası vardır,
  `CheckedTypes` onu paylaşır. Bileşim bütçesinin (65 535) sınırında,
  gövdesi 20 satırlık yapay bir kümede `volt check` main'de 5,04 s ve
  379 MiB, bu dalda 6,14 s ve 455 MiB kullanıyor (ilk sürüm 11,0 s ve
  1 239 MiB); tablo 2,64 milyon kayıt için 73 MiB tutuyor. Derlemdeki en
  büyük tepe bellek main'le aynı (13,7 MiB).
- ADR-0171'in statüsü "Kabul edildi" (bakımcı kararı, 2026-12-19).

## [0.1.22] - 2026-12-18

### Behavior changes

- **Davranış değişikliği.** Bir modül örneğinin `inout` ya da `opendrain`
  portunu alan erişimiyle okumak E1009'dur (#719; yanlış tanı düzeltmesi,
  ADR-0100; #218'deki giriş portu kararıyla aynı düzen). Çift yönlü port,
  örnek literalinde ona bağlanan ağdır; örneğin `<örnek>_<port>` teli
  yoktur (ADR-0051, sv-mapping §17). 0.1.21 `let s = Sub { q: pad }`
  sonrası `p = s.q` yazımını `volt check` ve `volt build`'den geçiriyor,
  SystemVerilog'a `assign p = s_q;` yazıyordu: `s_q` bildirilmediği için
  Verilator dosyayı reddediyordu. Şimdi `volt check` E1009 verir ("inout
  port 'q' of 'Sub' cannot be read via field access"); help bağlı ağı
  okumayı anlatır. Makine önerisi yoktur: bağlı ağı okumak (`p = pad`)
  o ağın W3007'sini bir kez daha verir. Çıkış portunu okumak ve çift
  yönlü portu bağlamak değişmedi. Kimi etkiler: örneğin çift yönlü
  portunu okuyan tasarımlar; ürettikleri SystemVerilog zaten
  derlenmiyordu. Yapılacak: bağladığınız ağı okuyun (`p = pad`).
- **Davranış değişikliği.** Generic bir modülle aynı adı taşıyan `fn`,
  `const`, `struct`, `enum`, `type` ya da `domain` ikinci tanımında E1003
  alır (#720; yanlış tanı düzeltmesi, ADR-0100; name-resolution.md §2,
  §6: kök kapsamda modüller, fonksiyonlar, sabitler, tipler ve domain'ler
  tek ad alanındadır). 0.1.21 generic modül örneklendiğinde bu çiftleri
  tanısız kabul ediyordu (`domain` ile yalnız W3004); generic olmayan
  modülün yanında aynı çift zaten E1003 alıyordu. Kimi etkiler: generic
  modülüyle aynı adlı bir öğe tanımlayan tasarımlar; üretilen donanım
  doğruydu. Yapılacak: ikisinden birine başka bir ad verin.
- **Davranış değişikliği.** Takma adla içe aktarılan bir enum'da E0014'ün
  (eksik `match` kolu), E2009'un (enum dönüşümü) ve desen tipindeki
  E2003'ün help'i enum'u dosyanın gördüğü adla yazar (#725; ADR-0181
  Karar 7). `use other::State as S` ile 0.1.21 "add an arm for each
  missing variant (State::Busy => <value>)" diyordu; `State` o dosyada
  görünmez. Şimdi help `S::Busy`, `S as u2` ve `S::A` yazar; ileti enum'u
  tanımındaki adıyla anmaya devam eder. Kimi etkiler: yalnız help metni;
  tanı kodları ve konumları değişmedi.
- **Davranış değişikliği.** Testte takma adla içe aktarılan sabit, aynı
  testte sabitin gerçek adını taşıyan bir `let` varken de içe aktarılan
  sabittir (#726; ADR-0181). `use other::N as K` ve `let N = 5;` ile
  0.1.21 `K`'yi okuyan her satıra E8506 ("'K' is not defined in this
  test") veriyordu; şimdi `K` sabitin değerini okur, `N` testin `let`'idir.
  Takma adı taşıyan `let K` ise takma adı gölgelemeye devam eder. Kimi
  etkiler: bu testler artık derlenir ve koşar. Yapılacak: hiçbir şey.
- **Davranış değişikliği.** Bir struct sabitiyle aynı adı taşıyan, struct
  olmayan port, `wire`, `reg` ya da `let` her okunduğu yerde kendisidir
  (#724; sessiz yanlış düzeltmesi, ADR-0100; name-resolution.md §6,
  ADR-0181). 0.1.21'in struct indirgemesi adın modülde bir struct sinyali
  olup olmadığına bakıyor, değilse aynı adlı struct sabitini alıyordu:
  `const X : P = P { a: 1, b: 2 }` (iki `u8` alan) ve `in X : u16` ile
  `y = X as u16` SystemVerilog'a `assign y = {8'd1, 8'd2};` olarak
  yazılıyor, Verilator'da her girişte 258 veriyordu (`X = 300` için 300
  beklenir); tek işaret W1002 uyarısıydı. Örnek bağlamasında
  (`Sub { a: X as u16 }`) da sabit bağlanıyordu. Karşılaştırma
  (`X == c`), tipsiz `let q = X`, `as` altındaki `if` kolu ve porttaki
  sözleşme (`requires: X != 3`, `assert: prev(X) != 3`) ise yanlış bir
  E0003 ("this struct 'P' value expression") alıyordu; şimdi derlenir.
  Blok `let`'i, fonksiyon parametresi ve yereli, örnek ve örneğin portu
  etkilenmiyordu. Kimi etkiler: yerelinin adı bir struct sabitiyle aynı
  olan (W1002) tasarımlar; adı `as` ile okuyanların ürettiği donanım
  değişir. Ne yapmalı: hiçbir şey; yanlış değere göre ayarlanmış bir test
  varsa beklenen değerini düzeltin.

### Geliştirici notu — #720 için seeded-bug türü

- `names.fn-named-like-generic-module` (E1003) her generic modülün adıyla
  dosya sonuna bir `fn` ekleyen mutantlar üretir: 27 mutant, hepsi
  yakalanır.

### Geliştirici notu — sabit tablosunun üç eksiği, (b1) katı (#632, ADR-0171, 2026-12-17)

- Tip denetiminin sabit değer tablosu (`CheckedTypes::const_value`) SV
  üreticisinin katladığı her sabit değeri taşır. Üç eksik kapandı
  (`volt-hir`; üretici değişmedi):
  - `~`'nin işleneninin tipi bildirildiğinde yalnız o `~` ve ataları
    yeniden değerlendirilir; `~K[7:6]`'nın seçim sınırları (`7`, `6`)
    tablodan silinmez;
  - değerlendirilen sabit `if`/`match`'in alınmayan kolundaki literal
    (`else { P { a: 0 } }`'ın `0`'ı) ve literal aritmetiği değerini taşır;
    kol değerlendirilmez, tanı yoktur;
  - `as`'ın kaynağındaki literal aritmetiği (`(3 + 4) as u8`) ve alt
    ifadeleri değerini taşır.
- Sabit gölgesi (`crates/volt-driver/tests/const_shadow_tests.rs`): (b1)
  19'dan 0'a indi, uyuşan karşılaştırma 3 678'den 3 697'ye çıktı; (a),
  (b2), bilinen boşluk ve kökü olmayan kopya aynı (0, 143, 297, 462).
  (b1) artık katıdır: tek bir okuma testi düşürür. Üç eksiğin birim
  testleri `crates/volt-hir/tests/const_table_gaps_tests.rs`'tedir.
- Çıktı karşılaştırması: main'in (296bd952) ve dalın ikilisi 1 120 girdide
  (examples, templates, kitabın 33 `volt` bloğu, `tests/ui`,
  `tests/real_bugs`, `tests/fixtures`) `volt check --format json` ve
  `volt build --single-file --emit=sva,sdc,xdc,rust,c,regmap` ile koştu:
  çıkış kodları, stdout, stderr ve üretilen 1 463 dosya bayt bayt aynı
  (süre alanları ve başlıktaki commit kısaltması dışında).

## [0.1.21] - 2026-12-17

### Behavior changes

- **Davranış değişikliği.** Bir modül örneğinin giriş portunu alan
  erişimiyle okumak E1009'dur (#218; yanlış tanı düzeltmesi, ADR-0100).
  0.1.20 `let s = Sub { x: a }` sonrası `p = s.x` yazımını kabul ediyor,
  SystemVerilog'a `assign p = s_x;` yazıyordu: `s_x` hiçbir yerde
  bildirilmediği için `volt check` ve `volt build` temiz bitiyor,
  Verilator dosyayı reddediyordu. Aynısı `s.x[i]`, `s.x[3:0]`, struct
  portun alanı (`s.p.hi`), `if` ve `match` kolu, fn argümanı, `on` bloğu,
  başka bir örneğin bağlaması, generic modülün ve `extern module`'ün
  örneği için de geçerliydi; `if s.x == 3` ve `let t = s.x` ise yanıltıcı
  bir E2005 alıyordu. Şimdi hepsi, yerleşik primitifin giriş portundaki
  iletiyle, E1009 alır ("input port 'x' of 'Sub' cannot be read via field
  access"). Çıkış portunu okumak (`s.y`) ve girişi bağlamak değişmedi.
  Kimi etkiler: örneğin girişini okuyan tasarımlar; bunların ürettiği
  SystemVerilog zaten derlenmiyordu. Yapılacak: bağladığınız değeri okuyun
  (`p = a`).
- **Davranış değişikliği.** Aynı adlı iki modülden biri ya da ikisi
  generic iken de ikinci tanım E1003 alır (#251; yanlış tanı düzeltmesi,
  ADR-0100; ADR-0042: birimin tek modül ad alanı vardır). 0.1.20 iki
  paketteki iki `M<const A : u32>` için örnekte "undefined name: 'M_8'"
  (E1001), generic ve generic olmayan çift için E2003 veriyordu; iki tanım
  aynı dosyadaysa `M<8>`'i tanısız derliyor, tanımlardan birini
  kullanıyordu. Şimdi bu ad açılmaz ve E1003 ikinci tanımı, öncekinin
  yeriyle birlikte gösterir; `extern module` da bir tanımdır. Kimi
  etkiler: aynı adlı iki modülü olan, en az biri generic birimler; aynı
  dosyadaki çift bugüne kadar derleniyordu. Yapılacak: modüllerden birine
  başka bir ad verin.

Depodaki derlemde (`git ls-files` içindeki 1173 `.volt` dosyası ve kitabın
33 `volt` bloğu; `volt check --format json`, `volt build --single-file
--emit=sva,sdc,xdc,rust,c,regmap`) bu iki değişiklik ve aşağıdaki düzeltme
hiçbir tanıyı, çıktıyı ve çıkış kodunu değiştirmedi.

- **Davranış değişikliği.** Takma adla içe aktarılan öğe (`use other::X as
  J`) derleyicinin her geçidinde gerçek öğedir (#161; sessiz yanlış
  düzeltmesi, ADR-0100; ADR-0181). 0.1.20 öğeyi ad çözümlemeden sonra
  yazılan adla arıyordu:
  - değer konumundaki sabit (`y = J`) SystemVerilog'a `assign y = J;`
    diye, orada olmayan bir adla yazılıyordu; `volt build` çıkış 0
    veriyor, hata Verilator'da görülüyordu;
  - genişlikte ya da dizi uzunluğunda kullanılan sabit E2005, fn, struct,
    enum, tip, modül ve `extern` E0003, generic modül E2021, saat alanı
    E3002 alıyordu; test bloğu takma adlı modülü ve sabiti bulamıyordu
    (E8501, E8506).

  Şimdi takma adla yazılan tasarım, gerçek adla yazılanın tanılarını,
  SystemVerilog'unu, SVA'sını ve SDC/XDC kısıtlarını verir; gerçek adı
  taşıyan bir port, `let` ya da parametre takma adı yakalamaz. Öğe türü,
  kullanım ifadesi, kullanım yeri ve aynı adlı yerelin birleşimlerinden
  gerçek adla derlenen 3279'unda çıktı aynıdır. Kimi etkiler: `as` ile
  içe aktaran dosyalar. Ne yapmalı: hiçbir şey; takma addan kaçınmak için
  yazılmış `as`'sız içe aktarmalar da geçerli kalır. Gerçek adla
  reddedilen bir kullanım artık takma adla da reddedilir. Takma adlı bir
  sabit ile aynı gerçek adı taşıyan bir sinyal aynı modülde `sync()`'ten
  geçiyorsa sabitin register'ları `sync_X_2_stage0` adını alır.
- **Davranış değişikliği.** `sync()` ve `sync3()` sabit bir kaynağı
  değeriyle yazar (#718; sessiz yanlış düzeltmesi, ADR-0100; ADR-0181).
  0.1.20 `y = sync(K, clk)` için (`const K : bool = true`) SystemVerilog'a
  `sync_K_stage0 <= K;` yazıyordu: `K` orada bildirilmediğinden `volt
  build` çıkış 0 veriyor, Verilator dosyayı reddediyordu; `let s = sync(K,
  clk)` yanlış bir E2005 alıyordu. Şimdi ikisi de derlenir ve ilk aşama
  `1'd1` alır. Çıkış reset'ten hemen sonra sabitin değeri değildir:
  aşamalar reset'te 0 alır, `rst` bırakıldıktan sonra `sync`'in çıkışı
  4., `sync3`'ünki 5. saat kenarında sabitin değerine geçer. Kimi etkiler:
  `sync()`'e sabit veren tasarımlar. Ne yapmalı: hiçbir şey; sabit bir
  saat alanına ait olmadığından `y = K` yazmak da yeterlidir.
- **Davranış değişikliği.** Fonksiyon argümanının tipi aynı adlı başka bir
  bildirimden alınmaz (#722; sessiz yanlış düzeltmesi, ADR-0100). Bir kök
  sabitle aynı adı taşıyan, tipi yazılmamış `let` ya da struct `reg`
  fonksiyona verildiğinde 0.1.20 onu sabitin tipinde sayıyor ve
  parametrenin tipine genişletmiyordu: `const X : u8` varken 5 bitlik `let
  X` için `inv(X)` 254 yerine 30 veriyordu, tanısız. Ters yönü de vardı:
  fonksiyon gövdesinde başka bir fonksiyona verilen u8 sabit, çağıran
  modülde aynı adlı bir u16 port varsa genişletilmiyordu (65528 yerine
  248). Şimdi her argüman kendi tipiyle okunur. Kimi etkiler: yerelinin ya
  da portunun adı bir kök sabitle aynı olan (W1002) tasarımlar;
  ürettikleri donanım değişir. Ne yapmalı: hiçbir şey; yanlış değere göre
  ayarlanmış bir test varsa beklenen değerini düzeltin.
- **Davranış değişikliği.** Bir struct'ın ya da açılan bir portun ürettiği
  düz ad ile kaynakta yazılan aynı ad artık karışmaz (#154; sessiz yanlış
  düzeltmesi, ADR-0100). `let p : S` (alanı `x`) SystemVerilog'da `p_x`
  olur; 0.1.20'de aynı blokta `p_x` adlı portu, sinyali, döngü değişkenini
  ya da kök sabiti okuyan ifade tanısız biçimde yerelin alanını
  okuyordu. Ters yönü de vardı: blokta `let aw_addr` varken bundle
  portunun `aw.addr`'ı, `let mmio_control` varken
  `regs.control.enable`, `let rx_valid` varken `rx.fired`, `let dq_oe`
  varken `dq.driving`, pipeline'da `let a_x_r` varken önceki aşamanın `x`
  değeri yerelin değerini veriyordu; gövdesi bir struct sabitini okuyan
  fonksiyon da çağıran modülün aynı adlı struct sinyalini okuyordu. Porta
  yazan `aw.ack = …` ise `let aw_ack` varken yanlış bir E4001 ve E4002
  alıyordu. Şimdi her ad kendi bildirimine bağlanır; SystemVerilog'da çakışan yerelin
  adı `p_x_2` olur (sv-mapping.md §19), portların adı değişmez.
  Gölgeleme uyarısı W1002 eskisi gibi verilir. Kimi etkiler: blok
  yerelinin adı (ya da `<yerel>_<alan>`) böyle bir düz adla aynı olan
  tasarımlar; ürettikleri donanım değişir. Ne yapmalı: hiçbir şey;
  yanlış değere göre ayarlanmış bir test varsa beklenen değerini
  düzeltin. Böyle bir pipeline'da yerel ile aşama değerini birleştiren
  ifade, iki değerin yaşı gerçekten farklıysa artık E5010 alır; eskiden
  ikisi de aynı register'ı okuduğu için derleniyordu.
- **Davranış değişikliği.** Bir modülde aynı adlı iki blok `let`'inin struct
  tipleri farklıysa her biri kendi tipini kullanır (#714; sessiz yanlış
  düzeltmesi, ADR-0100). 0.1.20 struct tipini modül boyunca ada göre
  tutuyordu: iki `comb` bloğunda ya da bir `if`'in iki kolunda `let p :
  S` ve `let p : T` varsa ikisi de son tipi alıyordu. Alan sırası ters iki
  struct'ta `p as u8` 0x95 yerine 0x59, işareti farklı iki struct'ta
  karşılaştırma ters sonuç, genişliği farklı iki struct'ta kesilmiş değer
  veriyordu, tanısız. Aynı nedenle doğru tasarımlar reddediliyordu: bir
  struct sinyalini gölgeleyen düz `let` ya da döngü değişkeni E0003
  alıyordu, şimdi derlenir. Kimi etkiler: bir adı iki struct tipiyle
  kullanan modüller. Ne yapmalı: hiçbir şey.
- **Davranış değişikliği.** Bundle portunun (`struct port`, `Handshake<T>`,
  bundle dizisi) adını ya da `@mmio` modülünde `regs` adını modül
  kapsamında ikinci kez bildiren `let`, `reg`, `wire`, örnek ya da port
  artık E1003 alır (#155, name-resolution.md §6). 0.1.20 bunu tanısız
  derliyordu ve ad bir yerde portu, başka yerde ikinci bildirimi
  gösteriyordu. Kimi etkiler: `in aw : Req` ile `let aw = …`'i aynı
  modülde bildiren tasarımlar. Ne yapmalı: ikinci bildirime başka bir ad
  verin. Blok içindeki `let aw` gölgelemedir (W1002), hata değildir;
  `@mmio`'nun ürettiği AXI portlarının adları (`aw`, `w`, `b`, `ar`, `r`)
  kullanıcı sinyallerine açık kalır.

### Düzeltilen — genişleyen ifadenin `~`'si dar bağlamda bir kez kesilir (#627)

- `x & ~(v * w)` gibi, `~`'nin genişliği büyüyen bir toplamın ya da
  çarpımın üzerinde ve kendisinden dar bir bağlamda olduğu ifadelerde,
  işlenenlerden biri daraltan bir dönüşümse (parantezli ifadenin parça
  seçimi, `as` zinciri, blok içinde açılan fn'in `let`'i) üretici iki
  dönüşüm yazıyordu: `x & 11'(22'(~(11'((b | d) >> 6) * (y >> n))))`.
  İçteki geniş dönüşüm 11 bitlik işleneni 22 bitlik bağlama sokuyor,
  Verilator `WIDTHEXPAND` uyarısı verip `volt test`'i durduruyordu
  (0.1.14–0.1.20; gece fark testinin bulgusu). Şimdi yalnız bağlamın
  genişliğindeki dönüşüm yazılır: `x & 11'(~(...))`. Değer aynıdır:
  Verilator 5.054'te 37 çıkış, 200.000'er girdi vektöründe 0.1.20'nin
  çıktısıyla karşılaştırıldı. Üretilen SystemVerilog'un metni bu
  biçimlerde değişir; yapılacak bir şey yoktur, parça seçimini ya da `as`
  zincirini ayrı bir `let`'e alma geçici çözümü artık gerekmez.

### Geliştirici notu — ad hataları için seeded-bug türleri (#218, #251)

- `names.read-instance-input` (E1009) örneğin bir giriş portunu okuyan,
  `names.duplicate-generic-module` (E1003) generic modülü ikinci kez
  tanımlayan mutantlar üretir: 107 ve 27 mutant, hepsi yakalanır.

## [0.1.20] - 2026-12-15

### Behavior changes

- **Davranış değişikliği.** Daha geniş bir hedefe yazılan değer, üretilen
  SystemVerilog'da her yazma yerinde kendi genişliğinde hesaplanır, sonra
  genişletilir (#686, #687, #689; sessiz yanlış düzeltmesi, ADR-0100;
  ADR-0175). Kaydırma ve `~` işlenenin tipindedir, genişlemez
  (type-inference.md §3.3, §3.4); aynı işaretli dar değer, tipi yazılmış
  hedefe örtük genişler (§5, ADR-0041). 0.1.19 bu kuralı atamada, `let`'te
  ve kullanıcı modülünün port bağlamasında uyguluyordu, ama şu yerlerde
  ifadeyi çıplak yazıyordu ve SystemVerilog onu hedefin genişliğinde
  hesaplıyordu:
  - yerleşik primitifin veri girişi (SyncFifo, AsyncFifo, Ram,
    DualPortRam, AsyncDualPortRam, HandshakeSync, ShiftRegister):
    `wr_data: a << 4` (`a : u8`, öğe `u12`) `a = 0xFF` için `0x0F0`
    yerine `0xFF0` saklıyordu, tanısız; `~a` `0x000` yerine `0xF00`
    (bu ve aşağıdakilerin çoğu Verilator'da `WIDTHEXPAND` uyarısıyla,
    `volt test` bu yüzden duruyordu; `a << 4` uyarısız geçiyordu);
  - primitife verilen struct değerinin alanı: alanından dar bir değer
    (`SQ { y: n, x: a }`, `x : u12`, `a : u8`) öteki alanları kaydırıyordu
    (`y` 10 yerine 0 okunuyordu);
  - register'ın reset değeri: `reg r : u12 = K << 4` (`K : u8 = 0xFF`)
    `0x0F0` yerine `0xFF0`'a sıfırlanıyordu; dizi register'ının reset
    değerinin elemanları (`[K << 4; 2]`, `[K << 4, ~K]`) da;
  - dizi literalinin elemanı: `r <= [a << 4, ~a]` (`r : [u12; 2]`);
  - kontratlarda `--emit=sva` biçiminde `prev()`'in argümanı: `prev(x - y)
    + w == v` içinde çıkarma `prev()`'in dokuz biti yerine dış toplamın
    on bitinde yapılıyordu (`volt test` ve `volt verify`'ın yardımcı
    register biçimi doğruydu).
  Şimdi bunların her biri `direct = a << 4` atamasıyla aynı değeri verir
  ve Verilator uyarı vermez. En üstte hedefe itilen aritmetik (`a + b`,
  `a - b`, `-s`) bu yerlerde zaten doğruydu, değişmedi; adres girişleri
  `bits<N>`'dir, etkilenmez. Depodaki 644 girdilik derlemde (examples,
  templates, demo, kitabın 33 `volt` bloğu, `tests/ui/pass`,
  `tests/ui/multifile`, `tests/real_bugs`, `tests/fixtures`; `volt check
  --format json`, `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap`) hiçbir tanı, çıktı ve çıkış kodu
  değişmedi. Kimi etkiler: bu yerlerden birine hedeften dar bir kaydırma,
  `~` ya da bunları içeren bir ifade yazan tasarımlar; 0.1.19'un ürettiği
  donanım kaynağın söylediğinden farklı bir değer saklıyordu. Yapılacak:
  yeniden derleyin. Değeri önce hedefin tipinde bir `let`'e alma ya da
  `as` ile genişletme (`let v : u12 = a << 4`) geçici çözümü artık
  gerekmez; yerinde kalması zararsızdır.
- **Davranış değişikliği.** Tipi bir takma adla yazılan generic Trit
  parametresi (`type W = Trit`, `module M<const S : W>`) artık Trit
  tiplenir (#484; sessiz yanlış düzeltmesi, ADR-0100; ADR-0176,
  type-inference.md §3.2: `Trit` bildirilen parametre okunduğu her yerde
  Trit'tir). 0.1.19 takma adı izlemiyor, S'yi tamsayı literali sayıyordu:
  `M<1>` içinde `z : i2 = -2` ile `(-S * z) as i12` +2 veriyordu (`const
  S : Trit` ile ve bir Trit sinyaliyle -2), `(-S * x) < 0` ve tipsiz `let
  q = -S * x` de yanlış değer veriyordu; `x[S]` ve `y = S` (y : i8)
  tanısız derleniyordu, küme dışı argüman (`M<2>`) `E2011` yerine `W2010`
  alıyordu. Öte yandan `match S { … }` `E2005`, `let ls = S` sonra `-ls *
  z` `E2001` ile reddediliyordu. Şimdi takma adlı (ve takma ad zinciriyle
  bildirilen, `type V = W`) parametre `const S : Trit` ile aynı tiplenir,
  aynı değeri ve aynı tanıları verir (Verilator 5.054'te on biçim, dört
  şablon: 40 testin 40'ı; 0.1.19'da 12'si düşüyordu). Kimi etkiler:
  generic Trit parametresini bir takma adla bildiren tasarımlar; bunların
  S'li çarpımının değeri köşe girdide (iN'in en küçük değeri) değişir,
  S'yi indeks ya da tamsayı olarak kullanan satırları `E2003` alır.
  Yapılacak: `E2003` alan satırda Trit'i help'in gösterdiği gibi
  dönüştürmek (`S as i8`); geniş sonuç isteyen çarpımda işleneni
  genişletmek (`-S * (z as i12)`).
- **Davranış değişikliği.** Generic `const S : Trit` parametresi modül
  düzeyi `for` gövdesinde de Trit tiplenir (#697; sessiz yanlış
  düzeltmesi, ADR-0100; ADR-0176). 0.1.19'da modül düzeyi `for` ve iç içe
  `for` gövdesindeki S tamsayı literaliydi (döngü açılımı gövdeyi yeniden
  klonlarken literalin bildirilen tipini taşımıyordu): `Taps<2, 1>`
  içinde `for i in 0..N { ms[i] = (-S * z) as i12 }` z = -2 ile +2
  veriyordu, aynı ifade döngünün dışında ve `comb`/`on` içindeki `for`'da
  -2; döngü gövdesinde `u[S]`, `ys[i] = S` (i8) ve `u[S + 1]` tanısız
  derleniyordu, `S * 2` `E2011` almıyordu. Şimdi döngü gövdesindeki S
  dışındakiyle aynı tiplenir ve aynı değeri verir; açılım `S + 1`'i
  tamsayı literaline katlamaz (Trit toplamı, i3). Tipi bir tamsayı tipinin
  takma adı olan parametrenin (`type B = u8`, `const K : B`) `for`
  gövdesindeki literal aritmetiği de artık katlanmaz; bu yüzden bazı
  ifadelerin SV metni 0.1.19'dan bir parantezle ayrılabilir (ör. `u >> (K
  + 1)` için `u >> (6)`); değer aynıdır ve metin aynı ifadenin `for`
  dışındaki metniyle aynıdır. Kimi etkiler: generic
  Trit parametresini modül düzeyi `for` gövdesinde okuyan tasarımlar:
  çarpımın değeri köşe girdide değişir, S'yi indeks ya da tamsayı olarak
  kullanan satır `E2003`, küme dışı sabitle işlem `E2011` alır.
  Yapılacak: yukarıdaki maddedeki gibi (`S as i8`; işleneni genişletmek).
- **Davranış değişikliği.** Gövdesi parametreyi okumayan modülde generic
  Trit parametresinin {-1, 0, +1} dışındaki argümanı `E2011` alır (#485;
  yanlış tanı düzeltmesi, ADR-0100; ADR-0176, type-inference.md §3.2:
  "kümenin dışındaki argüman Trit bağlamındaki literal gibi E2011 alır").
  0.1.19 değeri yalnız S'nin okunduğu yerde denetliyordu: `module G<const
  S : Trit> { … }` S'yi okumuyorsa `G<2>` ve `G<-2>` tanısız derleniyordu.
  Şimdi tanı argümanın konumundadır ("Trit literal must be {-1, 0, +1}",
  "2 is not in this set"), monomorfu adlandıran her örneklemede bir kez.
  S'yi okuyan modülde tanı önceki gibi okunduğu yerdedir, ikinci bir tanı
  eklenmez. Kimi etkiler: kullanılmayan bir Trit parametresine küme dışı
  argüman veren tasarımlar. Yapılacak: argümanı -1, 0 ya da 1 yapmak.
- **Davranış değişikliği.** Örneklenen bir generic modülün parametre
  tipindeki tanımsız ad `E1001` alır (ADR-0176; yanlış tanı düzeltmesi,
  ADR-0100). 0.1.19'da `module M<const S : Missing>` yalnız hiç
  örneklenmediğinde `E1001` alıyordu; `M<1>` yazılınca şablon öğe
  listesinden çıkıyor, parametre tipi hiç çözülmüyor ve tasarım tanısız
  derleniyordu. Şimdi örneklenen şablon da aynı konumda aynı `E1001`'i
  alır (birden çok monomorfun tanısı tek tanıya katlanır). Kimi etkiler:
  generic parametresinin tipinde yazım hatası ya da tanımsız ad olan ve
  o modülü örnekleyen tasarımlar. Yapılacak: tipi düzeltmek (`u32`,
  `Trit`, tanımlı bir takma ad).
- **Davranış değişikliği.** Büyüklüğü `i128`'e sığmayan negatif generic
  argüman `E2008` yerine `E2010` alır (#485; yanlış tanı düzeltmesi,
  ADR-0100; ADR-0176, sv-mapping.md §9: argüman parametrenin tipine
  sığmalıdır). 0.1.19 `-K` argümanını `i128` ile değerlendiriyordu: `const
  K : i8` için `M<-170141183460469231731687303715884105728>` (-2^127)
  ve daha küçükleri "sabit değil" (`E2008`) sayılıyordu, oysa argüman bir
  sabittir ve tipe sığmamaktadır; `sint<128>` parametresinin en küçük
  değeri -2^127 de reddediliyordu. Şimdi `-K` (K bir literal) işaret ve
  büyüklük olarak okunur: tipe sığmayan `E2010` alır ("minimum -128"),
  `sint<128>`'e -2^127 kabul edilir. Aritmetikle yazılan argüman (`M<0 -
  K>`, K `i128`'e sığmıyor) `E2008` kalır. Kimi etkiler: tanının koduna
  bakan betikler; kabul edilen hiçbir girdi reddedilmez.
- Yukarıdaki beş maddenin taraması: depodaki 625 girdilik derlemde
  (examples, templates, demo, kitabın 33 `volt` bloğu, `tests/ui/pass`,
  `tests/real_bugs`, `tests/fixtures`; `volt check --format json`, `volt
  build --single-file --emit=sva,sdc,xdc,rust,c,regmap`; 0.1.19 ikilisi
  ile bu değişikliğin ikilisi) dört girdi farklıdır ve dördü de bu
  değişikliğin eklediği dosyalardır (#484 ve #697'nin yeniden üretimleri
  ve `tests/ui/pass` örnekleri). Var olan 621 girdinin tanıları, çıkış
  kodları ve üretilen dosyaları bayt bayt aynıdır: depoda takma adla
  bildirilen ya da modül düzeyi `for` gövdesinde okunan bir generic Trit
  parametresi, kullanılmayan parametreye küme dışı argüman ve tanımsız
  parametre tipi yoktu.
- **Davranış değişikliği.** SystemVerilog üreticisi bir ifadenin `Trit`
  olduğunu tip denetiminin cevabından okur, ifadenin biçiminden tahmin
  etmez (#467; sessiz yanlış düzeltmesi, ADR-0100; ADR-0178). `Trit * iN`
  bir `iN`'dir ve çarpansız seçiciyle yazılır (type-inference.md §3.3,
  ADR-0062); `-(iN)` bir `i(N+1)`'dir (§3.4). 0.1.19 şu değerleri `Trit`
  olarak tanımıyor, iki bitlik tam sayı sayıyordu:
  - bir örneğin `Trit` çıkışı (`c.t`), dizi çıkışının elemanı
    (`c.ts[1]`) ve struct çıkışının alanı (`c.w.t`);
  - yerleşik primitifin `Trit` çıkışı (`ShiftRegister<Trit, N>.data_out`,
    `SyncFifo<Trit, N>.rd_data`);
  - `as Trit` dönüşümünün sonucu;
  - struct sabitinin `Trit` alanı (`KW.t`);
  - bunlardan birini tutan tipsiz `let`, `comb` ya da `on` bloğunun
    yereli, `if` kolu ve fonksiyon argümanı.

  Tipsiz bir `let`'te `-(E * x)`, `x : i8`, 9 yerine 8 bit bildiriliyor
  ve çarpım `*` ile yazılıyordu: x = -128 ve t = +1 ya da -1 iken üretilen
  donanım +128 yerine -128 veriyordu, tanı yoktu (Verilator'da ölçüldü:
  aynı test 0.1.19'da 384 okur, bu sürümde 128). Bu sürümde tel 9 bittir
  ve çarpım seçicidir; değer yalnız `x`'in en küçük değerinde değişir,
  öteki girişlerde aynıdır. Bildirilmiş bir `Trit` adı (port, `wire`,
  `reg`, tipli `let`, struct alanı, dizi elemanı, fonksiyon parametresi)
  zaten tanınıyordu, değişmedi. Kimi etkiler: yukarıdaki değerlerden
  birinin çarpımını ya da eksisini tipsiz bir `let`'e, bir `comb`/`on`
  yereline ya da bir fonksiyon gövdesine yazan tasarımlar. Yapılacak:
  yeniden derleyin. `let n : i9 = -(c.t * x)` gibi tipi yazılmış `let`
  geçici çözümü artık gerekmez; yerinde kalması zararsızdır. Tanı, yazım
  ve seçenek değişmedi.
- **Davranış değişikliği.** Paketlenmiş bir diziye yazılan dizi literali,
  elemanlarını yazıldıkları sırayla yerine koyar: i. öğe i. elemandır
  (#135; sessiz yanlış düzeltmesi, ADR-0100; ADR-0179). Dizi tipli port,
  dizi tipli `wire` ve struct'ın dizi alanı paketlenmiş vektördür, eleman 0
  alt bitlerdedir (ADR-0056). 0.1.19 bunlara yazılan `[a, b]` ve `[v; N]`
  literalini dizi register'ının biçimiyle (`'{a, b}`, `'{default: v}`)
  yazıyordu:
  - bir bitlik elemanlarda (`bool`, `u1`) sıra ters çıkıyordu, tanı yoktu:
    `out led : [bool; 4]`, `led = [true, false, false, false]` led[0]
    yerine led[3]'ü 1 yapıyordu; `if` ve `match` kolundaki `[x; N]` de
    yanlış değer verebiliyordu;
  - daha geniş elemanlarda (`u8`, `i8`, `Trit`, ...) `volt check` ve `volt
    build` geçiyor, `volt test` Verilator'da duruyordu ("Assignment
    pattern missed initializing elements", `WIDTHTRUNC`).

  Şimdi liste literali `{b, a}`, tekrar literali `{N{v}}` yazılır ve her
  eleman eleman tipinin genişliğindedir. Kural paketlenmiş hedefin yazıldığı
  her yerde aynıdır: atama, `comb` bloğu, `if` ve `match` kolu, çocuk
  modülün dizi portu, struct'ın dizi alanı (struct register'ının alanı ve
  reset değeri dahil). Dizi register'ı (`reg r : [T; N]`) zaten doğruydu,
  çıktısı değişmedi. Kimi etkiler: bir bitlik elemanlı liste literalini bir
  porta, tele ya da çocuk portuna yazan tasarımlar; ürettikleri donanımda
  elemanların sırası değişir ve kaynağın söylediği olur. Yapılacak:
  yeniden derleyin. Ters sırayı dengelemek için literali tersten yazdıysanız
  ya da okuyan tarafta indeksi çevirdiyseniz bunu geri alın. Elemanları tek
  tek atama (`comb { xs[0] = x0  xs[1] = x1 }`) geçici çözümü artık
  gerekmez; yerinde kalması zararsızdır. Depodaki 1203 girdilik derlemde
  hiçbir çıktı değişmedi. Tanı, yazım ve seçenek değişmedi.

### Düzeltilen — ayrıştırma süresi modül sayısıyla doğrusal büyür (#691)

- Birim sonu açılım geçişleri (`@mmio`, monomorfizasyon ile modül düzeyi
  `for` açılımı, bundle, çift yönlü port, otomatik kontrat) her modül
  için bir kapsam zinciri kurar; zincirin kök kapsamı (dosyadan görünen
  kök öğeler) her kuruluşta birimin bütün öğeleri gezilerek yeniden
  dolduruluyordu, modül başına yedi keze kadar. M modüllü bir birimde bu
  M² öğeye bakıştı. Kök kapsam artık geçiş ve dosya başına bir kez
  kurulur, zincirler onu paylaşır. 100 modüllü bir girdide kök kapsamlar
  için bakılan öğe sayısı 70 801'den 404'e iner (geçiş sayısı × öğe
  sayısı).
- Birim yükleyicisi (`volt check`, `volt build`, `volt test`, dil
  sunucusu) her dosyayı iki kez açıyordu: bir kez `use` satırlarını
  bulmak için, bir kez birim için. Keşif geçişi artık dosyanın öğelerini
  açılım zinciri olmadan okur; açılım dosya başına bir kez, birim
  ayrıştırmasında koşar. (Sözcük çözümleme ve öğe ayrıştırması hâlâ iki
  kez yapılır; ikisi de doğrusaldır: 1000 modülde 7 ms.)
- Ölçüm (Ryzen 9 8945H, Windows 11, rustc 1.95.0; aynı anda başka
  derlemeler koşuyordu, işlemci yükü %11-39; süreler 5 koşunun
  ortancası, önce ve sonra art arda ölçüldü):

  | Ölçüm | 0.1.19 | Şimdi |
  |---|---|---|
  | `parser/parse_10625_satir` benchmark'ı (625 modül) | 109 ms | 6,1 ms |
  | `volt check`, 100 bağımsız küçük modül | 27 ms | 20 ms |
  | `volt check`, 500 modül | 228 ms | 58 ms |
  | `volt check`, 1000 modül | 775 ms | 119 ms |
  | `volt check`, 3000 modül | 6197 ms | 435 ms |
  | `volt check`, 1000 modül ve onları zincirleyen üst modül | 1416 ms | 573 ms |
  | 1000 modülün süresi / 100 modülünki | 28,5 | 5,9 |
  | birim yükleme payı, 3000 modül | 4764 ms | 55 ms |

  Benchmark'ın 2026-09-03 tabanı 1,80 ms'ydi; o tarihten beri `parse`
  birim sonu açılım zincirini de koşar, kalan fark doğrusal iştir.
  Zincirli girdide kalan süre ayrıştırıcının dışındadır (#692).
  `crates/volt-syntax/benches/baseline.json` yeni sayılarla, makine,
  işletim sistemi ve Rust sürümüyle birlikte yenilendi.
- Büyümeyi süre ölçmeden yakalayan bir test eklendi
  (`the_root_scope_work_of_a_unit_grows_with_its_items_not_their_square`):
  yalnız test derlemesinde derlenen bir sayaç kök kapsam kurulurken
  bakılan öğeleri sayar; 100 ve 1000 modüllü girdide iş geçiş sayısı ×
  öğe sayısıdır. Test eski kodda düşer (70 801, beklenen 404).
- Tanıların ve üretilen dosyaların metni ve sırası değişmez: depodaki
  1072 girdilik derlemde (examples, templates, kitabın 33 `volt` bloğu,
  `tests/ui`, `tests/real_bugs`, `tests/fixtures`) ve sentetik
  girdilerde `volt check --format json` ile `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap` çıktıları 0.1.19 ikilisiyle bayt bayt
  karşılaştırıldı (çıkış kodu, stdout, stderr, üretilen 5795 dosya; iki
  süre alanı dışında); fark yok. İçe aktarma tanıları (`E1004`, `E1006`,
  `E1010`, `E1011`) aynı metin ve sırayla çıkar.

### Geliştirici notu — Trit'in kodlaması tek yerde, izin listesi testi (#436, 2026-12-14)

- Kullanıcıya görünen değişiklik yok: üretilen dosyalar, tanılar ve çıkış
  kodları aynı. ADR-0139 Aşama 1'in zemini (kodlama bilgisi tek yerde,
  §2).
- `Trit`'in kodlaması (ADR-0003, ADR-0062: 2 bit, işaretli, +1 = `01`,
  0 = `00`, -1 = `11`, `10` kullanılmaz) `volt_ast::trit_code`'da durur:
  işaret, kod tablosu, değer ↔ kod çevirisi ve bir desenin işaretli
  okunuşu. Bit sayısı `volt_ast::bit_width::Scalar`'da kalır. Kodu elle
  yazan yerler tabloyu okur: SV üreticisinin `Trit * x` seçicisi
  (`2'sb01`, `2'sb11`), dalga süzgecinin Trit tablosu ve `invalid -2`
  etiketi, struct düzeninin Trit yaprağının işareti, tip denetiminin
  `is_signed`'ı, üreticinin `sig_of_typeref`'i.
- İzin listesi testi (`crates/volt-driver/tests/signal_class_callers_tests.rs`,
  ADR-0137 §4'ün düzeni): `trit_code`'u okuyan her fonksiyon
  `ALLOWED_TRIT`'te nedeniyle durur (7 yer); listede olmayan yeni bir
  okuyan, artık okumayan bir girdi, öğeyi tek tek içe aktaran bir `use`
  ve bir Trit kodunu SV literali olarak elle yazan bir kaynak testi
  düşürür. Kodlamanın bir sonucunu tabloyu okumadan bilen yerler
  (`TRIT_UNLINKED`, 9 yer: ör. `bits → struct` yasağı, `is_trit`) ayrı
  listededir; test her birinin hâlâ var olduğunu denetler, liste
  bağlandıkça küçülür. `volt explain waves`'in `invalid -2` metni bir
  testle tabloya bağlıdır.
- "bool, clock ve reset 1 bittir" bilgisini elle yazan yerler `Scalar`'ı
  okur: struct'ın dizi alanı (`struct_layout`), `bool ↔ u1` ve
  `Trit → iN` dönüşüm kuralı, `bool` deseninin genişliği, `@mmio` alanı,
  üreticinin `Sig::BIT`'i ve onu elle yazan 20 yer (koşul, kontrat,
  karşılaştırma, primitiflerin `bool` portları), testbench'in otomatik
  reset portu. E5010 önerisinin register bedeli genişliği tip denetiminin
  `bit_width`'inden okur; bedeli yazılan tipler (`bool`, `uN`, `iN`,
  `bits<N>`) aynı kalır.
- Çıktı karşılaştırması (ADR-0136'nın yöntemi): main'in (0.1.19) ve dalın
  ikilisi 1 184 girdide (examples, templates, demo, kitabın 32 `volt`
  bloğu, `tests/ui/pass`, `tests/ui/fail`, `tests/ui/multifile`,
  `tests/real_bugs`, `tests/fixtures`, `tests/suggestions`,
  `tests/quickfix`, `tests/fuzz_regressions`) `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap`, `volt check --format json` (İngilizce
  ve Türkçe) ve `volt check` ile koştu: çıkış kodları, üretilen 1 407
  dosya ve iletiler bayt bayt aynı (süre alanı dışında). Dalga formu
  bilgisi (çeviri tabloları ve oturum metni) derlenen her birim için üç
  SVA kipinde iki kodla üretildi: 1 398 üretim, 57 Trit tablosu, çıktı
  bayt bayt aynı.

### Geliştirici notu — generic Trit parametresi için seeded-bug türleri (#484, #485, #697)

- Seeded-bug derlemine (ADR-0113) üç tür eklendi
  (`crates/volt-driver/tests/seeded_bugs/specials.rs`):
  `trit.generic-alias` (takma adlı parametre indeks olur, i8'e atanır),
  `trit.generic-argument-out-of-set` (okunan ve okunmayan parametreye
  küme dışı argüman) ve `trit.generic-in-module-for` (modül düzeyi ve iç
  içe `for` gövdesinde aynıları); her türün sessiz kalması gereken yakın
  ıskası vardır. Beklenen kodlar spec'ten: type-inference.md §3.2, §3.5,
  §5, ADR-0003. Düzeltmelerden önce bu mutantların sekizi de tanısız
  derleniyordu.

## [0.1.19] - 2026-12-13

### Behavior changes

- **Davranış değişikliği.** `@strict_timing` modülünde bir sinyale
  farklı gecikmeli değerler yazan dallar `E5010` alır (#217; sessiz
  yanlış düzeltmesi, ADR-0100; ADR-0037 §1 ve type-inference.md §12:
  kombinasyonel bir değer sürücülerinin birleşimidir, register kaynağının
  gecikmesi + 1'dir). 0.1.18'de `comb { if x[0] { w = a } else { w = b }
  }` (`a : Delayed<u32, 1>`, `b : Delayed<u32, 2>`) tanısız derleniyordu,
  oysa aynı seçimin `let w = if x[0] { a } else { b }` biçimi `E5010`
  alıyordu: farklı çevrimlerin değerleri, `@strict_timing`'in reddetmeyi
  vaat ettiği biçimde karışıyordu. Aynı boşluk `comb` bloğundaki `match`
  kollarında, bir varsayılan yazımın ardından gelen `else`'siz `if`'te,
  bir wire'ın bitlerinin ayrı yazımlarında, `Delayed<T, N>` bildirilmiş
  ya da bildirilmemiş bir çıkış portunun `comb` yazımlarında ve `on`
  bloğunda bir register'ın dallardaki yazımlarında (`if c { r <= a }
  else { r <= b }`) da vardı. Şimdi bunların her biri ifade biçimiyle
  aynı `E5010`'u alır: ilk yazılan değerin altında "this value is 1 cycle
  old", ona uymayan değerin altında "this value is 2 cycles old", help'te
  genç değer için aşama register'ı. Değişmeyenler: aynı gecikmeli
  yazımlar, literal ve sabit yazımlar, tutma yazımı `r <= r`, geri
  besleme döngüleri (sayaç, pc) ve `Delayed<T, N>` bildirilmiş bir
  `wire` ya da `let`'in üstündeki karışım (yeniden zamanlama iddiası,
  ADR-0037). Üretilen SystemVerilog değişmez. Depodaki 618 girdilik
  derlemde (examples, templates, demo, kitabın 33 `volt` bloğu,
  `tests/ui/pass`, `tests/real_bugs`, `tests/fixtures`; `volt check
  --format json`, `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap`) yalnız #217'nin yeni yeniden
  üretimi değişti; başka hiçbir tanı, çıktı ve çıkış kodu değişmedi.
  Kimi etkiler: `@strict_timing` modülünde bir sinyale farklı aşamalardan
  gelen değerleri dallarda yazan tasarımlar; 0.1.18 bu karışımı
  SystemVerilog'a yazıyordu. Yapılacak: help'in gösterdiği aşama
  register'ını ekleyip iki değeri aynı yaşa getirin; karışım bilinçliyse
  (forwarding) hedefi `wire w : Delayed<T, N>` diye bildirin. Son hanede
  çıkar (ADR-0100).

### Düzeltilen — pipeline'da aşama sınırını geçen `bits<K>` değeri derlenir (#245)

- Tipi `bits<K>` olan bir aşama değeri (`bits<8>`, `const W` ile
  `bits<W>`, `bits<1>`) aşama sınırını geçince tasarım artık `E2003` ile
  reddedilmez ("type mismatch: expected 'bits<8>', found 'integer
  literal'"; tanı kullanıcının `let` satırını gösteriyordu, oysa literal
  derleyicinin ürettiği başlangıç değeriydi). ADR-0038 §2 sınırı geçen
  değerin tipi için `bool`, `uN`, `iN` ve `bits<K>`'yi sayar; sınır
  register'ı `bits<K>` tipindedir ve reset, bubble ve flush değeri
  `0 as bits<K>` olarak kurulur (type-inference.md §3.6: soneksiz literal
  `as` ile `bits<N>`'e dönüşür). Üretilen SystemVerilog `uK` ile aynıdır
  (`f_a_r <= 8'd0;`). Önce reddedilen bir girdi derlenir; kabul edilen
  hiçbir girdinin çıktısı değişmez. Son hanede çıkar (ADR-0100).

### Geliştirici notu — metamorfik testte tipli `let`'in ara `let`'e taşınması (#678)

- Metamorfik teste (ADR-0117) iki yeniden yazım eklendi
  (`crates/volt-driver/tests/metamorphic/rewrites/typed_let.rs`).
  `typed-let-to-intermediate`, `let y : T = e`'yi `let y_mm : T = e` ve
  `let y : T = y_mm` yapar; `arm-to-typed-let`, sağ tarafı bütün bir `if`
  ya da `match` ifadesi olan tipli `let`'in kollarını `T` tipli taze ara
  `let`'lere taşır (`let y_mm0 : T = a`, `let y : T = if c { y_mm0 } else
  { ... }`). Kaynak: type-inference.md §3.9 (tipli `let` check kipi
  konumudur), §4 ve §5 (beklenen tip `if`'in iki dalına ve `match`'in her
  koluna itilir, ADR-0041), ADR-0177 Karar 1 ve 3. Trit çarpımı olabilecek
  kol (köşeli parantez dışında `*` taşıyan) taşınmaz: kolda kendi
  iN'inde sarar, tipli `let`'in tamamı olunca hedefe itilir (type-inference.md
  §3.3, ADR-0145 Karar 8, ADR-0177 Karar 2). Ürün davranışı değişmez.
  0.1.17 sürüm dosyasıyla ölçüldü: ilk yeniden yazım #667'nin biçiminde
  iki tarafta da aynı yanlış SV'yi üretir (511 = 511), ikincisi #667'yi
  yakalar (kol `a - b`, u12: özgün 511, yeniden yazılmış 4095).

## [0.1.18] - 2026-12-13

### Behavior changes

- **Davranış değişikliği.** Bir alt modülün sınıflandırılmamış giriş
  portu, kendisine bağlanan değerin güven seviyesini alır (#210; sessiz
  yanlış düzeltmesi, ADR-0100; domain-inference.md K11: sınıflandırılmamış
  sinyal kendisine yazılan en yüksek seviyeyi alır). 0.1.17'de
  `module Mid { in x : u8  out o : u8 @Pub  o = x }` ve `let m = Mid
  { x: key }` (`key : u8 @Sec`) tanısız derleniyordu: secret değer
  anotasyonsuz girişten public çıkışa `E3009` almadan geçiyordu, oysa
  aynı değeri `@Pub` bir girişe bağlamak `E3009` alıyordu. Şimdi `o = x`
  `E3009` alır ("secret data flows to a public output"), çocuğun içinde,
  daha düşük seviyeli hedefe yazan satırda; seviye iç içe örnekler
  boyunca da taşınır (Mid'in içindeki `Sink { d: x }`'in public çıkışı
  ya da public girişi). Modül tanımı tek olduğundan giriş portu bütün
  örneklerine bağlanan değerlerin en yükseğini alır ve gövde bir kez
  denetlenir. Bir örneğin sınıflandırılmamış çıkışının okuması
  değişmedi (K8: o örneğin girişlerinin en yükseği ⊔ modülün kendi
  kaynakları): aynı modülün secret bağlanmış bir örneği, public
  bağlanmış başka bir örneğinin çıkışını secret yapmaz. Depodaki 608
  girdilik derlemde (examples, templates, demo, kitabın 33 `volt` bloğu,
  `tests/ui/pass`, `tests/real_bugs`, `tests/fixtures`; `volt check
  --format json`, `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap`) hiçbir tanı, çıktı ve çıkış kodu
  değişmedi. Kimi etkiler: secret ya da confidential bir değeri bir alt
  modülün anotasyonsuz girişine bağlayıp o modülün içinde daha düşük
  seviyeli bir hedefe (çıkış, register, wire, alt örneğin girişi)
  taşıyan tasarımlar; 0.1.17 bu akışı SystemVerilog'a yazıyordu.
  Yapılacak: akış bilinçliyse çocuğun içinde `declassify(x, "gerekçe")`
  yazın (W3008 iz kaydı bırakır); değilse hedefin seviyesini yükseltin
  ya da secret değeri bu girişe bağlamayın. Son hanede çıkar
  (ADR-0100).

- **Davranış değişikliği.** `wire` ve `let` (modül ve blok) bildirimindeki
  güven etiketi sinyalin güven seviyesidir (#211; sessiz yanlış
  düzeltmesi, ADR-0100; domain-inference.md K1 ve K11, ADR-0052 §2,
  ADR-0088). 0.1.17 bu etiketi okumuyordu: wire modülün saat alanının
  seviyesini, `let` değerinin seviyesini alıyordu. Bu yüzden saatsiz
  modülde `wire w : u8 @Pub` + `w = key` (`key : u8 @Sec`), secret
  saatli modülde aynı wire ve her modülde `let w : u8 @Pub = key` tanı
  almadan derleniyordu. Şimdi üçü de E3009 alır: wire'da atamada
  ("secret data flows to a public wire"), `let`'te E3001'in `let`
  biçimi gibi anotasyonda ("secret data flows to a public signal").
  Etiketsiz wire ve `let` değişmez (wire modülün alanının, `let`
  değerinin seviyesini alır); SystemVerilog değişmez. Depodaki 608
  girdilik derlemde (examples, templates, demo, tests/ui/pass,
  tests/real_bugs, tests/fixtures ve kitabın 33 volt bloğu; `volt check
  --format json`, `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap`) ve tests/ui/fail'in 419 dosyasında
  (`volt check`) bu değişikliğin yeni test dosyaları ve
  `tests/real_bugs/211` (artık E3009) dışında hiçbir tanı, çıktı ve çıkış
  kodu değişmedi. Kimi etkiler: bir wire ya da `let`'i public bir alanla
  etiketleyip ona secret yazan tasarımlar. Yapılacak: etiketi verinin
  seviyesine çekin (`@Sec`), ya da düşürme bilinçliyse değeri
  `declassify(ifade, "gerekçe")` ile yazın. Son hanede çıkar (ADR-0100).

- **Davranış değişikliği.** Geniş bir hedefe yazılan `match` ifadesinin
  kolundaki `Trit × iN` çarpımı, `if` ifadesinin kolundaki gibi kendi
  iN'inde sarar (#662; sessiz yanlış düzeltmesi, ADR-0100, ADR-0122(c);
  ADR-0145 Karar 8, ADR-0177). 0.1.17'de `t : Trit`, `w : i8` ve `i12`
  bir çıkışla `b = match sel { true => t * w, _ => 0 }` t = -1, w = -128
  için +128 veriyordu; aynı çarpım `if sel { t * w } else { 0 }`
  biçiminde -128'dir (0xf80 = 3968). Şimdi iki biçim de 3968 verir: kök
  konumdaki `case`'in kolu `12'($signed(...))` ile yalıtılır. Değer
  yalnızca çarpımın iN'e sığmadığı köşede değişir (t = -1, w = iN::MIN);
  öteki değerlerde iki biçim zaten aynıydı. Kolun sıradan aritmetiği
  (`true => a - b`) değişmedi: hedefe itilir ve hedefin genişliğinde
  hesaplanır (type-inference.md §4, §5). Depodaki 1168 girdilik derlemde
  (examples, templates, demo, `tests/`, kitabın 33 `volt` bloğu; `volt
  check --format json`, `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap`) bu PR'ın yeni test dosyaları
  dışında hiçbir tanı, çıktı ve çıkış kodu değişmedi. Kimi etkiler:
  `match` ifadesinin kolunda Trit çarpımını daha geniş bir hedefe yazan
  tasarımlar (atama, `let`, `comb`, `on`). Yapılacak: matematiksel
  sonucu istiyorsanız iN yanını önce genişletin, `true => t * (w as
  i9)`. Son hanede çıkar (ADR-0100).

- **Davranış değişikliği.** Geniş bir hedefe yazılan `if` ifadesinin
  kolundaki sıradan aritmetik hedefin genişliğinde hesaplanır (#667;
  sessiz yanlış düzeltmesi, ADR-0100, ADR-0122(c); type-inference.md §4,
  §5, ADR-0041, ADR-0177 Karar 1). 0.1.17 `if` ifadesini bütünüyle doğal
  genişliğinde hesaplayıp hedefe genişletiyordu: `a, b : u8` ve `u12` bir
  çıkışla `y = if sel { a - b } else { 0 }` a = 0, b = 1 için 511
  veriyordu (u9'da 0 - 1); aynı kol `match` biçiminde ve `y = a - b`
  4095'tir. Şimdi `if` biçimi de 4095 verir: atamada, tipli `let`'te,
  `comb`'da, `on`'da, port bağlamada, iç içe `if`'te, `else if`
  zincirinde, kolu `if` olan `match`'te ve kolu `match` olan `if`'te
  (Verilator 5.054'te ölçüldü). Değer yalnızca kolun en üstteki işlemi
  işaretsiz bir çıkarmayken (`a - b`, `a - 1`) ve sonuç eksiye düştüğünde
  değişir; toplama, çarpma, işaretli çıkarma ve `-x` doğal genişliklerinde
  taşmaz, iki biçimde aynıdır. Kaydırma ve `~` doğal genişliğinde kalır
  (ADR-0106 §6); kolun Trit çarpımı kendi iN'inde sarar (ADR-0177 Karar
  2). İşlenen (`(if ...) + n`), `as` kaynağı ya da tipsiz `let` olan `if`
  bir hedefe yazılmaz, doğal genişliğinde kalır. Depodaki 1176 girdilik
  derlemde (examples, templates, demo, `tests/`, kitabın 33 `volt` bloğu;
  `volt check --format json`, `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap`) bu PR'ın yeni test dosyaları dışında
  hiçbir tasarımın değeri, tanısı ve çıkış kodu değişmedi; iki dosyanın
  SV metni değişti (`tests/real_bugs/463_trit_product_width.volt`,
  `tests/real_bugs/662_trit_product_match_arm.volt`: Trit çarpımı kolunun
  işaret genişletmesi üçlünün içine girdi, her girişte aynı değer). Kimi
  etkiler: `if` ifadesinin kolunda eksiye düşebilen işaretsiz bir
  çıkarmayı daha geniş bir hedefe yazan tasarımlar. Eski değeri isteyen
  kolu doğal genişliğinde açıkça yazar: `if sel { (a - b) as u9 } else
  { 0 }`, ya da `let d : u9 = a - b` ve `if sel { d } else { 0 }`. Son
  hanede çıkar (ADR-0100).

### Düzeltilen — `wire`/`let` güven etiketinde ve kopyalanan `declassify()`'da yanlış E3009 (#211, #212)

- Public saatli modülde `@Sec` etiketli wire, modül `let`'i ya da blok
  `let`'i secret değer tutunca yanlış E3009 almaz (#211): etiket kendi
  seviyesini taşır, secret değer yine public bir hedefe akarsa E3009
  okumada verilir.
- `declassify()` modül düzeyi `for` açılımının ve generic modülün her
  kopyasında geçerlidir (#212). 0.1.17'de `for i in 0..2 { dbg[i] =
  declassify(key[i] != 0, "presence") }` ve aynı gövde generic modülde
  E3009 alıyordu (açılım `declassify` kaydını kopyaya taşımıyordu); şimdi
  iz kaydı W3008 kalır, kopyalar arasında katlanır ("reported once;
  occurs in 2 unrolled 'for' iterations") ve düşürülen seviyeyi
  adlandırır ("@Sec (secret) → public here"; 0.1.17 şablonun
  çözümlenmemiş düğümü için "unclassified" diyordu). Parser'ın doldurduğu
  her yan tablonun açılım kopyasına geçtiğini
  `crates/volt-syntax/tests/side_table_clone_tests.rs` sınar; yeni bir
  yan tablo eklenince bu test derlenmez.

### Düzeltilen — literal aritmetiğinin `as`'ı derlenir (#658)

- `as`'ın kaynağı literal aritmetiği olduğunda (`y = (3 + 4) as u8`)
  `volt check` ve `volt build` artık iki `E2005` ile durmaz ("cannot
  determine the width of the literal '7'" ve "cannot determine the width
  of the cast source"). Değer tam hesaplanır ve `7 as u8` gibi hedef
  genişlikte yazılır (type-inference.md §3.6): `assign y = 8'd7;`.
  `comb`, `on`, tipli `let`, bir işlemin işleneni (`(3 + 4) as u8 + x`)
  ve generic sabitle kurulan ağaç (`(N + 1) as u8`) dahil. Sığmayan
  değer alt bitlerini W2010 ile tutar: `(300 + 1) as u8` 0x2D,
  `(0 - 1) as u8` 0xFF (ADR-0115). Genişliği bilinmeyen gerçek bir
  kaynak (veri taşıyan enum'un varyantı, `P::B as u8`) `E2005`'ini
  korur.

### Geliştirici notu — süre yerine iş sayan testler (#557, #180, #181)

- "Kaynak patlaması yok" testleri duvar saati ölçüyordu; yüklü bir
  makinede ürün doğruyken de düşebiliyorlardı
  (`sibling_for_scope_copy_fuzz_findings_parse_within_two_seconds`,
  mutasyon kapısının taban işinde 2 s sınırını aştı, #557). Süre
  iddiaları iş sayımına çevrildi: volt-syntax'ta yalnız test
  derlemesinde derlenen bir sayaç (`parser::work`) açılımın AST
  yazımlarını, bundle ve Handshake payload alanlarını, tip çizgesi
  bakışlarını ve kopyalanan kapsam girdilerini sayar; volt-sv-emit'te
  fonksiyon açılımının bütçeden düştüğü düğümler sayılır. Yeni birim
  testleri her fuzz regresyon girdisinin işinin açılım bütçesi ile
  baytının toplamını aşmadığını, özyineli bundle ve payload'ın hiç alan
  açmadığını, elmas açılımının ilk aşımda durduğunu, 3000 tiplik halkada
  tip çizgesinin tip başına sabit sayıda baktığını ve üstel çağrı
  ağacının bütçe ile sınırlı bir fazlalıkta durduğunu sınar.
  Entegrasyon testleri işlevsel iddialarını korur; sıkı süre sınırları
  (1, 2, 3, 5, 10, 20 s) yerine 60 s'lik bir asılma korkuluğu kalır.
  Ayrı süreçte koşan `volt-driver/tests/depth_limit_tests.rs` süreç
  başına 60 s'de süreci öldürür ve hangi girdide ve hangi adımda
  (check/build) asıldığını yazar.
- Sahte araçlar sabit uyku yerine öldürülmeyi bekler: `volt verify
  --fail-fast` testlerinin sahte sby'si (eskiden FAIL'den sonra 3 s,
  #181) ve `volt doctor`'ın asılı aracı (eskiden 30 s; test `took < 10
  s` diyordu, #180). Öldürülmeden bekleme sonuna varan sahte araç bir
  dosya bırakır; testler bu dosyanın olmadığını da denetler. Eski
  `--fail-fast` testleri sby'yi öldürmeyen bir `volt verify` ile de
  geçerdi (3 s bekleyip); yenileri düşer.
- `scripts/ci/mutants_watchdog.py --self-test`: 20 s'lik süre iddiası
  ve SIGINT'ten önceki 1 s'lik uyku kalktı; bellek yiyen süreç
  öldürülene dek bekler, SIGINT komutun başladığını bildiren dosyadan
  sonra gönderilir.

## [0.1.17] - 2026-12-12

### Behavior changes

- **Davranış değişikliği.** `comb` ya da `on` içindeki iç içe `for`
  kümesinin bileşim sayısı (dıştan içe yineleme sayılarının çarpımı)
  65 535'i aşınca küme E2027 alır (#643, #645; sessiz yanlış
  düzeltmesi, ADR-0100, ADR-0174). 0.1.16 bu sayıyı aşacak iç döngüyü
  değişkeni değersiz denetliyordu: `for i in 0..4096 { for j in 0..16
  { y[j - 1] = x[j] } }` tanı almadan `y[-1] = x[0];` olarak
  SystemVerilog'a yazılıyordu (aynı gövde 255 × 256'da E2006 alır), ve
  üç iç içe `0..4096` döngüsünde `x >> (i - j - k)` ile `volt check`
  dakikalarca sürüyordu. Şimdi ikisi de E2027 alır ("the nested loops
  'for i', 'for j' unroll 65536 combinations, the limit is 65535"),
  bütçeyi aşan döngünün başlığında; #645 örneği 0,01 s'de biter. Bütçe
  kümeye göredir: ayrı kümeler toplanmaz; `if` ve `match` kollarındaki
  döngüler kümeye girer, 4096'yı aşan döngü de çarpıma girer. Bütçenin
  içindeki kümelerin tanıları ve SystemVerilog'u değişmez; depodaki
  1048 girdilik derlemde (`volt check --format json`, `volt build
  --single-file --emit=sva,sdc,xdc,rust,c,regmap`) bu değişikliğin yeni
  test dosyaları ve `tests/real_bugs/152` (122 E2010 yerine bir E2027)
  dışında hiçbir tanı, çıktı ve çıkış kodu değişmedi.
  Kimi etkiler: 65 535'ten fazla bileşimli blok içi döngü kümesi yazan
  tasarımlar (0.1.16 bunları SystemVerilog'a açıyordu; modül seviyesinde
  aynı kümeler zaten E2027 alıyordu). Yapılacak: dış döngüyü bölün
  (`for i in 0..2048` ve `for i in 2048..4096`, aynı gövde, aynı anlam)
  ya da aralıkları daraltın. Son hanede çıkar (ADR-0100).

### Düzeltilen — sabit zinciri ve açılmış kopyalarda `E1001` önerisi doğrusal sürede (#390, #448)

- Kendinden önceki sabiti iki kez adlandıran sabit zinciri
  (`const A2 : u64 = A1 + A1`) zincir uzunluğuyla doğrusal sürede
  değerlendirilir (#390). Önceden süre her halkada ikiye katlanıyordu:
  `volt check`, `volt build` ve dil sunucusu kısa bir dosyada yanıt
  vermez oluyordu (24 halkada release `volt check` 16,5 sn, dil
  sunucusunun tanı analizi 15,9 sn; şimdi 0,06 sn ve 3 ms). Generic ve
  döngü açılımının değerlendiricisi (volt-syntax) ile SV üreticisinin,
  test dilinin ve hover'ın ortak değerlendiricisi (`volt_ast::const_eval`)
  bir const'un değerini bir değerlendirme boyunca (değer ifadesi, düzey)
  başına bir kez hesaplar. Düzey anahtarda olduğu için derinlik sınırı
  (64 düzey) aynı yerde aynı tanıyı verir.
- Modül düzeyi `for`'un açtığı kopyalarda tanımsız bir adın `E1001`
  önerisi (en yakın görünür ad) aynı kaynak konumu için bir kez aranır
  (#448). Önceden her kopya bütün görünür adları tarıyordu (n kopya × n
  ad): 4000 yinelemede `volt check` 3,2 sn, generic örneklemeli biçimde
  18,8 sn sürüyordu; şimdi 0,10 ve 0,20 sn. Kopyaların tanısı tek
  tanıya katlanır ve kalan tanı öneriyi hesaplayan ilk kopyadır.
- Tanıların ve üretilen dosyaların metni değişmez: örnekler, şablonlar,
  `tests/ui`, `tests/real_bugs`, `tests/fixtures`, `tests/fuzz_regressions`
  ve iki issue'nun girdileri üzerinde `volt check --format json` ve
  `volt build --single-file --emit=sva,sdc,xdc,rust,c,regmap` çıktıları
  0.1.16 ile karşılaştırıldı, fark yok.

### Düzeltilen — blok içi `for`'da döngü değişkeninin `as`'ı (#652)

- `comb` ya da `on` içindeki `for`'da döngü değişkeninin tip dönüşümü
  (`if (i as u8) < 3 { … }`, `(i as u4) + 1`, `(i as i8) - 4`,
  `i as bits<3>`, iç içe döngüde `(i as u8) + (j as u8)`, generic
  modülün gövdesinde de) ve değişkenle kurulan literal aritmetiğinin
  dönüşümü (`(i + 12) as u4`) modül düzeyindeki `for`'daki gibi
  derlenir: döngü değişkeni her yinelemede soneksiz bir literaldir
  (const-eval.md §8), soneksiz literalin `as`'ı değerini hedef genişlikte
  alır (type-inference.md §3.6). 0.1.16 bu satırlarda iki E2005 veriyordu
  ("cannot determine the width of the cast source" ve döngü değişkeninin
  E2005'i). Blok içinde de hedefe sığmayan değer her yinelemesinde
  modül düzeyindeki W2010'u alır (`for i in 250..260 { … i as u8 }`:
  256..259 için dört uyarı, ADR-0115); `i as bool` iki düzeyde de E2009.
  Önce reddedilen girdi derlenir; kabul edilen girdilerin çıktısı
  değişmez: 1096 girdilik derlemde (`volt check --format json`, `volt
  build --single-file --emit=sva,sdc,xdc,rust,c,regmap`) çıkış kodu ve
  çıktı yalnız bu PR'ın iki yeni ui dosyasında, tanı metni yalnız #635'in
  iki ui dosyasındaki help'te değişti.
- Döngü değişkeninin E2005'inin help'i artık üç yol sayar: öteki
  işlenene genişlik (`3u8`), döngü değişkenine tip dönüşümü
  (`(i as u8)`, yeni) ve tipli `let` (`let k : u8 = i`).
- Kök iki yerdeydi. Üretici (`emit_cast`,
  `crates/volt-sv-emit/src/expr.rs`) yalnız soneksiz literali ve
  olumsuzunu hedef genişlikte yazıyordu; blok içi döngü değişkeni ve
  onunla kurulan literal aritmetiği de artık o yoldan yazılır
  (`is_loop_literal`, `crates/volt-sv-emit/src/loop_width.rs`). Tip
  denetimi (`literal_sign_mag`, `crates/volt-hir/src/typeck/literal_fold.rs`)
  döngü değişkeni taşıyan ifadenin değerini hesaplamıyordu; yineleme
  başına denetimde (ADR-0172) değişkenin o yinelemedeki değeriyle
  hesaplar, W2010 oradan gelir.
- Testler: `crates/volt-driver/tests/loop_variable_cast_tests.rs`
  (`comb`, `on` ve modül düzeyinde aynı tanılar; ui dosyaları;
  Verilator'da elle hesaplanmış değerler), `crates/volt-hir/tests/block_for_cast_tests.rs`
  (W2010), `crates/volt-sv-emit/tests/loop_variable_cast_emit_tests.rs`;
  `tests/ui/pass/652_block_loop_variable_cast.volt`,
  `tests/ui/fail/652_block_loop_variable_cast_cut.volt`. Help'in üç yolu
  `loop_variable_width_tests.rs`'te tetikleyiciye uygulanıp derlenir.

## [0.1.16] - 2026-12-10

### Behavior changes

- **Davranış değişikliği.** Enum değerli bir `match` ya da `if`
  ifadesinin genişleten `as` dönüşümü, ifadenin SystemVerilog'u iç içe
  `?:` olduğunda (üç ya da daha fazla kollu `match`, `else if`, kolu
  kendisi `if` ya da `match` olan koşul) işleneni enum'un genişliğinde
  yalıtır (#634; değer korumalı SV düzeltmesi, ADR-0122). 0.1.15'te
  `(match s { 0 => E::A, 1 => E::B, _ => E::C }) as u8`
  `8'(((s == 2'd0) ? E_A : (s == 2'd1) ? E_B : E_C))` olarak yazılıyordu:
  Verilator 5.054 dış `?:`'yi dönüşümün genişliğine çekip içteki kolun
  enum sabitlerine WIDTHEXPAND veriyordu ve uyarı varsayılan olarak
  ölümcül olduğundan geçerli bir tasarımda `volt test` 3 ile duruyordu.
  Şimdi `8'($unsigned(((s == 2'd0) ? E_A : (s == 2'd1) ? E_B : E_C)))`;
  Verilator `--lint-only -Wall` bulgusuz geçer. Değer değişmez (enum kodu
  sıfırla genişler, ADR-0074): SV'si değişen 14 modülde Yosys 0.66
  eşdeğerlik denetimi (`equiv_make`, `equiv_simple`, `equiv_induct`,
  `equiv_status -assert`) önceki ve sonraki biçimin her girdide aynı
  değeri verdiğini kanıtladı; bilerek bir kolu değiştirilmiş denetim
  çifti düştü. Tek `?:`'li ve kolları ad, alan, seçim ya da çağrı olan
  biçim (`(if c { E::A } else { E::B }) as u8`), enum sinyali
  (`e as u8`), aynı genişlikte dönüşüm (`as u2`, `as bits<2>`) ve enum
  olmayan koşul değişmez; depodaki 1052 girdilik derlemde
  (`volt build --single-file --emit=sva,sdc,xdc,rust,c,regmap`) hiçbir
  çıktı ve çıkış kodu değişmedi. Kimi etkiler: böyle bir dönüşümü yazıp
  `volt test` koşan ya da üretilen SV'yi Verilator'la işleyen
  tasarımlar. Yapılacak: SystemVerilog'u yeniden üretin. Değeri bir
  sinyale bağlayıp sinyali dönüştüren geçici çözüm artık gerekmez;
  kalırsa aynı değeri verir. Son hanede çıkar (ADR-0122).
- **Davranış değişikliği.** Sınananı `bits<N>` ya da `bool` olan bir
  `match`'te sınananın aralığına sığmayan tamsayı deseni E2010 alır
  (#630; sessiz yanlış düzeltmesi, ADR-0100, ADR-0173). 0.1.15 böyle bir
  deseni tanısız kabul ediyor ve sınananın genişliğine keserek yazıyordu:
  `bt : bits<3>` üzerinde `9 =>` `3'h1:` oluyor, kol bt = 1'de
  seçiliyordu; `bool` üzerinde `2 =>` `1'h0:` oluyor, b = false o kolu
  seçiyordu; `match instr[6:0] { 0x133 => .. }` `7'h33:` yazıyor, çözücü
  0x33 işlem kodunu eşliyordu. Aynı kökten: `0x9`, `0b1001`, `-1`,
  değeri sığmayan `const` adı ve generic parametre, alternatifin bir
  parçası (`9 | 1`), `(x as bits<3>)` sınananı, `bits<70>` üzerinde 2^70.
  Şimdi aralık `bits<N>` için 0..2^N − 1, `bool` için 0..=1'dir ve tanı
  `uN` sınanandakiyle aynıdır: `error[E2010]: literal 9 does not fit in
  type bits<3> (maximum 7)`. Sığan desenler (`match instr[6:0] { 0x33 =>
  .. }`, `bool` üzerinde `0`, `1`, `true`, `false`) önceki gibi kabul
  edilir ve aynı SystemVerilog'u üretir; depodaki örneklerde, şablonlarda
  ve kitapta sığmayan desen yoktur. Etkilenen: `bits<N>` ya da `bool`
  sınananda sınananın genişliğini aşan bir desen yazmış tasarımlar; bu
  tasarımların donanımı o kolu yazılan değerde zaten hiç seçmiyordu.
  Yapılacak: deseni sınananın aralığına göre düzeltin (kesilmiş değer
  kastedildiyse onu yazın) ya da daha geniş bir değer üzerinde eşleyin.

- **Davranış değişikliği.** `comb` ve `on` içindeki `for`'un gövdesi
  döngü değişkeninin her değeri için denetlenir; değişkenle kurulan
  ifadeler modül düzeyi `for`'daki tanıları alır (#631, ADR-0172; sessiz
  yanlış düzeltmesi, ADR-0100). 0.1.15 gövdeyi değeri olmayan bir
  değişkenle bir kez denetliyordu: `on clk { r[0] <= d; for i in 0..4 {
  r[i] <= r[i - 1] } }` tanısız derleniyor, üretici `r[0] <= r[-1];`
  yazıyordu (`d` hiç saklanmıyordu); `x >> (i - 2)` `x >> (-2)` olarak
  yazılıyor, SystemVerilog onu 2^32 − 2 kaydırma okuyordu; `x[i +: 4]`,
  `m[i + 1]`, `xs[i + 1]` ve çıkış dizisinin `y[i - 1]`'i sınır dışını
  okuyor ya da yazıyordu. Şimdi bunlar `E2006` ya da `E2024` alır,
  genişlik kadar kaydırma `W2013` alır; iç içe döngüde her (i, j) çifti,
  generic modülde her argüman denetlenir. Tanı, modül düzeyindeki gibi
  yinelemeyi adlandıran bir not ("in the unrolled 'for' iteration i = 0")
  ve döngünün başlığında bir etiket taşır; aynı tanı birden çok
  yinelemede geçiyorsa bir kez raporlanır ("reported once; occurs in N
  unrolled 'for' iterations"). Genişliği ya da uzunluğu döngü değişkenini
  okuyan bir tip (`let t : uint<i + 1>`) `E2021` alır: 0.1.15 bunu da
  tanısız derliyor, bütün yinelemeler için tek bir 1 bitlik `t` yazıyordu
  (`i = 2`'de `t` 0 oluyordu). Genişliği yinelemeden yinelemeye değişen
  aralık (`x[i : 0]`) bugünkü `E2008`'ini alır; sabit genişlikli aralık
  (`x[i + 3 : i]`, `x[i * 4 + 3 : i * 4]`) artık derlenir (0.1.15'te
  `E2008`). Blok içi `for`'un literal aritmetiği (`E2010`, `E2023`) artık
  ilk başarısız yinelemede değil, her başarısız yinelemede raporlanır ve
  not modül düzeyindeki metni alır ("in the iteration i = 2" yerine "in
  the unrolled 'for' iteration i = 2"). Etkilenen: blok içi `for`'unda
  döngü değişkeniyle indeks, parça seçimi, kaydırma miktarı ya da tip
  genişliği yazan tasarımlar. Yapılacak: yeni tanının gösterdiği
  yinelemeyi düzeltin (kaydırma yazmacında döngüyü 1'den başlatın: `for
  i in 1..4`); değişen genişlikli tipi ya da aralığı modül düzeyi bir
  `for`'a taşıyın. Üretilen SystemVerilog derlenen tasarımlarda
  değişmez. İç içe döngülerde gövde 65 535 değer birleşimine kadar
  denetlenir; bu sayıyı aşan iç döngü 0.1.15'teki gibi bir kez, değersiz
  denetlenir.

- **Davranış değişikliği.** Bir `match`'in sonraki kolu önceki kolların
  değerlerinin bir kısmını yeniden adlandırdığında (`0 => …, 0 | 1 => …`)
  o kolun SystemVerilog `case` etiketleri yalnız önceki kolların
  adlandırmadığı değerlerdir (#633; değer korumalı SV düzeltmesi,
  ADR-0122). 0.1.15'te `y = match s { 0 => 1, 0 | 1 => 2, _ => 3 }`
  `2'd0: y = 8'd1; 2'd0, 2'd1: y = 8'd2;` olarak yazılıyordu (enum'da
  `E_A: …; E_A, E_B: …`): Verilator 5.054 `-Wall` CASEOVERLAP veriyordu ve
  uyarı varsayılan olarak ölümcül olduğundan geçerli bir tasarımda `volt
  test` 3 ile duruyordu (`volt check` ve `volt build` 0 ile çıkıyordu).
  Şimdi `2'd0: y = 8'd1; 2'd1: y = 8'd2;`; Verilator `--lint-only -Wall`
  bulgusuz geçer. Aynısı deyim `match`'inde (`comb`, `on`), fn gövdesinde,
  iç içe match'in `case`'inde, generic sabit ve sabit adı deseninde (aynı
  değerin başka yazımı: `const Z : u2 = 0` ile `0 => …, Z | 1 => …`),
  bool ve işaretli sınananda; bir kolda iki kez yazılan değer (`0 | 0`)
  tek etikettir. `_`'sız kapsayıcı enum match'inde `default` olan son
  kolun yorumu da yalnız ona kalan varyantları sayar (`E::A | E::C` için
  `// E_A, E_C (and invalid codes)` yerine `// E_C (and invalid codes)`).
  Değer değişmez (ilk eşleşen kol kazanır, ADR-0075 §5; `case` de ilk
  eşleşen etiketi seçer): SV'si değişen 16 modülde Yosys 0.66 eşdeğerlik
  denetimi (`equiv_make`, `equiv_simple`, `equiv_induct`, `equiv_status
  -assert`) önceki ve sonraki biçimin her girdide aynı değeri verdiğini
  kanıtladı; bilerek bir kolu değiştirilmiş denetim çifti düştü. İç
  konumdaki match'in `?:` zinciri (`(s == 2'd0) ? … : (s == 2'd0 || s ==
  2'd1) ? …`) değişmez; bütünüyle kapsanan kol önceki gibi W2014 alır ve
  yazılmaz, kısmen örtüşen kol uyarı almaz. Depodaki 1071 girdilik
  derlemde (`volt check --format json` ve `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap`) tanılar ve çıkış kodları aynı kaldı;
  1258 çıktı dosyasından yalnız `tests/ui/pass/98_numeric_overlapping_or_arm.volt`'un
  SV'sinde bir etiket değişti (`2'd0, 2'd1:` → `2'd0:`; fixture'ın
  CASEOVERLAP için `LINT-ALLOW` işareti kaldırıldı). Kimi etkiler: kısmen
  örtüşen kolu olan bir match yazıp `volt test` koşan ya da üretilen SV'yi
  Verilator `-Wall` ile işleyen tasarımlar. Yapılacak: SystemVerilog'u
  yeniden üretin; CASEOVERLAP'ı susturan bayrak ya da kolları ayıran
  geçici çözüm artık gerekmez, kalırsa aynı değeri verir. Son hanede çıkar
  (ADR-0122).

- **Davranış değişikliği.** Generic `const S : Trit` parametresiyle
  literallerden kurulan ve tipi Trit olmayan bir ifade (`S + (-1)`, `S -
  1`, `S + S`, `S + 1 + 1`) aynı yerdeki bir `Trit` sinyaliyle aynı
  genişlikte hesaplanır (#626; sessiz yanlış düzeltmesi, ADR-0100,
  ADR-0148). 0.1.15'te (0.1.14'te de) SystemVerilog üreticisi böyle bir
  ağacı bağlamın genişliğinde bir literale katlıyordu: tip denetimi
  `S + (-1)`'i i3 sayarken yanındaki bit işlemi (`|`, `&`, `^`) i3 yerine
  hedefin genişliğinde yapılıyordu. `module T<const S : Trit>` içinde
  `0b11 - (S + (-1) | p + 0b1)`, `p : i3` = 3 ve `S = 1` için -1
  veriyordu; bir `Trit` portuyla aynı ifade 7 verir (`p + 1` i3'te -4'e
  sarar). Aynı kökten `(S + 1 + 1 + 1) | p`, `S = 1`, `p = 0` için -4
  yerine 4 veriyordu; `(t * (S + 1)) * p` (`t : Trit`) iç çarpımı Trit
  sayıp dış çarpımı Trit seçicisi olarak yazıyordu, `t = 1`, `S = 1` için
  `2 * p` yerine 0 veriyordu. Tanı yoktu. Şimdi ağaç bir `Trit` sinyalininki gibi
  yazılır: `4'sb11 - 4'($signed(3'sd1 + -3'sd1 | p + 3'sb1))`, değer 7.
  Etkilenen: generic Trit parametresini bir literalle toplayan ya da
  çıkaran ve sonucu daha dar bir işlenenle bir bit işleminde kullanan
  tasarımlar; kabul edilen ve reddedilen girdi değişmez. Değeri değişmeyen
  biçimlerin SystemVerilog'u da değişir (`S + 1` artık `4'sd2` değil
  `4'sd1 + 4'sd1`). Yapılacak bir şey yok: 0.1.15'in önerdiği geçici
  çözüm (`let t : Trit = S`) artık gerekmez, aynı değeri verir.

- **Davranış değişikliği.** Döngü değişkeninin bağlamı genişlik vermediğinde
  (`for i in 0..8 { if i < 3 { … } }`) verilen `E2005` döngü için bir kez
  raporlanır ve kullanıcının yazmadığı literali değil döngü değişkenini
  adlandırır (#635; tanı düzeltmesi, ADR-0125 §7). 0.1.15 her açılan
  yineleme için ayrı bir `E2005` veriyordu, her biri yerine konan değeri
  adlandırıyordu ("cannot determine the width of the literal '0'" ..
  "'7'"; bu örnekte `comb`'da dokuz tanı). Şimdi iki tanı: "cannot
  determine the width of the loop variable 'i'" (`i + 1` gibi bir ifadede
  "… of an expression built from the loop variable 'i'"), nedeni
  (`reason`), modül düzeyi açılımın notu ("reported once; occurs in 8
  unrolled 'for' iterations (i = 0..7)") ve döngünün başlığında etiketle;
  yazılmış `3`'ün tanısı değişmez. Help iki yolu gösterir: öteki işlenene
  genişlik (`3u8`) ya da döngü değişkenini tipli bir `let`'e atamak (`let
  k : u8 = i`). `comb`, `on` ve modül düzeyi `for`'da aynıdır. Kural
  değişmez: döngü değişkeni her yinelemede soneksiz bir literaldir, `i <
  3` döngü dışındaki `1 < 3` gibi `E2005` alır; kabul edilen girdi ve
  üretilen SystemVerilog aynıdır. Kimi etkiler: `E2005`'in sayısını ya da
  iletisini okuyan araçlar ve betikler (`--format json`). Yapılacak: bir
  şey gerekmez; tanıyı help'in gösterdiği yollardan biriyle giderin.

### Düzeltilen — kısmen örtüşen `match` kollarının `case` etiketleri (#633)

- Kök `volt_ast::match_cover::dead_arms`'ta (kuralın tek yeri): canlı
  kolun değerleri (`ArmCover::keys`) önceki kolların adlandırdığı
  değerleri de taşıyordu, üretici etiketleri desenin bütün yapraklarından
  yazıyordu. Artık `keys` kolun yeni değerleridir ve `ArmCover::repeated`
  değeri önceki bir kolda (ya da kolun önceki bir alternatifinde) geçen
  yaprakları listeler; deyim `case`'i (`crates/volt-sv-emit/src/lib.rs`,
  `match_arm_label`) ve ifadenin kök konum `case`'i
  (`crates/volt-sv-emit/src/match_expr.rs`, `emit_match_case`) bu
  yaprakları yazmaz. Üçlü zincir aynı etiket listesini olduğu gibi
  kullanır. Kolun ölü olup olmadığı (W2014) aynı kuraldır, değişmedi.
- Testler: `crates/volt-ast/tests/match_cover_tests.rs` (beş birim testi;
  üçü düzeltmeden önce düşüyordu), `crates/volt-driver/tests/match_overlap_labels_tests.rs`
  issue'nun iki biçimini, üç kolda zinciri, `_` öncesi örtüşmeyi,
  `0 | _`'yi, generic sabit ve sabit adı desenini, fn gövdesini, `on`
  (register'ı tutan kol dahil) ve `comb` deyim biçimini, iç içe match'i,
  iç konumu, bool ve işaretli sınananı, `0 | 0`'ı ve geçersiz enum kodunu
  Verilator `--lint-only -Wall` ile, `volt test` ile (beş test; değerler
  ilk eşleşen kol kuralından elle) ve `volt check --format json` ile
  (yalnız bütünüyle kapsanan kolun W2014'ü) sınar. Gerçek hata derlemi
  `tests/real_bugs/633_match_partly_overlapping_arms.volt` (`volt test`);
  `tests/ui/pass/633_match_partly_overlapping_arms.volt` biçimleri toplar.

### Düzeltilen — enum değerli iç içe koşulun genişleten `as`'ı (#634)

- `emit_cast`'in enum dalı (`crates/volt-sv-emit/src/expr.rs`, tek yer)
  genişleten dönüşümde işleneni `$unsigned(...)` ile öz-belirlenimli
  yapar; aynı fonksiyon #303'te aynı genişlik dönüşüm zincirini böyle
  yalıtır. İşlenen tek bir `?:` ve iki kolu da yaprak (ad, alan, seçim,
  çağrının teli) ise ya da işlenen bir enum adıysa metin değişmez.
  Dönüşümün enum dalı daraltmaya girmez (E2009), aynı genişlikte metin
  zaten çıplaktır. #627 (fn'in `comb` içindeki ikamesinde `~` etrafında
  genişleten boyut dönüşümü) ayrı köktendir.
- Testler: `crates/volt-driver/tests/enum_cast_width_tests.rs` issue'nun
  beş biçimini, iç içe `if` ve `match`'i, `as bits<8>`'i, aynı genişlikte
  `as u2` ve `as bits<2>`'yi, 3 bitlik ve açık değerli enum'u, işlenen
  konumunu (`… as u8 + 1`), fn gövdesini, `_`'sız kapsayıcı enum match'ini
  ve kolu enum sinyali olan koşulu Verilator `--lint-only -Wall` ile ve
  `volt test` ile (beş test, geçersiz enum kodu dahil; değerler
  ADR-0074'ten elle) sınar. Gerçek hata derlemi
  `tests/real_bugs/634_enum_cast_nested_conditional.volt` (`volt test`);
  `tests/ui/pass/634_enum_cast_nested_conditional.volt` biçimleri toplar.

### Geliştirici notu — döngü değişkeninin E2005'i bir kez (#635, 2026-12-10)

- Döngü değişkeninin E2005'ini üretici verir
  (`crates/volt-sv-emit/src/loop_width.rs`). Blok içi `for`'da tanılar
  yinelemenin zinciriyle toplanır, en dıştaki döngünün sonunda katlanır
  ve ilk kopyanın yerine girer; modül düzeyinde ayrıştırıcının yeni yan
  tablosu (`GenerateInfo::loop_literals`) hangi literalin döngü
  değişkeninden geldiğini söyler, kopyaları volt-hir'in toplayıcısı
  katlar. Yan tablonun girişi düğümün kendi yazımıdır: açılım bütçesi
  değişmez. Yineleme notunun metni volt-hir'den volt-diagnostics'e
  taşındı (`iteration.rs`); tip denetimi ve üretici aynı metni yazar.
- Sabit gölgesinin bilinen boşluğu (`GAP_LOOP`) #644'e bağlandı.

### Geliştirici notu — blok içi `for`'un yineleme başına denetimi (#631, ADR-0172, 2026-12-09)

- Sabit gölgesinin bilinen boşluğu (`const_shadow_tests.rs`, `GAP_LOOP`)
  artık "tablo yineleme başına değer taşımıyor" der: tip denetimi her
  değeri denetler, ama tablonun anahtarı (ifade indeksi) bir düğüme tek
  değer taşır. Var olan derlemde sayı 143'te kaldı; bu PR'ın eklediği
  `tests/ui/pass/6311`–`6313` 34 okuma ekledi, sınır 177.
- Sürücü tablosu özdeş kaydı bir kez tutar: yineleme başına denetim her
  yinelemede aynı kaydı üretir, çift sürücü denetimi yineleme sayısının
  karesiyle büyümez.

### Geliştirici notu — tip denetiminin sabit değerleri tabloda, sabit gölgesi (#422, ADR-0171, 2026-12-09)

- `CheckedTypes` tip denetiminin değerlendirdiği her sabit değeri
  (`const_value`) ve geçerli her enum'un kodlarını (`enum_codes`) taşır.
  `volt-hir` değerlendirdiği sonucu yazar, tablo hesap yapmaz. RTL IR'nin
  Aşama 1'inin ilk adımıdır; SV üreticisi tabloyu henüz okumaz.
- Yalnız testlerin açtığı `const-shadow` özelliği (`volt` ikilisinde
  kapalı) üreticinin her sabit okumasını tabloyla karşılaştırır
  (`crates/volt-driver/tests/const_shadow_tests.rs`, `--nocapture` ile
  tablo). Derlemde (443 birim, üç SVA kipi, 6 735 karşılaştırma): (a) iki
  değer farklı 0; (b1) tablo değer vermiyor 7 (hepsi literal, donanım
  aynı; #632); (b2) tablo değer veriyor, üretici vermiyor 138 (135'i
  ifadeyi SV'ye yazar, 2'si E0003, 1'i enum kodlaması); bilinen boşluk 143
  (blok içi `for` değişkeni: tip denetimi açılan döngünün değerini
  vermiyor, #631); (c) dilin tanımladığı fark 2 (fn parametresi); köke
  eşlenmeyen kopya 418. Sayı aşılırsa ya da yeni bir (a) çıkarsa test
  düşer. Kayıt üretilen metni değiştirmez.
- ADR-0171 RTL IR tasarım notunun §10 kararlarını da kaydeder (IR yeni bir
  crate'te, sabit değer i128, tek değerlendirici tip denetiminin
  `ConstEvaluator`'ı) ve ikinci PR'ı tanımlar: üretici tablodan okur,
  #422'nin E0003/E2005 biçimleri kalkar.

## [0.1.15] - 2026-12-07

### Behavior changes

- **Davranış değişikliği.** Yerleşik bir veri primitifinin çıkışından ya
  da kaynakta yazılmış bir `raw as P` dönüşümünden okunan struct'ın
  işaretli alanı (`iN`, `sint<N>`, `Trit`) işaretli okunur (#610; sessiz
  yanlış düzeltmesi, ADR-0100). Primitif struct'ı tek paketlenmiş vektör
  olarak saklar (ADR-0087) ve çıkışı, `raw as P` gibi, yaprak başına
  dilimle açılır (ADR-0077 Karar 5 kural 9); SystemVerilog'da dilim
  işaretsizdir. 0.1.14'te `struct SP { x : i4, y : u4 }`'ü `SyncFifo`,
  `AsyncFifo`, `HandshakeSync`, `Ram`, `DualPortRam`, `AsyncDualPortRam`
  ya da `ShiftRegister`'dan geçiren bir tasarımda `f.rd_data.x as i8`
  sıfırla genişliyordu (`x = -1` 15, `x = -7` 9 okunuyordu),
  `f.rd_data.x < ((-2) as i4)` işaretsiz karşılaştırılıyordu (`x = +3`
  için doğru), `f.rd_data.x < (0 as i4)` hiç doğru olmuyordu ve
  Verilator `volt test`'i `%Warning-UNSIGNED` ile durduruyordu; böyle bir
  sözleşme `volt verify`'da `E5001` alıyordu; tanı yoktu. Aynı kökten:
  `(d as SP).x` (kaynakta yazılmış dönüşüm), `i1` ve `sint<N>` alanı, iç
  içe struct'ın alanı, `Trit` alanı, `if` kolu, tekli `-`, aritmetik.
  Şimdi alan, port ya da register alanıyla aynı biçimde işaretli okunur:
  `8'($signed(f_rd_data[7:4]))`, -1 okunur; karşılaştırma işaretlidir.
  Alanın aynı genişlikte bir `iN`'e atanması zaten doğru bitleri
  taşıyordu; SystemVerilog'da o atama da `$signed(...)` alır, değer
  değişmez; primitifin girişinde struct'ın yeniden paketlendiği
  birleştirmede de (`{$signed(d[7:4]), d[3:0]}`, birleştirmenin
  operandı işaretten bağımsızdır, bitler aynı). Etkilenen: işaretli
  alanlı bir struct'ı bu yedi primitiften geçirip ya da `as` ile
  struct'a çevirip alanı genişleten, karşılaştıran ya da aritmetikte
  kullanan tasarımlar. Yapılacak: SystemVerilog'u yeniden üretin,
  `volt test`, `volt verify` ve sentezi yineleyin. Alanı önce kendi genişliğinde bir `iN` teline alan geçici
  çözüm artık gerekmez; kalırsa aynı değeri verir.
- **Davranış değişikliği.** Ad verilmiş bir sinyal olmayan dizi değerinde
  eleman seçimi elemanı seçer (#618; sessiz yanlış düzeltmesi, ADR-0100).
  Dizi, eleman 0 alt bitlerde olan paketlenmiş vektördür (ADR-0056).
  0.1.14'te `struct UA { a : [u4; 2] }`'nin dizi alanında `[i]` seçimi,
  alan register'da değilse bit seçiyordu: yedi veri primitifinden birinin
  çıkışında `f.rd_data.a[1]` `4'(1'((f_rd_data[7:0]) >> 1))`, kaynakta
  yazılmış dönüşümde `(d as UA).a[1]` ve kullanıcı modülü örneğinin dizi
  çıkışında `u.o.a[1]`, `u.v[1]` (`v : [u4; 2]` çıkış portu) bit 1'i
  okuyordu; `d = 0xA5` için 10 yerine 0. Aynı kökten: değişken indeks
  (`a[i]`, bit i), `if` ya da `match` ifadesinin seçtiği struct'ın dizi
  alanı ve sözleşmede `prev(r).a[1]`. İşaretli eleman (`[i4; 2]`) ayrıca
  sıfırla genişliyordu. Tanı yoktu. Şimdi `f_rd_data[4 +: 4]`,
  `u_o_a[4 * (i) +: 4]`, işaretli eleman `8'($signed(d[4 +: 4]))`;
  register alanının ve portun okunuşuyla aynı. Elemanı 1 bit olan bir
  örnek çıkışı (`examples/pwm`'deki `core_pwm[0]`) artık
  `core_pwm[0 +: 1]` yazılır; aynı bit, değer değişmez. Etkilenen:
  struct'ın dizi alanını bu biçimlerde ya da bir örneğin dizi çıkışını
  indeksle okuyan tasarımlar. Yapılacak: SystemVerilog'u yeniden üretin, `volt test`,
  `volt verify` ve sentezi yineleyin. Diziyi önce bir register'a ya da
  dizi tipli bir tele alıp oradan indeksleyen geçici çözüm artık
  gerekmez; kalırsa aynı değeri verir.
- **Davranış değişikliği.** `volt verify --mode cover` bir modülde
  ulaşılmayan her cover'ı raporlar (#611; ADR-0170, ADR-0086). 0.1.14'te
  bir modülde birden çok cover ulaşılmayınca yalnız üretilen SV'de ilk
  olana `error[E5001]: cover not reached` veriliyordu; ötekilerin tanısı
  yoktu, `--format json`'da modülün öteki cover'ları, sby'nin ulaştığı
  cover'lar da, `unproven`'dı ve özet başarısız modül sayısını
  "properties failed" diye yazıyordu (iki modülde dört ulaşılmayan
  cover: `Result 2 of 6 properties failed`). Şimdi ulaşılmayan her cover
  kendi E5001'ini ve kendi `Failures:` satırını alır (SV sırasıyla;
  yerleşik bir primitifin ulaşılmayan otomatik cover'ı kullanıcının
  cover'ını artık gizlemez), aynı koşuda ulaşılan cover JSON'da `pass`,
  ulaşılmayan `fail`'dir ve özet başarısız özellik sayar (`Result 4 of 6
  properties failed`). Tanının kodu ve metni, çıkış kodu (6),
  `modules[].status` ve ADR-0086'nın otomatik cover notları
  (`needs-depth`, `not-reached`) aynıdır; BMC ve prove kipleri
  değişmez. Etkilenen: cover kipinin JSON'unu okuyan CI işleri (bir
  cover'ın durumu `unproven`'dan `pass` ya da `fail`'e döner) ve E5001
  sayısına ya da özet satırına bakan betikler. Yapılacak: `unproven`'ı
  cover kipinde "ulaşıldı mı bilinmiyor" diye okuyan bir iş artık
  `pass`/`fail`'e bakabilir.

- **Davranış değişikliği.** `volt verify`, iki saat portu aynı saate
  bağlı bir CDC primitifinin (`HandshakeSync`, `PulseSync`, `AsyncFifo`;
  `src_clk: clk, dst_clk: clk`) kontratlarını denetler (#612; ADR-0169,
  ADR-0166'yı genişletir). 0.1.14'te primitifin "iz ortasında reset yok"
  varsayımı ilk adımda başlangıç varsayımıyla (reset basılı) çelişiyordu:
  `--mode bmc` "SymbiYosys reported a tool error" ile duruyordu (sby
  `Assumptions are unsatisfiable! Status: PREUNSAT`, çıkış 3), `--mode
  prove` araç hatası veriyor ya da bitmiyordu (ölçümde `--timeout 120`'ye
  takıldı), `--mode cover` primitifin cover'larını E5001 sayıyordu (çıkış
  6); hiçbir kontrat denetlenmiyordu. Varsayım artık o saatin ilk
  kenarından sonra başlar: primitifin kontratları ve modülün kendi
  kontratları denetlenir, doğru tasarım bmc'de geçer (çıkış 0), yanlış bir
  kontrat karşı örnek verir (E5001, çıkış 6). `--mode prove`'da
  HandshakeSync'in ve PulseSync'in kontratları kanıtlanır; AsyncFifo'nun
  doluluk kontratı tümevarımla kapanmaz (E5002, çıkış 7). Kimi etkiler: tek saat
  portlu bir modülde CDC primitifinin iki saatini aynı porta bağlayan ve
  `volt verify` koşan herkes; araç hatası ya da E5001 yerine gerçek bir
  sonuç görürler. Yapılacak bir şey yok; tek saatte `Handshake<T>` ya da
  `SyncFifo` daha az gecikmelidir. `volt check`, `volt build`, iki saatli
  modüllerin formal SV'si ve öbür tek saatli modüllerinki değişmez.

### Düzeltilen — cover kipinde her cover'ın raporu (#611)

- `volt verify --mode cover`, sby'nin bildirdiği bütün ulaşılmayan
  cover'lar için birer E5001 yazar; bir cover'ı düzeltip yeniden koşunca
  sıradakiyle karşılaşmak gerekmez. Ayrıntı yukarıda, "Behavior
  changes".

### Düzeltilen — aynı saate bağlı CDC primitifinin formal doğrulaması (#612)

- `volt verify`'ı sby ile koşan testler
  `crates/volt-driver/tests/verify_same_clock_cdc_tests.rs` (araç işinde
  zorunlu; her primitif otomatik ve ham reset'le, yanlış bir kontratla
  negatif denetim); üreticinin biçimi `same_clock_cdc_formal_tests.rs`.
- `docs/spec/cli-contract.md` §8a bu davranışı yazar (#623; başlangıç
  durumu: aynı saatli primitifin varsayımı).

### Düzeltilen — primitif çıkışındaki struct'ın işaretli alanı (#610)

- Struct'ın `raw as P` dilimi işaretli yaprakta yaprağın kendi tipine
  dönüştürülür (`structs/value.rs`, tek yer); primitif çıkışı ve kaynakta
  yazılmış dönüşüm bu kuraldan geçer (yukarıdaki madde). İşaretli
  olmayan yaprağın ve işaretli alanı olmayan struct'ın SystemVerilog'u
  değişmez.
- Testler: gerçek hata derlemi
  `tests/real_bugs/610_prim_struct_signed_field.volt` (genişletme, sıfırla
  ve -2 ile karşılaştırma; `volt test`);
  `tests/ui/pass/610_prim_struct_signed_field.volt` yedi primitifin her
  birinde genişletmeyi, iki karşılaştırmayı ve aritmetiği, ayrıca aynı
  kökten biçimleri toplar (Verilator lint temiz); değerler Verilator'da ve
  SystemVerilog metni araçsız
  `crates/volt-driver/tests/prim_struct_signed_field_tests.rs`'te. Tekli
  `-` aynı testte, satır içi bir tasarımla sınanır: genişlik gölgesi
  (ADR-0136) her işaretli `x`'in `-x`'ine üreticinin kaba genişliğini
  kaydeder (#610'dan eski, SystemVerilog'da görünmeyen bir ayrışma).

### Düzeltilen — struct'ın dizi alanında ve örnek çıkışında eleman seçimi (#618)

- Eleman seçimi, tabanı paketlenmiş bir dizi olduğunda elemanı seçer
  (`expr.rs`, `Emitter::packed_view`, tek yer): modülün paketlenmiş
  dizisi, kullanıcı modülü örneğinin dizi tipli çıkışı (`instance.rs`
  çıkış portunun eleman imzasını tutar; bu kök `raw as P` dilimine bağlı
  değildir ve struct'sız `u.v[1]`'de de görünür), struct'ın dizi
  yaprağının ham değerden dilimi (`structs/value.rs` dilimi not eder),
  kolları böyle olan `if`/`match` ve `prev()`. Dizi olmayan tabanda ve
  register alanında SystemVerilog değişmez.
- Testler: gerçek hata derlemi
  `tests/real_bugs/618_struct_array_field_element.volt` (FIFO, dönüşüm,
  register ve örnek çıkışı; `volt test`);
  `tests/ui/pass/618_struct_array_field_element.volt` yedi primitifin her
  birinde sabit ve değişken indeksi, dönüşümü, alanın struct içindeki
  konumunu, örnek çıkışlarını, `if`, `match`, `prev()` ve işaretli
  elemanı toplar; SystemVerilog metni araçsız ve değerler Verilator'da
  `crates/volt-driver/tests/struct_array_field_element_tests.rs`'te,
  işaretli eleman ayrı bir testte (eleman 1 seçilir ve işaretle
  genişler).

### Belgeler — yerleşik primitiflerin ölçülmüş davranışı (#613, #614)

- `volt explain stdlib` (EN/TR): `DualPortRam` artık "bir yazma, bir
  okuma portu" değil, tek saatte iki okuma/yazma portu (A, B);
  `Counter` satırı `clear` ve `overflow`'u, `ShiftRegister` satırı
  `shift_en` ve `taps`'i anar. Dil sunucusunun hover ve tamamlama metni
  bu satırla başlar: tanım tek yerde yazılır, iki liste bir testle aynı
  tutulur (#613).
- `docs/stdlib.md`, v0.1.14 primitif incelemesinin ölçümleriyle (bakımcı
  kararı: bugünkü davranış belgelenir, devreler değişmez; seçenekler
  v0.2.0 için #614'te): tüm birlerde aynı çevrimde gelen `clear` ve
  `enable` `overflow` vermez; `EdgeDetect`'in geçmiş register'ı reset'te
  0'dır ve reset boyunca yüksek bir sinyal reset sonrasında bir `rising`
  verir; `Ram` ve `DualPortRam` reset sırasında yazmaz,
  `AsyncDualPortRam` yazar; `PulseSync`'in `pulse_in`'i bir çevrimliktir,
  yakın darbeler kaybolabilir ya da birleşebilir; `HandshakeSync`'in
  port tablosu, `busy` ve `valid`in tanımı, meşgulken `send`'in yok
  sayılması ve eşit hızdaki süreler; `AsyncFifo`, `HandshakeSync` ve
  `PulseSync`'in kontratları iki ayrı saate bağlıyken `--mode
  prove`'da `E5002` verir (yalnız `bmc`); her primitif için
  kontratların neyi denetlediği;
  `DualPortRam` iCE40'ta blok RAM'e eşlenmez.
- `W3005`'in etiket ve help metni ile `volt explain W3005` (EN/TR) aynı
  ölçümü söyler: sık darbeler kaybolabilir ya da birleşebilir, `pulse_in`
  her olay için bir kaynak çevrimi yüksek tutulur. Tanının kodu ve ne
  zaman çıktığı değişmez.
- Kitap: "Contracts and formal verification" ve "Known limitations"
  (Formal verification) iki saatli üç primitifin kontratlarının
  `--mode prove` ile kanıtlanmadığını söyler.
- Testler: `crates/volt-driver/tests/stdlib_documented_behaviour_tests.rs`
  belgelenen davranışları Verilator'da (`volt test`) ve SymbiYosys'te
  (`bmc`, `prove`) sabitler; devre değişirse belge ile test birlikte
  kırılır. `crates/volt-lsp/tests/stdlib_docs_tests.rs` explain listesi
  ile dil sunucusunun aynı primitifleri aynı satırla anlattığını denetler.

### Geliştirici notu — LibAFL denemesi: aynı fuzz hedefi ikinci bir motorla yedi gece (#457, ADR-0168, 2026-12-07)

- Yeni gece işi `fuzz-libafl-nightly.yml` (19:23 UTC, zorunlu denetim
  değil) `parse_never_panics`'i, hedef dosyası değişmeden, LibAFL'ın
  `libafl_libfuzzer` çalışma zamanıyla (ayrı paket `fuzz-libafl/`,
  sürüm =0.16.1) 30 dk fuzz eder. Kendi derlem zinciri vardır; libFuzzer
  zincirini salt okur. `ci.yml`'in fuzz işi ve `fuzz-nightly.yml`
  değişmez.
- `scripts/ci/fuzz_health.py check --engine libafl` ADR-0143'ün
  kurallarını LibAFL'ın loguna uygular; `compare` her gece iki motorun
  tablosunu (aynı libFuzzer ikilisiyle cov/ft, derlem, LibAFL'ın
  libFuzzer derlemine eklediği kapsam, exec/s, bulunanlar) özete yazar,
  eksik parçada düşer. libFuzzer işlerinin çıktısı aynı kalır.
- Yedi geçerli geceden sonra ADR-0168'in ölçütleriyle karar verilir; iş
  2026-12-31'den sonra fuzz etmeden kırmızı olur.

## [0.1.14] - 2026-12-06

### Behavior changes

- **Davranış değişikliği.** Bir struct `const`'unun alanı ve bir sabit
  dizinin elemanı, tasarım onları nerede kullanırsa kullansın, derleme
  zamanındaki değeriyle ve bildirilen tipinin genişliğinde yazılır; skaler
  `const` gibi (#600; const-eval.md §4, ADR-0167 Karar 1: ara değerler
  kesin). 0.1.13'te başka bir sabitten hesaplanan alan üretilen
  SystemVerilog'a ifadesiyle, kullanıldığı yerin genişliğinde gidiyordu:
  `const A : u8 = 255`, `const Q : P = P { a: (A + 1) / 2 }` ile derleme
  zamanı `Q.a`'yı 128 sayıyor, ama `y = Q.a` u8 çıkışta
  `(8'd255 + 8'd1) / 8'd2` = 0 oluyordu; reset değerinde (`reg g : u8 =
  Q.a`), struct portunda (`Child { p: Q }`, `p = Q`), bütün struct'ın
  reset değerinde ve karşılaştırmasında (`Q == P { a: 128 }`) da 0; u16
  çıkışta, indekste (`x[Q.a]`) ve `Q.a == 128`'de 128. Aynı kökten:
  iç içe struct (`N.p.a`), başka bir struct sabitinin alanını okuyan alan
  (`R.b = Q.a + 1`, 0.1.13'te 1), i8 alanı (`(B + 1) / 2`, B = 127:
  0.1.13'te -64), generic modülde kullanılan alan, dizi alanının
  struct portu ve reset değeri, bütün sabit dizinin reset değeri
  (`reg r : [u8; 2] = T`, `T = [(A + 1) / 2, 1]`: 0.1.13'te `r[0]` = 0),
  değeri `if` ya da `match` olan struct ya da dizi sabiti, değeri `match`
  olan alan (`P { a: match A == 255 { true => (A + 1) / 2, _ => 0 } }`:
  atamada `case`'e açılıyor, kolu u8'de hesaplanıyordu); hepsi tanısız. Değeri bir
  sabitin adı olan alan (`P { a: QA }`) da artık o sabiti okur: 0.1.13'te
  modülde aynı adlı bir port varsa (`in QA : u8`, yalnız `W1002`) portu
  okuyordu. Şimdi her kullanım derleme zamanındaki değeri verir. Değeri
  SystemVerilog üreticisinin henüz katlayamadığı bir alan ya da eleman
  (`as`, `~` ya da `clog2` gibi bir çağrı içeren; `P { a: 200 as u8 }`,
  `[7 as u8, 1]`) artık `E0003` alır: "not supported yet: constant 'Q.a'
  whose value the SystemVerilog emitter cannot fold" (dizi elemanında
  `'T[0]'`); reason nedenini, help değeri tamsayı literali olarak yazmayı
  söyler. 0.1.13'te böyle bir alan ifadesiyle yazılıyor (`as` ve `~`
  çoğu zaman doğru değerle), `clog2`'li olanı başka bir `E0003`
  ("function calls inside expressions") alıyordu. Etkilenen: alanını ya
  da elemanını başka bir sabitten hesaplayan struct ve dizi sabitleri
  kullanan tasarımlar; donanımdaki değerleri değişebilir, derleme
  zamanındaki değere döner. Bool alanın yazımı `1'b1` yerine `1'd1`
  olur (değer aynı, skaler bool `const` gibi). Yapılacak: alanı `as`,
  `~` ya da çağrı içeren tasarımda değeri tamsayı literali olarak yazın
  (`P { a: 200 }`). Literal ve aritmetikle yazılan alanların değeri
  değişmez.

- **Davranış değişikliği.** SystemVerilog üreticisinin katlayamadığı bir
  enum varyantı değeri artık `E0003` alır (#498; hataya kapalı üretici,
  ADR-0160; katlanamayan sabite E0003, ADR-0083). Tip denetimi değeri
  hesaplıyor, ama üretici sabitleri kendi değerlendiricisiyle katlıyor
  ve `as`, `clog2`, `~` henüz onda yok. 0.1.13'te
  `enum E : u8 { A = 5 as u8, B = 9 }` (ya da `A = clog2(32)`,
  `A = ~K & 7`) `volt check` ve `volt build`'den çıkış 0 ile geçiyor,
  üretilen SystemVerilog enum portunu 1 bit bildiriyor ve `E_A`, `E_B`'yi
  bildirmeden kullanıyordu; Verilator reddediyordu (`volt test` çıkış
  3). Kimi register'da, `match`'te ya da cast'te kullanımı da yanıltıcı
  bir `E2005` ya da "path and tuple patterns" `E0003`'ü alıyordu. Şimdi
  `volt check` ve `volt build` çıkış 1 ile durur, SystemVerilog yazılmaz;
  tanı değerin üstündedir ve tasarımın kullandığı her enum için bir kez
  verilir: "not supported yet: enum variant 'E::A' whose value the
  SystemVerilog emitter cannot fold". Kullanılmayan bir enum SystemVerilog'a
  inmez ve tanı almaz. Etkilenen: varyant değerini `as`, `clog2`, `~` ya
  da bunlarla kurulmuş bir `const` ile yazan tasarımlar; bunların çıktısı
  zaten derlenmiyordu. Yapılacak: değeri tamsayı literali olarak yazın
  (`A = 5`). Literal, const adı ve aritmetikle yazılan değerlerin (`A = K`,
  `A = K + 1`) çıktısı değişmez.

- **Davranış değişikliği.** Tip denetimi, değeri derleme zamanında
  bilinen bir kaydırma miktarını, indeksi ve sabiti `as`'ın kestiği,
  `~`'nin işleneninin tipinde verdiği ve değer biti kaybetmeyen `<<`'nun
  verdiği değerle denetler (#422; ADR-0167). 0.1.13'te sabit
  değerlendirme `as`'ı yok sayıyor, `~`'yi sonsuz genişlikte alıyor
  (`~5` = -6) ve `1 << 127`'yi i128'in işaret bitine kaydırıyordu; üretilen
  SystemVerilog doğruydu, tanılar yanlış değeri söylüyordu. Değişen
  sonuçlar (`x : u8` kaydırmada):
  - `x << (9 as u3)`: miktar 1. Yanlış "hep 0" `W2013` artık yok;
    kesmenin `W2010`'u kalır.
  - `x[K as u3]` (`K : i8 = -1`; `E2003`'ün yardımının işaretli indeks
    için verdiği kod): indeks 7, geçerli. 0.1.13'te `E2006` "index -1"
    ile reddediliyordu. Üretilen SystemVerilog bit 7'yi seçer (#595,
    aşağıda).
  - `const K : u32 = 5 as u2` ile `x[K]` (`x : [u8; 4]`): `E2006` "index 5"
    yerine, SystemVerilog üreticisi `as`'lı sabiti katlayamadığı için
    `E0003` (önceki gibi `x << K`'daki red).
  - `x >> (K as u8)` (`K : i8 = -1`): miktar 255, sonuç hep 0. Yeni bir
    `W2013`; 0.1.13'te tanı yoktu.
  - `x[~K]` (`K : u8 = 5`, `x : bits<300>`): indeks 250, geçerli.
    0.1.13'te `E2006` "index -6" ile reddediliyordu. `x[~(K + 1)]`
    (`x : bits<8>`) `E2006` alır, artık doğru değerle: "index 505"
    (`K + 1` dokuz bittir, üretici de `~(9'd5 + 9'd1)` yazar).
  - `x >> (1 << 127)` ve `const Q : uint<128> = 1 << 127`: `E2022`
    (derleme zamanı taşması). 0.1.13'te birincisi `E2024` "invalid shift
    amount: -170141183460469231731687303715884105728" alıyor, ikincisi
    tanısız kabul ediliyordu.
  - `const C : u8 = 1 << (257 as u8)`: miktar 1, `C` = 2 (yalnız
    kesmenin `W2010`'u). 0.1.13'te `E2024` "invalid shift amount: 257".
  - `enum E : u16 { A = ~(K + 1), B = 9 }` (`K : u8`): yine reddedilir,
    ama `E2010` "-7 is negative" (yanlış değer) yerine `E2021` alır. Enum
    düzeni değeri tip denetiminden önce hesaplar ve bileşik işlenenin tipi
    orada bilinmez (ADR-0167 Karar 3); ileti bu nedeni söyler (#542): "the
    value of variant 'E::A' depends on the type of the operand of '~',
    which the enum layout does not know yet". Değeri tamsayı literali
    olarak yazın.
  - `const J : u32 = ~(K + 1)` ile `x[J]`: yine reddedilir, ama `E2006`
    "index -7" (yanlış değer) yerine, SystemVerilog üreticisi `~`'li
    sabiti katlayamadığı için `E0003` alır. Sabitin değeri tip
    denetiminden önce hesaplanır, bileşik işlenenin tipi orada bilinmez.

  Etkilenen: `as` ya da `~` ile yazılmış bir sabiti kaydırma miktarı ya
  da indeks olarak kullanan, ya da değer biti kaybeden bir `<<` yazan
  tasarımlar. Yapılacak: yeni bir `W2013` miktarın bütün bitleri dışarı
  attığını söyler (önce de öyleydi); yeni bir `E2022` için daha küçük bir
  değer yazın.

- **Davranış değişikliği.** Bir sabit adının `as` dönüşümü
  (`x[K as u3]`, `const K : i8`) geçerli SystemVerilog üretir (#595).
  Sabit SystemVerilog'da literale katlanır; 0.1.13'te üretici dönüşümü
  bir sinyalinki gibi yazıp o literalden bit seçiyordu:
  `x[(-8'sd1)[2:0]]` (K = -1), `x[8'sd1[2:0]]` (K = 1), işaretli
  genişletmede `{{8{(-8'sd1)[7]}}, (-8'sd1)}`. `volt check` ve
  `volt build` çıkış 0 ile geçiyor, Verilator ve Yosys dosyayı
  reddediyor, `volt test` ve `volt verify` orada duruyordu. Şimdi
  dönüşüm boyut dönüşümüyle yazılır (`x[$unsigned(3'((-8'sd1)))]`, değer
  7; `16'((-8'sd1))`, değer -1), bileşik sabit ifadenin (`(K + 0) as u3`)
  zaten aldığı biçimle. Etkilenen: bir sabiti, bir fonksiyona sabit
  argümanı ya da bir sabite katlanan başka bir adı `as` ile daraltan ya da
  işaretli kaynaktan genişleten tasarımlar; indeks, parça seçimi, aralık,
  kaydırma miktarı, atama, karşılaştırma, aritmetik, reset değeri, port
  bağlaması. Bunların çıktısı derlenmiyordu. Yapılacak bir şey yok;
  `E2003`'ün işaretli indeks için önerdiği `x[K as u3]` artık uçtan uca
  çalışır. Sinyalin dönüşümü (`a as u3` → `a[2:0]`) değişmez.

- **Davranış değişikliği.** Bir `const`'taki kaydırmanın tanıları (#542;
  yanlış tanı düzeltmesi, ADR-0100; ADR-0149 Karar 2 ve 6, ADR-0167).
  Kabul edilen girdi ve çıkış kodları değişmez; değişen, tanıların sayısı
  ve metni:
  - İşaretli tipli bir sabit miktar (`const K : i8 = -2` ile `const C :
    u8 = 1 << K`; `const K : i16 = 200` ile `5 >> K`) 0.1.13'te `E2003`'ün
    yanında `E2024` de alıyordu: tek hataya iki tanı. Şimdi tasarımın
    içindeki gibi yalnız `E2003` alır (işaretli tip kuralı, negatif değer
    kuralından önce bakar).
  - Tipli bir değerin 128 ve üstü kaydırması (`const A : u8 = 5` ile
    `const C : u8 = A >> 200`, ya da `5u8 >> 200`) 0.1.13'te `E2024`'ün
    yanında `W2013` de alıyordu. Şimdi yalnız `E2024`: reddedilen miktara
    `W2013` ayrıca çıkmaz.
  - `E2024`'ün metni nedeni söyler. 0.1.13'te `const C : u8 = 5 >> 200`
    "shift must be in the range 0..128", reason "the result exceeds the
    i128 range", help "use a smaller shift amount" alıyordu; sonuç 0'dır.
    Şimdi etiket "constant evaluation takes a shift amount from 0 to 127",
    reason "constant evaluation computes with 128-bit integers; the result
    of this shift would be 0", help "write the result in place of the
    shift: 0" (negatif değerin `>>`'sinde -1). Sıfır olmayan değerin `<<`'si
    (`1 << 200`) 128 bite sığmaz: reason bunu söyler, help "use a shift
    amount from 0 to 127".
  - `enum E : u16 { A = ~(K + 1), B = 9 }` yine `E2021` alır; ileti nedeni
    söyler (yukarıdaki #422 maddesi).

  Etkilenen: `volt check --format json` çıktısında tanı kodlarını sayan
  araçlar; yukarıdaki biçimlerde bir tanı eksik çıkar. Yapılacak: yok;
  `const C : u8 = 5 >> 200` için help'in dediği gibi sonucu yazın
  (`const C : u8 = 0`), işaretli miktarı `E2003`'ün help'indeki gibi
  işaretsize çevirin.

- **Davranış değişikliği.** Sabitten bit, aralık ya da parça seçimiyle
  yazılmış bir indeks ve parça seçimi başlangıcı artık sınır denetimi
  alır (#500; sessiz yanlış düzeltmesi, ADR-0100; ADR-0167 Karar 6).
  0.1.13'te tip denetiminin sabit değerlendiricisi sabitten seçimi
  (`K[2:0]`, `K[7:4] +: 2`) sabit saymıyordu; indeksin değeri olmayınca
  sınır denetimi atlanıyordu. `const K : u8 = 0xA5` ile `b[K[2:0]]`
  (`b : u4`, indeks 5) ve `c[K[7:4] +: 2]` (`c : u8`, bitler 10..11)
  tanısız derleniyor, `volt test`'te 0 okuyordu; aynı indeks literal
  olunca (`b[5]`) `E2006`'ydı. Dizi indeksinde (`a[K[2:0]]`, `a : [u8;
  4]`), başlangıcı sınır içinde ama ucu dışında kalan parça seçiminde
  (`c[K[2:0] +: 4]`) ve atamanın sol tarafında (`w[K[2:0]] = true`)
  Verilator `volt test`'i `SELRANGE` ya da `WIDTHTRUNC` ile durduruyordu.
  Şimdi hepsi literal biçimin `E2006`'sını aynı metinle alır: "index 5
  out of bounds (width 4)", "index 11 out of bounds (width 8)". Seçimin
  değeri `(K >> alt) & (2^w - 1)`'dir; iç içe seçim (`K[7:4][3:1]`),
  const adı zinciri (`const J : u8 = K` ile `J[2:0]`), seçimin içinde
  sabit aritmetik (`(K[2:0] as u3) + 1`), `as`'ın kesmesi ve `~` bu
  değerle hesaplanır; taban sabitin `as`'ı (`(K as u8)[2:0]`) ya da sabit
  dizinin elemanı (`ARR[0][2:0]`) da olabilir. Tabanı sabit aritmetiği
  olan seçim (`((K - 0xA6) >> 1)[8:7]`) 0.1.13'teki gibi denetlenmez:
  sıfırın altına inen ara değerde tip denetiminin değeri donanımınkinden
  ayrışabilir (#490). Değişmeyenler: sınır içindeki indeks aynı biti
  okur, üretilen SystemVerilog aynıdır; sabitten seçim başka bir sabit
  konumunda (const öğesi `const L : u4 = K[3:0]`, `bits<K[3:0]>`, enum
  değeri, aralık sınırı `c[K[2:0] : 0]`, parça genişliği) yine
  değerlendirilmez ve 0.1.13'teki tanıyı alır (`E2021`, `E2008`); kendi
  sınırı dışındaki seçim (`b[K[9:7]]`) yine yalnız kendi `E2006`'sını
  alır. Etkilenen: sınır dışı bir indeksi sabitten seçimle yazan
  tasarımlar; donanımda 0 okuyorlardı. Yapılacak: indeksi düzeltin;
  `E2006`'nın help'i geçerli aralığı söyler.

- **Davranış değişikliği.** Değeri derleme zamanında bilinen ve negatif
  olan bir kaydırma miktarı, tipi ne olursa olsun `E2024` alır (#490;
  sessiz yanlış düzeltmesi, ADR-0100; ADR-0167 Karar 5, ADR-0149 Karar
  6'nın "literal tipli miktar" koşulu kalkar). 0.1.13'te `const K : u8 =
  3` ile `w >> (K - 4)` tanısız derleniyordu: `K - 4`'ün tipi esnek `u9`
  olduğu için negatif değer kuralı ona bakmıyordu, SystemVerilog üreticisi
  miktarı çıplak -1 yazıyordu (`w >> (-1)`) ve SystemVerilog bunu 2^32 - 1
  bit kaydırma okuyordu: 600 bitlik bir `w`'de sonuç, aynı çıkarmanın
  sinyallerle verdiği 511 bitlik kaydırmadan farklıydı (`volt test` ile
  ölçüldü). Aynı biçim `<<`'da, sabit zincirinde (`const J : u8 = K + 1`
  ile `w >> (J - 6)`), tipli bir sabitle kurulan generic ifadede (`const N
  : u8 = 4`, `G<3>` içinde `x >> (M - N)`) de geçerlidir. Şimdi bunlar
  `E2024` "invalid shift amount: -1" alır, bir kez; işaretli tipli miktar
  yine yalnız `E2003` alır, üst düzey bir `const`'taki negatif miktarı yine
  sabit değerlendirme bildirir. Değeri tipine sığmayan bir `const` adı
  (`const D : u8 = K - 4` ile `w >> D`; 0.1.13'te `w >> (-8'd1)`, 255 bit)
  yalnız bildirimdeki `E2010`'u alır (#214); miktar olarak kullanımı
  ikinci tanı almaz. Etkilenen: kaydırma miktarını sıfırın altına
  inen bir sabit ifadeyle yazan tasarımlar; korpusta böyle bir dosya yok.
  Yapılacak: miktara genişliğini verin, `w >> ((K - 4) as u9)` (511 bit
  kaydırır, 0.1.13'ün kaydırmasından farklı olarak sinyallerle aynı), ya
  da sıfırın altına inmeyen bir sabit yazın. Değişmeyen: `as`'lı ve
  `~`'li miktar negatif sayılmaz (`x >> (S as u8)` `S : i8 = -1` ile 255,
  `x >> ~B` `B : u8 = 5` ile 250); atamada ve karşılaştırmada `K - 4`
  sinyalle aynı kalır (`e : u16 = K - 4` 65535, `(K - 4) > 100` doğru);
  `x[K - 4]` yine `E2006` "index -1" alır.

- **Davranış değişikliği.** Türüne sığmayan bir `const` öğesi artık
  `E2010` alır (#214; sessiz yanlış düzeltmesi, ADR-0100; ADR-0167 Karar
  1, const-eval.md §4). 0.1.13'te `const A : u8 = 255` ile `const B : u8
  = A + 1` kabul ediliyordu: derleme zamanı `B`'yi 256 görüyordu (`const
  BIG : bool = B > 255` doğru, `bits<B>` 256 bit), üretilen
  SystemVerilog ise `B`'yi kullanıldığı yerin genişliğinde yazıyordu: 8
  bitlik çıkışta ve reset değerinde 0, 16 bitlik çıkışta 256; `x[B]` (`x
  : bits<300>`) sınır denetimini 256 ile geçip bit 0'ı okuyordu. Şimdi
  `volt check` ve `volt build` çıkış 1 ile durur; tanı değeri hesaplayan
  ifadenin üstündedir: "the value 256 of 'B' does not fit in u8 (maximum
  255)", etiket "evaluates to 256 at compile time", help "use a value
  from 0 to 255, or declare B with a wider type". İşaretsiz tipte negatif
  değer "(minimum 0)" ve "or declare C with a signed type" der; işaretli
  tipte help aralığı verir ("from -128 to 127"). Dizi elemanı ve struct
  alanı kendi tipine sığmalıdır (ileti `'T[1]'`, `'Q.a'`; struct alanında
  help alanın bildirimini adlandırır: "declare P.a with a wider type").
  Ara değerler kesindir, yalnız sonuç denetlenir: `const C : u8 = (A +
  1) / 2` 128'dir ve kabul edilir. Literal aritmetiğinin `E2010`'u
  (`const B : u8 = 255 + 1`) değişmez; aynı yere ikinci tanı çıkmaz.
  `E2010` alan bir sabitin (literal aritmetiğininki dahil) değeri sonraki
  denetimlere verilmez, hata yalnız bildirimde görünür: 0.1.13'te `const
  L : u8 = 255 + 1` ile `x[L]` ayrıca `E2006` "index 256" alıyordu;
  değeri ona bağlı sabit, `bits<D>`'nin `E2025`'i, başka bir sabitteki
  `E2024` ve `E2023` de çıkmaz.
  Etkilenen: başka sabitlerden hesaplanan ve sonucu bildirilen tipine
  sığmayan bir `const` yazan tasarımlar, sabit kullanılmasa da; bunların
  donanımı derleme zamanının değerinden farklıydı. Ayrıca bileşik
  işlenenli `~` ile yazılmış bir `const` (`const NK : u8 = ~(K + 1)`, `K
  : u8 = 5`) 505 değeriyle `E2010` alır (ADR-0167 Karar 3: `K + 1` dokuz
  bittir); 0.1.13'te `volt check`'ten geçiyor, tasarımda kullanılınca
  `E0003` alıyordu. Örneklerde, şablonlarda, kitapta ve `tests/ui/pass`'te
  reddedilen dosya yok. Yapılacak: sabiti daha geniş bir tiple bildirin
  ya da tipine sığan bir değer yazın; 0.1.13'ün dar çıkıştaki değeri
  isteniyorsa onu literal olarak yazın (`const B : u8 = 0`).

- **Davranış değişikliği.** Daraltan bir boyut dönüşümünün üstündeki,
  değeri genişliğe bağlı işlem Yosys'te de IEEE 1800'ün verdiği değeri
  alır (#604; sessiz yanlış düzeltmesi, ADR-0100). Üretici bir sabitin
  aralık seçimini (`K[7:6]` → `2'((8'hA5) >> 6)`), bir sabit adının
  `as`'ını (`3'(8'd250)`, #595) ve bileşik bir değerin seçimini ya da
  `as`'ını (`4'(9'(x) + 9'(y))`) daraltan bir boyut dönüşümüyle yazar.
  Yosys 0.66 böyle bir dönüşümün işleneninin genişliğini çevresindeki
  bağlama da katar. 0.1.13'te `const K : u8 = 0xA5` ile
  `~K[7:6] == (1 as bits<2>)` için yazılan `~(2'((8'hA5) >> 6)) == 2'd1`'i
  Yosys `~`'yi 8 bitte hesaplayıp 0'a katlıyordu, Verilator 1 veriyordu;
  `b[~K[7:6]]`'yi Yosys aralık dışından okuyordu ("Range select out of
  bounds" uyarısı). `volt verify` tutan bir sözleşmeye `E5001` veriyor,
  tutmayanı (`invariant: !z`) doğruluyordu; Yosys ile sentez aynı yanlış
  devreyi çıkarıyordu; tanı yoktu. Şimdi böyle bir işlem kendi
  genişliğinde ikinci bir boyut dönüşümüyle yazılır:
  `2'(~(2'((8'hA5) >> 6))) == 2'd1`. Aynı Yosys bölgesindeki öbür işlenen
  de kesilir: `~b == (x + y) as u4` artık `4'(~b) == 4'((x + y))`.
  Kesilen işlemler: işaretsiz `~`, işaretsiz `-`, `<<`, genişlikleri
  farklı işlenenli `+`, `-`, `*`; işaretli `~`, tekli `-`, `>>`, `&`,
  `|`, `^` ve `!` Yosys'te zaten doğruydu ve değişmez. Konumlar:
  karşılaştırma, indeks, parça seçimi başlangıcı, kaydırma miktarı,
  `>>`'nin sol işleneni, aritmetik, genişletme, `if` ve `match` kolları;
  atama, port bağlaması ve reset değeri de aynı biçimi alır (bunlar
  Yosys'te doğruydu). Verilator'ün değerleri değişmez: IEEE 1800'de işlem
  zaten o genişliktedir. Etkilenen: bu biçimleri yazıp `volt verify`'ı ya
  da Yosys ile sentezi kullanan tasarımlar. Yapılacak: SystemVerilog'u
  yeniden üretin, 0.1.13 çıktısıyla alınan `volt verify` sonuçlarını ve
  sentezi yineleyin. Dönüşümün işleneni işlemden geniş değilse çıktı
  değişmez (örnekler, şablonlar, test korpusu ve kitabın `volt` blokları
  aynı SystemVerilog'u alır).

### Düzeltilen — daraltan boyut dönüşümünün üstündeki işlem Yosys'te (#604)

- 0.1.13'te Yosys 0.66 sabitin aralık seçiminin bit tersini
  (`~K[7:6]`) ve aynı kökten biçimleri yanlış genişlikte katlıyordu;
  `volt verify` ve sentez etkileniyordu (yukarıdaki madde). Verilator ve
  `volt test` doğruydu.
- Gerçek hata derlemi: `tests/real_bugs/604_const_range_select_bit_not.volt`
  (Verilator ile `volt test`, sby ile
  `crates/volt-driver/tests/narrowing_cast_yosys_tests.rs`).
  `tests/ui/pass/604_narrowing_cast_width_dependent.volt` konumları toplar
  (Yosys uyarısız okur, Verilator lint temiz). 25 biçimin elle hesaplanan
  değeri aynı testte sby ve Verilator ile sınanır; tutmayan bir
  sözleşme `E5001` alır.

### Düzeltilen — struct sabitinin hesaplanmış alanı (#600)

- SystemVerilog üreticisi struct sabitinin alanını ve sabit dizinin
  elemanını skaler `const`'un yoluyla yazar: ortak sabit değerlendiricinin
  değeri, bildirilen tipin genişliğinde (ikinci bir değerlendirici yok,
  ADR-0137). `volt explain E0003` alanı ve elemanı da anlatır.
- Testler: gerçek hata derlemi
  `tests/real_bugs/600_struct_const_computed_field.volt` (u8 ve u16 çıkış,
  reset değeri, struct portu, indeks, karşılaştırma; `volt test`);
  `tests/ui/pass/600_aggregate_const_leaf_values.volt` (aynı kökten
  biçimler) ve `tests/ui/fail/600_aggregate_const_leaf_cannot_fold.volt`
  (`as`, `~`, `clog2`, `if` ya da `match` içinde, dizi elemanı); değerler
  Verilator'da (değeri `if` ya da `match` olan sabit dizinin reset değeri
  dahil), metin, ad kapsamı, tipine sığmayan alanın yalnız `E2010`
  alması (#214) ve `volt explain`
  `crates/volt-driver/tests/aggregate_const_leaf_tests.rs`'te.

### Düzeltilen — sabitten seçimle yazılmış indeksin sınır denetimi (#500)

- Testler: `crates/volt-driver/tests/const_select_index_tests.rs` (iki
  dilde metin, literal biçimle aynı tanı, kapsam biçimleri, değişmeyen
  sabit konumları; sınır içindeki biçimlerin donanımdaki değeri
  Verilator'da); `tests/ui/fail/500_const_select_index_out_of_bounds.volt`,
  `tests/ui/pass/500_const_select_index_in_bounds.volt`; gerçek hata
  derlemi `tests/real_bugs/500_const_select_index.volt`.
- Açık kalan: tek bit seçimi (`K[0]`) tipi gibi `bool`'dur; `bool` bir
  indeks olunca (`d[K[0]]`, `d[true]`, `d : u1`) sınır denetimi yoktur.
  `bool` indeksin kuralı #481'de karar bekliyor.

### Düzeltilen — negatif sabit kaydırma miktarı (#490)

- Testler: `crates/volt-hir/tests/negative_shift_amount_tests.rs` (tipli
  miktar, sabit zinciri, tipli sabitli generic argüman, kuralların sırası
  ve tanı sayısı, `as` ve `~`, atama, karşılaştırma ve indeks, tipli
  miktarın taşması, tipine sığmayan `const`'ın miktar olarak kullanımında
  yalnız `E2010`); `tests/ui/fail/490_negative_const_shift_amount.volt`
  (`crates/volt-driver/tests/const_shift_diagnostic_tests.rs`),
  `tests/ui/pass/490_const_shift_amount_type_rule.volt`; Verilator'da
  `(K - 4) as u9`'un 511, `S as u8`'in 255, `~B`'nin 250 kaydırması
  `crates/volt-driver/tests/negative_shift_amount_sim_tests.rs`'te; gerçek
  hata derlemi `tests/real_bugs/490_negative_const_shift_amount.volt`.
- `volt explain E2024` düzeltildi: özet "negative or not smaller than the
  value's width" diyordu ve örneği (`const Y : u8 = X << 9`) aslında
  `W2013` alıyordu. Şimdi `E2024`'ü değeri bilinen negatif miktar ve sabit
  bildiriminde 128 ve üstü miktar olarak anlatır; örnek `x >> (K - 4)`,
  çözüm `x << 1` ya da `x >> ((K - 4) as u9)` (örnek ve çözüm derleyicide
  sınanır).
- Kitap: `limitations.md`'deki #490 kayıtları kalktı; `const` öğesinin
  kesin, tasarımın içindeki aynı ifadenin sinyal kuralıyla hesaplandığı
  ("Language", `const G : bool = (K - 4) > 100` yanlış, satır içi doğru)
  bilinçli sınır olarak yazıldı.

### Düzeltilen — türüne sığmayan const (#214)

- Tip denetimi her `const` öğesinin değerini bildirilen tipin aralığıyla
  karşılaştırır (`crates/volt-hir/src/typeck/const_fit.rs`): `uN`,
  `uint<N>`, `bits<N>` için 0..2^N − 1, `iN`, `sint<N>` için
  −2^(N−1)..2^(N−1) − 1; dizi elemanı ve struct alanı kendi tipine.
  Üretici değişmez; üretilen SystemVerilog kabul edilen her girdide
  aynıdır.
- Tek hataya tek tanı: `E2010` alan bir sabitin değeri sonraki
  denetimlere verilmez (`ConstEvaluator::withhold`); başlangıç değeri onu
  anan sabitin değeri de verilmez, tip denetiminden önce bu değerlere
  verilmiş tanılar (`E2022`–`E2026`, `E2029`) geri alınır, değeri bu
  yüzden bilinmeyen aralık sınırı ve parça genişliği `E2008` almaz.
  Sabitler, andıkları sabitlerden sonra denetlenir (dosyada önce
  bildirilen bir sabit sonrakini okuyabilir).
- Testler: `crates/volt-driver/tests/const_fits_type_tests.rs` (iki
  dilde ileti, etiket, reason, help; sığan biçimler; ikinci tanı yok);
  `tests/ui/fail/399_const_does_not_fit_its_type.volt`,
  `tests/ui/pass/214_computed_const_fits_its_type.volt`; gerçek hata
  derlemi `tests/real_bugs/214_const_does_not_fit_its_type.volt`.
- Known bugs'taki #214 satırı kalktı.

### Düzeltilen — sabitin `as` dönüşümü SystemVerilog'da (#595)

- Gerçek hata derlemi: `tests/real_bugs/595_const_cast_index.volt`
  (`volt test` ile K = -1 ve K = 1 için bit 7 ve bit 1).
  `tests/ui/pass/395_const_cast_cut_value.volt` `x[K as u3]` satırını geri
  alır; `tests/ui/pass/595_const_cast_select.volt` konumları toplar
  (Verilator lint ve Yosys okur); değerler, parça seçimi genişliği ve
  aralık sınırı dahil, `crates/volt-driver/tests/const_cast_select_sim_tests.rs`'te.
- Açık kalan: parça seçimi genişliği ya da aralık sınırı `as` ile
  yazılmış bir sabitse (`x[0 +: P as u2]`, `x[K as u3 : 4]`) üretici
  seçimin genişliğini bilmez; seçim doğru yazılır, ama genişliği gereken
  bir dönüşümde (`x[0 +: P as u2] as u2`) `volt build` `E2005` ile durur
  (0.1.13'te de).

### Düzeltilen — sabitte 128 ve üstü kaydırmanın tanısı (#542)

- Testler: `crates/volt-driver/tests/const_shift_diagnostic_tests.rs`
  (iki dilde metin, tanı sayısı, help'in uygulanmış hâli temiz derlenir);
  `tests/ui/fail/542_const_shift_amount_diagnostics.volt`; gerçek hata
  derlemi `tests/real_bugs/542_const_shift_diagnostics.volt`.
- Satır içi kaydırma değişmez: `x >> 200` yine `W2013`, işaretli miktar
  yine `E2003` alır.

### Düzeltilen — üreticinin katlayamadığı enum değeri (#498)

- Gerçek hata derlemi: `tests/real_bugs/498_enum_value_cast.volt`;
  `tests/ui/fail/498_enum_value_emitter_cannot_fold.volt` (`as`, `clog2`,
  `~`); kullanım yerleri, help'in kodu ve korunan biçimler
  `crates/volt-driver/tests/enum_tests.rs`'te. `volt explain E0003` bu
  durumu anlatır.
- AST'nin port genişliği (`volt_ast::bit_width::type_ref_bits`; test dili
  ve testbench okur) taban tipli enum'da, açık değeri orada katlanamasa da
  taban tipinin genişliğidir; tip denetimiyle aynı (`width_shadow_tests`).

### Düzeltilen — sabitte `as`, `~` ve `<<` (#422)

- SystemVerilog üreticisinin katlayamadığı sabitin tanısı nedenini söyler
  (ADR-0167; #498'in enum `E0003`'ünün kalıbı: ileti, reason, help).
  `const W : u32 = clog2(16)` ile `bits<W>` önce `E2005` "the width of
  bits<N> cannot be determined at compile time" ve "N must be a constant
  expression" alıyordu; şimdi `E2005` "the SystemVerilog emitter cannot
  fold the width of bits<N> yet", reason "... cannot fold a call to
  'clog2' yet ...", help "write the value of 'W' as an integer literal in
  its declaration". Aynı biçim `[T; N]` uzunluğunda (`E2005`) ve tasarımda
  kullanılan skaler sabitte (`E0003`, ileti aynı; reason `as`'ı, `~`'yi
  ya da çağrıyı adlandırır). Kabul edilen girdi değişmez: bu sabitler yine
  reddedilir. `volt explain E2005` bu durumu anlatır.
- Testler: `crates/volt-hir/tests/const_cast_bitnot_shl_tests.rs`,
  `crates/volt-driver/tests/unfoldable_const_text_tests.rs`;
  `tests/ui/pass/395_const_cast_cut_value.volt`,
  `tests/ui/fail/396_shift_amount_loses_a_bit.volt`; gerçek hata derlemi
  `tests/real_bugs/422_const_cast_bitnot_shl.volt`;
  `divergence_triage_tests`'in satır 2 testleri yeni davranışı sabitler.
- Açık kalan (#422): `clog2`, `~` ya da `as` ile yazılmış bir genişlik
  sabiti (`bits<W>`) SystemVerilog üreticisinde hâlâ `E2005` alır;
  yalnız metni değişti.

## [0.1.13] - 2026-12-04

### Behavior changes

- **Davranış değişikliği.** `volt verify`, iki ya da daha çok saat portu
  olan bir modülün her register'ını reset'ten başlatır (#581; sessiz
  yanlış düzeltmesi, ADR-0100; ADR-0166, ADR-0086'yı ve ADR-0163'ü
  genişletir). Böyle bir modülün görevi `multiclock on` ile koşar ve
  saatler serbest girdidir. 0.1.12'de düzenek yalnız port listesinde en
  üstteki saatin reset'ini ve yalnız ilk adımda varsayıyordu: çözücü
  senkron bir reset'i saat bir kenar görmeden bırakabiliyor, öbür
  saatlerin reset'ini hiç basmayabiliyordu. Sonuç: başka saatteki bir
  register'ı okuyan ulaşılamaz bir `cover` "verified" sayılıyor (çıkış
  0), doğru bir tasarımın `invariant`'ı 2. döngüde E5001 alıyordu (çıkış
  6). Çift saatli bir yerleşik primitifi (`AsyncFifo`, `HandshakeSync`,
  `PulseSync`, `AsyncDualPortRam`) ve ham reset portu olan modülde görev
  boştu: primitifin "iz ortasında reset yok" varsayımı ilk kenarda
  başlangıç varsayımıyla çelişiyor, saat hiç kenar veremiyordu; `bmc` ve
  `prove` hiçbir döngüyü denetlemeden "verified" diyor, primitifin
  cover'ı E5001 alıyordu. Şimdi her saatin reset'i, bütün saatler ilk
  kenarını görene dek basılı varsayılır; primitiflerin varsayımı bundan
  sonra başlar. Ulaşılamaz cover E5001 alır, doğru tasarım geçer,
  ulaşılabilir cover yine ulaşılır; ilk ulaşıldığı döngü
  birkaç döngü geç olabilir: `volt new --template cdc`'nin
  `cover: count_r == 3`'ü 0.1.12'de 3. adımda ulaşılıyordu (`count_r`
  serbest başlıyordu), şimdi reset'ten 13. adımda; şablon `bmc`, `prove`
  ve `cover`'da yine geçer. Etkilenen: iki ya da daha çok
  saat portu olan bir modülde `volt verify` koşan herkes; önceki
  sonuçlar güvenilir değildi. Yapılacak: `volt verify`'ı yeniden koşun;
  şimdi düşen bir `cover` reset'ten ulaşılamıyordur, şimdi geçen bir
  `invariant` önce reset'ten ulaşılamayan bir durumda düşüyordu. Şimdi
  düşen bir `invariant` ya da bir örneğin `requires`'ı önce boş bir
  görevde "verified" sayılıyordu: depodaki `examples/hybrid_accel`'in
  `HybridTop`'u `TernaryPe`'nin `requires weight != 2`'sini 3. döngüde
  düşürür, çünkü `t_weight` serbest bir girdidir (`TernaryArray` aynı
  kontratı 0.1.12'de de düşürüyordu). Tek
  saat portlu modüllerin formal SV'si, üretilen SV (`volt build`) ve
  `--sva inline|separate` çıktısı değişmez; depodaki 551 girdide
  (örnekler, şablonlar, `tests/ui/pass`, `tests/fixtures`,
  `tests/real_bugs`, kitabın 33 `volt` bloğu) `check`, `build` ve `.sby`
  aynıdır, formal SV iki ya da daha çok saat portlu 17 girdinin 16'sında
  değişir (değişmeyen girdinin iki alanı da reset'siz).
- **Davranış değişikliği.** Bir `extern` modülünün SystemVerilog gövdesi
  `$readmemh` ya da `$readmemb` ile bir dosya okur ve simülatör o dosyayı
  bulamazsa `volt test` o testi `FAILED` sayar (#568; sessiz yanlış
  düzeltmesi, ADR-0100; ADR-0164, ADR-0076'yı genişletir). 0.1.12'de
  Verilator `%Warning: rom.hex:0: $readmem file not found` yazıyor,
  belleği 0 bırakıyor, Volt uyarıyı göstermiyordu: onayları boş bellekle
  tutan test `ok` oluyor, koşu `test result: ok` ve 0 çıkış koduyla
  bitiyordu. Dosyayı `@source`'a yazmak da yol değildi: dosya kaynak
  sanılıp derleniyordu (`extern_rom.hex:1:1: syntax error`, çıkış 3).
  Şimdi rapor dosyayı, extern'i ve gövdedeki satırı yazar (`the simulator
  did not find 'rom.hex', which the design reads with $readmem (extern
  Rom, rom.sv:3), so the memory it fills stayed empty`), simülatörün
  satırını, `reason:` ve `help:`'i ekler; sonraki testler koşar, koşu 5
  ile çıkar. Etkilenen: gövdesi bir veri dosyası okuyan extern'i test eden
  herkes; bu testler bugüne kadar dosyasız koşuyordu. Yapılacak: veri
  dosyasını extern'in `@source`'una ekleyin.
- **Davranış değişikliği.** `@source` dosyaları araçlara uzantılarına göre
  verilir (#568, #569, #571; ADR-0164). `.sv` ve `.v` (ve tanınmayan her
  uzantı) önceki gibi derlenir. Başlıklar (`.svh`, `.vh`) ve veri
  dosyaları (`.hex`, `.mem`, `.dat`, `.bin`, `.txt`) artık kaynak olarak
  verilmez: kendi adlarıyla, `@source`'un bütün dosyalarını tutan dizine
  göre yollarıyla kopyalanır (`@source("rtl/rom.sv", "rtl/data/rom.hex")`
  → `data/rom.hex`), böylece `` `include "defs.svh" `` ve
  `$readmemh("data/rom.hex", m)` onları bulur; kopyaların dizinleri
  Verilator'a ve Yosys'e include dizini olarak verilir. `.vlt` yalnız
  Verilator'a verilir; `volt verify` onu okumaz. 0.1.12'de bu dosyalar
  `extern_<ad>` adıyla kaynak olarak veriliyor ve derleme duruyordu
  (`Cannot find include file`, `syntax error`, Yosys'te `verilator_config`;
  çıkış 3). İki extern'in iki ayrı dosyası aynı yere düşecekse
  (`a/rom.hex` ve `b/rom.hex`, ikisi de `rom.hex` diye okunur) `volt run`,
  `volt test` ve `volt verify` E1012 ile durur (çıkış 1): biri ötekinin
  yerine geçmez. Etkilenen: `@source`'unda başlık, veri ya da `.vlt`
  dosyası olan projeler; `volt check` ve `volt build` değişmez. Yapılacak:
  E1012 alırsanız dosyalardan birine başka bir ad verin. `.vlt`'deki
  `-file` deseni derlenen dosyanın kopyasının adını (`extern_<ad>`)
  görür: `-file "*limit.sv"` gibi bir desen yazın. Extern'siz ya da
  yalnız `.sv` kaynaklı girdilerde çıktı aynıdır: depodaki 128 `volt test`
  ve `volt verify` koşusunda (örnekler, şablonlar, `tests/ui/pass`,
  `tests/fixtures`, `tests/real_bugs`) 0.1.12 ile bu sürüm 117'sinde aynı
  sonucu ve çıkış kodunu verdi (6'sında yalnız paralel formal görevlerinin
  bitiş sırası farklı); farklı 11 koşu bu düzeltmenin yeni fikstürleri ve
  #568'in gerçek hata örneği.
- **Davranış değişikliği.** `volt verify --format json`'ın zarfında
  `success` artık çıkış koduyla aynıdır: çıkış 0 iken `true`, başka her
  kodda `false` (sessiz yanlış düzeltmesi, ADR-0100; ADR-0165,
  ADR-0160). 0.1.12'de `success` derleyicinin hata sayısından okunuyordu;
  araç hatası (çıkış 3) ve `--timeout` dolması (çıkış 8) tanı
  üretmediği için zarf `"success": true` derken süreç 3 ya da 8 ile
  bitiyordu. Etkilenen: `volt verify`'ın sonucunu çıkış kodu yerine
  JSON'un `success` alanından okuyan CI işleri; düşen ya da zaman aşımına
  uğrayan bir doğrulama bu işlerde geçmiş görünüyordu. Yapılacak bir şey
  yok; o işler bundan sonra düşer. `volt check` ve `volt build`'in
  zarfında `success` zaten çıkış koduyla uyumludur ve değişmez.
- **Davranış değişikliği.** `volt verify --mode cover`, hiçbir girdi
  dizisinin `--depth` içinde ulaşmadığı bir kullanıcı `cover`'ını artık
  "cover not reached" diye yazar (#107; ADR-0165, ADR-0086). 0.1.12'de
  aynı durum `error[E5001]: contract violated`, `violated at cycle 19`,
  `does not hold for every reachable state` ve karşı örneği açmayı
  söyleyen bir yardım satırıyla yazılıyordu; karşı örnek yoktu, döngü
  aranan son döngüydü. Şimdi: `error[E5001]: cover not reached`, etiket
  `not reached within depth 20`, `reason:` girdilerin `requires` ve
  `assume` kontratlarını koruyarak koşula ulaşmadığını, `help:`
  kontratları denetlemeyi ya da daha büyük bir `--depth` denemeyi
  söyler; `Failures:` satırı `Occupancy.cov_0  E5001 cover not reached
  within depth 20`, `Next:` satırı `volt explain E5001` der. Kod (E5001),
  çıkış kodu (6) ve JSON'daki kontrat durumu (`fail`) aynıdır; JSON'da
  tanının `message`'ı ve etiketi yeni sözleri taşır. Cover kipinde
  bozulan bir `assert` ya da `invariant` eskisi gibi "contract violated"
  yazılır. Etkilenen: E5001'in iletisine metinle bakan betikler; kod
  değişmedi.
- **Davranış değişikliği.** `volt verify` her görevin önceki koşudan
  kalan izini koşudan önce siler (#108; ADR-0165): koşulacak her
  modülün `build/formal/<görev>_cex.vcd`'si, `<görev>_induct.vcd`'si ve
  Volt'un onlar için yazdığı GTKWave oturumu (`.gtkw` ve tabloları).
  0.1.12'de başarısız bir koşunun karşı örneği, tasarım düzeltilip koşu
  geçtikten sonra da klasörde kalıyordu. Kullanıcının kendi yazdığı
  `.gtkw` dosyası kalır. Bu koşuda görevi olmayan modülün (kontratı
  kaldırılan ya da ana dosyadan artık erişilemeyen) izi silinmez.
  Etkilenen: eski bir karşı örneği `build/formal`'dan kopyalamayı
  bekleyen betikler; izi saklamak isteyen onu koşudan önce başka bir yere
  kopyalasın.
- **Davranış değişikliği.** `volt verify`'da araç hatası (çıkış 3)
  artık Yosys'in `ERROR:` satırlarını gösterir ve özet hiçbir özelliğin
  denetlenmediğini söyler (#572; ADR-0165, ADR-0162). 0.1.12'de rapor
  yalnız `tool error` diyordu, Yosys'in satırı `logfile.txt`'teydi ve
  özet `Result 0 of 3 properties failed` diyordu. Şimdi satırlar
  `tool error` başlığının altında `    yosys: ` önekiyle, tekrarsız ve
  en çok beş tane yazılır (fazlası için `... N more error line(s) in
  '<logfile.txt>'`); satırdaki Volt kopyası (`extern_ext.sv:2`)
  kullanıcının dosyasına çevrilir ve extern adlandırılır
  (`rtl\ext.sv:2: ERROR: syntax error, unexpected TOK_ID (extern Ext)`),
  çevrilemeyen satır olduğu gibi kalır. Özet `Result: no property was
  checked (tool error)` der; görevlerin bir bölümü araç hatasıyla
  bittiyse `Result 1 of 2 properties verified, 1 not checked (tool
  error)`. Çıkış kodu aynıdır. Etkilenen: özet satırına metinle bakan
  betikler.
- **Davranış değişikliği.** `volt verify`, ham reset portunu olduğu gibi
  alan bir örneği (`let c = Cnt { clk: clk, rst: rst }`, bir `extern` ya
  da ham reset portu olan bir Volt modülü) reset'ten başlatır (#563;
  sessiz yanlış düzeltmesi, ADR-0100; ADR-0163, ADR-0086'yı genişletir).
  0.1.12'de düzenek yalnız Volt'un ürettiği reset senkronizörünün
  çıkışını başlangıçta basılı varsayıyordu; örnek ise ham portu alıyor ve
  çözücü onu `rst` hiç basılmadan, reset'ten ulaşılamayan bir durumda
  başlatabiliyordu. Sonuç: ulaşılamaz bir `cover` "verified" sayılıyor
  (çıkış 0), doğru bir tasarımın `invariant`'ı 2. döngüde E5001 alıyordu
  (çıkış 6); doğru ve hatalı sürüm aynı hatayı veriyordu. Şimdi düzenek
  böyle bir ham portu beslediği her saatin ilk kenarına dek portun kendi
  polaritesiyle basılı varsayar. Ulaşılamaz cover E5001 alır, doğru
  tasarım geçer, hatalı sürüm reset'ten ulaşılan döngüde yakalanır
  (bakımcının ölçtüğü FIFO, UART ve Handshake dilimi modülleri). O saatte
  bir otomatik cover için önerilen `--depth` 2 artar (reset senkronizörü
  iki aşama geç bırakır). Etkilenen: ham reset portunu bir örneğe
  bağlayan ve `volt verify` koşan herkes; önceki sonuçlar güvenilir
  değildi. Yapılacak: `volt verify`'ı yeniden koşun; şimdi düşen bir
  `cover` reset'ten ulaşılamıyordur. Üretilen SV (`volt build`) ve
  `--sva inline|separate` çıktısı değişmez; depodaki 548 girdide (örnekler,
  şablonlar, `tests/ui/pass`, `tests/fixtures`, `tests/real_bugs`,
  kitabın 31 `volt` bloğu) `check`, `build` ve formal SV aynıdır, tek fark
  #563'ün yeni örneğidir.
- **Davranış değişikliği.** Ham reset portu bir `extern` örneğine
  giderken, türü örtük alanlı saatin reset'ine uymuyorsa E3003'ün help'i
  portun türünü korur ve saati o reset'li bir alana koyar (#570;
  ADR-0163). 0.1.12'de help portun türünü alanınkine çevirmeyi
  öneriyordu (`in rst_n : reset(sync, active_high)`); uygulanınca derleme
  geçiyor ama extern'e başka bir reset bildirilmiş oluyordu. Şimdi help
  `domain Clk { clock = posedge, reset = async active_low }` ve
  `in clk : clock @Clk` satırlarını yazar ve aynı düzenlemeyi makine
  önerisi olarak verir (JSON `suggestions`, LSP). Saat bildirilmiş bir alandaysa
  help değişmez. Tanı kodu ve şiddeti aynı.

### Düzeltilen — çok saatli modülün formal başlangıcı (#581)

- Gerçek hata derlemi: `tests/real_bugs/581_two_clock_reset_formal.volt`;
  `volt verify`'ı sby ile koşan testler
  `crates/volt-driver/tests/verify_multiclock_reset_tests.rs` (araç işinde
  zorunlu); üreticinin biçimi `multiclock_reset_formal_tests.rs`.
- `docs/spec/cli-contract.md` §8a güncellendi (başlangıç durumu; #588).

### Düzeltilen — formal başlangıç ve E3003'ün help'i (#563, #570)

- Gerçek hata derlemi: `tests/real_bugs/563_extern_raw_reset_formal/`;
  `volt verify`'ı sby ile koşan testler
  `crates/volt-driver/tests/verify_extern_reset_tests.rs` (araç işinde
  zorunlu); üreticinin biçimi `raw_reset_formal_tests.rs`; öneri
  fikstürü `tests/suggestions/e3003_extern_raw_reset.volt`.
- `docs/spec/cli-contract.md` §8a güncellendi (formal başlangıç durumu
  ve cover derinlik ofseti; #580).

### Düzeltilen — `volt verify`'ın raporu (#107, #108, #572, #573, #585)

- `volt verify`, Yosys bir `extern` örneğinin portunu yeniden
  boyutlandırdığında (`extern` bildirimi ile SystemVerilog modülü porta
  farklı genişlik veriyor) bunu bir uyarıyla söyler (#573; ADR-0165):
  `warning: Yosys resized a port of an instance in module 'Top': ...`,
  Yosys'in satırı (`yosys: Warning: Resizing cell port Top.e.y from 8
  bits to 4 bits.`), kanıtın IEEE 1800 bağlantısını kullandığını ve
  `volt test`'in aynı uyuşmazlığı reddettiğini söyleyen bir not ve port
  genişliklerini eşitlemeyi söyleyen bir yardım. Uyarı kodsuzdur, çıkış
  kodunu değiştirmez; 0.1.12'de yalnız günlükteydi.
- Kitabın "Known limitations" sayfasından #107 ve #108 maddeleri
  kaldırıldı; Tutorial'ın "Contracts and formal verification"
  bölümündeki `requires: !push` örneğinin 0.1.12 çıktısı (#566) yeni
  raporun gerçek koşusuyla değiştirildi, altındaki paragraf yeni
  mesaja göre yazıldı.

### Belgeler — extern'in formal sınırları (2026-12-03)

- **Known limitations**, "Wrong results without a diagnostic": #567.
  `extern` gövdesinde sabit olmayan bir ilk değer (`logic [7:0] snap = a;`
  ya da `initial snap = a;`) `volt verify`'da sürekli atama okunur (Yosys
  0.66), `volt test`'te SystemVerilog'daki gibi zaman 0'da bir kez;
  `volt test`'in bozduğu bir kontrat "verified" çıkabilir. Geçici çözüm
  ölçüldü: izleyen değer için `assign` (ya da `wire ... = a`), zaman 0
  değeri için sabit (bildirimde ya da `initial`'da); girişten alınan bir
  zaman 0 değerinin `volt verify`'ın doğru okuduğu bir biçimi yok.
- **Known limitations**, "Formal verification": #567'nin ayrıntısı;
  `extern` gövdesinin `assert`/`assume`'unun `volt verify`'da yok
  sayılması (#575); gövdede `FORMAL`'ın tanımlı olmaması (#574); çok
  saatli modülde kontratların port listesinde en üstteki saatte
  denetlenmesi, `cdc` şablonuyla (#565).
- **Using Volt in an existing project**: asenkron, aktif düşük reset'li
  bir modül için alan bildirimi örneği (`E3003`'ten kaçınma; `volt check`
  ve `volt test` çıktıları 0.1.12 ile kaydedildi); `volt verify`'ın gövdeyi
  okuması ve bakımcının cümlesi; her komutta tanımlı makrolar (ölçüldü:
  `volt test` `VERILATOR`; `volt verify` `SYNTHESIS` ve `YOSYS`, `FORMAL`
  ve `VERILATOR` değil); gövdenin sürmediği çıkışın `volt test`'te 0
  okunması (#402).
- **Contracts and formal verification**: `requires: !push` örneğinin boş
  çıktı bloğu gerçek 0.1.12 çıktısıyla dolduruldu (#566). Derleyici kodu
  değişmedi.
- Tohumlanmış hata derlemi (ADR-0113) kitabın yeni `hit_monitor.volt`
  bloğunu da okuyor: dört mutantı var olan kalıplarla sınıflandırıldı
  (ham reset'in silinmesi E1001; reset türü ya da kutbu çevrilince
  `RAW_BOUND`, ADR-0065 §1; spec'in düşürülmesi #342'nin bilinen yanlış
  E2003'ü).

### Belgeler — benimseme: mevcut projede başlamak, çıkış kapısı, ekibe önerirken (2026-12-03)

- Kitapta iki yeni sayfa, sondaki ek bölümlerde "Known limitations"ın
  ardından. **Proposing Volt to your team** (`book/src/team.md`): lisans,
  yönetişim, güvenlik bildirimi, sürüm politikası ve davranış
  değişikliklerinin yazıldığı yer, bilinen hatalar, sürümün doğrulanması
  (`SHA256SUMS`, `gh attestation verify`; gerçek çıktılarla), `main`'in
  dokuz zorunlu denetiminin ne koştuğu ve sayıları (0.1.12 commit'inin CI
  koşusundan), bugün yapılmayanlar; her yanıt kaynağına bağlı. **If you
  stop using Volt** (`book/src/exit.md`): `cdc` şablonunun üretilen SV'si
  tam hâliyle; adların korunması; çıktı ağı derleminin 209 tasarımında
  bütün `--emit` çıktılarının dışa başvuruları ölçüldü (SV'de
  `` `include ``, `import`, `package` yok; yerleşik kütüphane modülleri
  üst modülün içine yazılır); CI'da hangi aracın hangi çıktıyı okuduğu;
  üretilen dosyaların lisansı hakkında depoda yazılı bir şey olmadığı;
  projeyi Volt'tan çıkarma adımları, Docker'daki Verilator 5.054 ile lint
  ve elle yazılmış bir SystemVerilog testbench'iyle denendi.
- "Using Volt in an existing project" Cookbook'un başına alındı; dosyası
  ve adresi aynı (`cookbook/existing-project.html`). Giriş sayfası,
  Tur'un özeti ve "Where to go next" ona ve iki yeni sayfaya bağlanır.
- README'nin ilk ekranında bir cümle: var olan bir SystemVerilog projesine
  tek bir modülle başlanabilir, Volt bırakılırsa üretilen SystemVerilog
  projede kalır. "Existing SystemVerilog, in both directions" bölümü ve
  "Documentation" listesi yeni sayfalara `/dev/` adresiyle bağlanır
  (ADR-0100 §6). Derleyici kodu değişmedi.

## [0.1.12] - 2026-12-03

### Behavior changes

- **Davranış değişikliği.** Bir `extern` modülünün SystemVerilog gövdesi
  (`@source`) bir testin içinde `$finish` çağırırsa `volt test` o testi
  `FAILED` sayar (#382; sessiz yanlış düzeltmesi, ADR-0100; ADR-0162,
  ADR-0130'u genişletir). 0.1.11'de Verilator `Verilog $finish` satırını
  yazıyor, test kalan adımlarıyla sürüyor ve onaylarını geçerse `ok`
  oluyordu: gövdedeki denetim bir hata bulmuşken koşu `test result: ok`
  ve 0 çıkış koduyla bitiyordu. Şimdi testin `$finish`'ten sonraki
  adımları koşmaz; rapor sebebi yazar (`the design called $finish during
  this test (extern Chk, rtl/chk.sv:2), so the rest of the test did not
  run`, simülatörün satırı, `reason:` ve `help:`), sonraki testler kendi
  bağlamlarında koşar, koşu 5 ile çıkar. Modülün `initial` bloğundaki bir
  `$finish` her testi ilk adımından önce düşürür. Etkilenen: gövdesinde
  `$finish` çalışan bir extern'i test eden herkes; bu testler bugüne kadar
  geçiyor görünüyordu. Yapılacak: denetimi Volt'ta yazın (kontrat ya da
  `assert_eq`) ya da gövdeden hatayı `$error` veya `$fatal` ile bildirin.
  `$finish` hiç çalışmayan girdilerde çıktı aynıdır: depodaki 466 girdide
  (örnekler, şablonlar, `tests/ui/pass`, `tests/fixtures`,
  `tests/real_bugs`) ve kitabın 31 volt bloğunda `volt test`'in sonucu
  ve çıkış kodu değişmez, tek fark #382'nin yeni örneğidir. `volt run`
  değişmez.
  Kitabın "Known bugs" listesindeki #382 satırı kaldırıldı.
- **Davranış değişikliği.** Hiç test koşmayan `volt test` artık başarı
  demez, çıkış kodu 2 ile durur (#538; sessiz yanlış düzeltmesi,
  ADR-0100; ADR-0160). 0.1.11'de test dosyası bulunamadığında, bulunan
  dosyalarda `test` bloğu olmadığında ya da ad süzgeci hiçbir teste
  uymadığında `running 0 tests` ve `test result: ok. 0 passed; 0 failed`
  basıp 0 ile çıkıyordu; CI'da düşen bir test, hiç koşmadığı için geçmiş
  görünüyordu. Şimdi `running 0 tests` satırından sonra nedeni söyleyen
  bir hata gelir: `error: no test ran: no *_test.volt file was found in
  this project` (projesiz: `in this folder`; `[test] paths` varsa
  `in tests (the [test] paths of Volt.toml)`), `error: no test ran: 1
  *_test.volt file in this project, none with a test block`, verilen
  dosyada `error: no test ran: tests/m_test.volt has no test block`, ad
  süzgecinde `error: no test matches 'uart' (3 tests in this project)`;
  her birinin `= reason:` ve `= help:` satırı vardır. `volt test --watch`
  durmaz, özet satırı `no test ran` der. Etkilenen: testi olmayan bir
  projede ya da yanlış bir süzgeçle `volt test` koşan CI işleri. Ne
  yapmalı: testleri adı `_test.volt` ile biten dosyalara yazın; testi
  olmayan bir projede `volt test` adımını kaldırın.
- **Davranış değişikliği.** Volt'un okuyamadığı bir `Volt.toml`,
  projeyi okuyan her komutu (`volt check`, `build`, `run`, `verify`,
  `test`, `check-regmap`; dosya verilen çağrı dahil) çıkış kodu 4 ile
  durdurur (#222, #538; sessiz yanlış düzeltmesi, ADR-0100; ADR-0160,
  ADR-0161). 0.1.11'de dosya satır satır taranıyordu ve okuyamadığı her
  şeyi sessizce atlıyordu: geçersiz TOML'da (`this is { not toml`)
  `volt build design.volt` varsayılanlarla derleyip 0 ile çıkıyordu;
  yanlış tipte bir değer (`paths = 5`, `name = 5`, `top = 5`), boş liste
  (`top = []`, `paths = []`) ve tanınmayan bir değer
  (`unenforced_attributes = "alow"`, `lang = "de"`) varsayılana
  düşüyordu; UTF-16 kaydedilmiş dosya (Windows PowerShell 5.1'in `>` ve
  `Out-File` varsayılanı) proje kipinde `no Volt.toml was found`
  diyordu. Şimdi her biri `Volt.toml`'un satırını gösteren bir hatadır:
  `error: Volt.toml is not valid TOML: ...`, `error: 'paths' in [test]
  of Volt.toml must be a list of strings, not an integer`, `error:
  'lang' in [ui] of Volt.toml is "de"; Volt reads "en" or "tr"`,
  `error: Volt.toml is not UTF-8 text (it is saved as UTF-16)`; konum
  `┌─ Volt.toml:<satır>:<sütun>` satırıyla, kod parçasıyla ve
  `= reason:`, `= help:` satırlarıyla.
  Yalnız dil için okuyan komutlar (`volt explain`, `doctor`, `new`,
  `init`, `lsp`) okunamayan dosyada İngilizceye düşer, hata vermez.
  Etkilenen: `Volt.toml`'u geçerli TOML olmayan ya da bilinen bir
  anahtarı yanlış tipte yazan projeler. Ne yapmalı: iletinin gösterdiği
  satırı düzeltin; dosyayı UTF-8 kaydedin.
- **Davranış değişikliği.** W0025 (Volt.toml'da Volt'un okumadığı
  anahtar ya da bölüm) artık hata şiddetindedir ve komutu çıkış kodu 4
  ile durdurur (ADR-0161; bakımcı kararı 2026-12-03). 0.1.11'de uyarıydı
  (`warning[W0025]`), komut anahtarı yok sayıp sürüyordu: yanlış yazılmış
  `scr = "rtl"` ayarı varsayılanda bırakıyor, proje kastedilmeyen bir
  dizinden derleniyordu. Şimdi `error[W0025]: unknown key 'scr' in
  [package] of Volt.toml`; kod, konum ve `did you mean 'src'?` önerisi
  (JSON `suggestions`, editörde hızlı düzeltme) aynıdır, `= reason:`
  satırı o bölümde Volt'un okuduğu anahtarları sayar. JSON'da tanının
  `severity` değeri `error`, zarfın `success` değeri `false`'tur.
  `[dependencies]`, bölüm dışı anahtar ve `[package.x]` gibi alt tablo
  da aynı koddur. Etkilenen: `Volt.toml`'unda Volt'un okumadığı bir
  anahtar ya da bölüm olan projeler. Ne yapmalı: anahtarı düzeltin ya da
  silin; `volt explain W0025` okunan anahtarları sayar.
- **Davranış değişikliği.** `Volt.toml` gerçek bir TOML ayrıştırıcısıyla
  okunur; geçerli TOML'un 0.1.11'in yanlış okuduğu yazımları şimdi
  yazıldıkları gibi okunur (#222, #538; ADR-0161). Tek tırnaklı dize
  (`paths = ['tests']`, `src = 'rtl'`, `lang = 'tr'`), çok satırlı dizi,
  boşluklu bölüm başlığı (`[ test ]`), noktalı anahtar
  (`package.src = "rtl"`), satır içi tablo (`package = { src = "rtl" }`)
  ve dizede `#` 0.1.11'de boş liste, tırnağı içinde bir yol ya da
  varsayılan veriyordu: `volt test` hiç test koşmadan geçiyor, argümansız
  `volt check` test dosyalarını denetlemiyor, proje kipi kaynak
  bulamıyordu. Çok satırlı `top = [ "Sub", ]` 0.1.11'de yok sayılıyor ve
  üst modül çıkarılıyordu (örnekte `Top.sv` ve `Sub.sv`); şimdi yazılan
  `Sub` üst modüldür (yalnız `Sub.sv`). UTF-8 BOM'lu dosya 0.1.11'de
  `[package]` başlığını tanımıyordu (W0025 ve proje kipinde çıkış 2);
  şimdi kabul edilir. Etkilenen: bu yazımları kullanan projeler. Ne
  yapmalı: bir şey yapmaya gerek yok; çok satırlı `top` listesi yazan
  bir proje, `volt build`'in yazdığı dosyaları denetlemeli.
- **Davranış değişikliği.** `[test] paths`'in her girdisi var olmalı;
  dosyaysa adı `_test.volt` ile bitmeli (#538; ADR-0160, ADR-0161).
  0.1.11'de var olmayan bir dizin (`paths = ["tset"]`) ve test dosyası
  olmayan bir dosya sessizce atlanıyordu: `volt test` o yoldaki testleri
  koşmadan geçiyordu. Şimdi `volt test` ve argümansız `volt check` çıkış
  kodu 4 ile durur: `error: 'tset' in [test] paths of Volt.toml does not
  exist`, `error: 'rtl/sub.volt' in [test] paths of Volt.toml is a file
  whose name does not end in _test.volt`; konum girdiyi `Volt.toml`'da
  gösterir. Etkilenen: `[test] paths`'te yazım hatası ya da silinmiş bir
  dizin olan projeler. Ne yapmalı: yolu düzeltin (`Volt.toml`'un
  klasörüne göredir) ya da listeden silin.

### Tests

- `crates/volt-driver/tests/fail_closed_tests.rs`: `Volt.toml`'un her
  alanını (doğru, tek tırnak, çok satırlı dizi, yanlış tip, bilinmeyen
  anahtar, bozuk dosya), bütün dosya biçimlerini ve `volt test`'in hiç
  test koşmadığı her yolu sınayan davranış matrisi (ADR-0160 §8).
  `crates/volt-driver/tests/empty_success_tests.rs`: sürücüde "boş küme
  başarı" kalıbının yardımcı taraması. `tests/real_bugs/` `//~ EXIT n`
  biçimini alır (ADR-0161); #222 ve #538'in yeniden üretimleri eklendi.

### Geliştirici notu — `Volt.toml`'un tek okuyucusu ve `toml` bağımlılığı (#222, #538, ADR-0161, 2026-12-03)

- `Volt.toml` yalnız `volt-hir`'deki okuyucudan (`manifest.rs`) okunur;
  dört satır tarayıcı (`Manifest::parse`'ın eski hâli,
  `UnenforcedLint::from_manifest`, sürücüdeki `manifest_lang`,
  `manifest_lint::check_manifest`) kaldırıldı. Yeni çalışma alanı
  bağımlılığı: `toml` (yalnız ayrıştırıcı özelliği; MIT OR Apache-2.0).
  `unit_load::load_unit` artık `LoadError` döndürür (`Io`: çıkış 3,
  `Manifest`: çıkış 4).

## [0.1.11] - 2026-12-02

### Behavior changes

- **Davranış değişikliği.** E2001'in operand uyumsuzluğu önerisi, değer
  geniş operanddan dar yazılı bir hedefe girdiğinde verilmez (#170;
  bakımcı kararı 2026-12-02, ADR-0099 §2 gidiş-dönüş kuralı). 0.1.10'da
  `out o : u9` ile `o = p + d` (p : u16, d : u8) `(d as u16)` öneriyordu;
  uygulanınca ikinci bir E2001 geliyordu ("a 16-bit value does not fit in
  a 9-bit target"). Aynısı hedefe genişliği taşıyan her zincirde oluyordu
  (`o = (p + d) + 1`, `o = (p + d) << 1`, `o = ~(p + d)`, `if`'in kolu,
  `let s : u9`, register ataması). Şimdi bu tanının makine önerisi (JSON
  `suggestions`, editörde hızlı düzeltme) yoktur ve help iki yolu yazar:
  `widen the narrow operand, (expr as u16), and either keep the low 9 bits
  of the value explicitly, (value)[8:0] as u9, or make the 9-bit target at
  least 16 bits wide`. Hedef geniş operand kadar genişse (`out o : u16` ile
  `o = p & d`) öneri ve help değişmez. Hangi girdinin kabul edildiği,
  tanı kodları ve üretilen SV değişmez. #170'in öteki iki bağlamı (`as` ve
  karşılaştırma) bir sonraki maddededir.
- **Davranış değişikliği.** E2001'in operand uyumsuzluğu önerisi bir
  `as`'ın ya da bir karşılaştırmanın işleneninde verilmez (#170; bakımcı
  kararı 2026-12-02, ADR-0099 §2 gidiş-dönüş kuralı). 0.1.10'da
  `(p + d) as u9` (p : u16, d : u8) `(d as u16)` öneriyordu; uygulanınca
  `W2010` geliyordu ("17-bit → 9-bit narrowing"). `(p + d) == q` aynı
  öneriyle q : u8 iken `E2003`, q : u16 iken `E2031` alıyordu. Aynısı altı
  karşılaştırma işlecinde, `if` koşulunda, match korumasında ve kolunda,
  iç içe `as`'ta ve `as`'ın içindeki zincirde (`((p + d) + 1) as u17`)
  oluyordu. Genişletilen ifadenin doğal genişliği tanının verildiği yerde
  bilinmediğinden bu iki bağlamda makine önerisi (JSON `suggestions`,
  editörde hızlı düzeltme) yoktur; önerinin bugün derlendiği
  genişliklerde de (`(p + d) as u17`, `p + d > 3`, q : u17) yoktur. Help
  yolları yazar: `as`'ta `widen the narrow operand, (expr as u16); if the
  value is wider than 9 bits, keep its low 9 bits explicitly: (value)[8:0]
  as u9`, karşılaştırmada `widen the narrow operand, (expr as u16), and
  bring both sides of the comparison to the same width with as`. Başka
  bağlamda öneri ve help değişmez. Hangi girdinin kabul edildiği, tanı
  kodları ve üretilen SV değişmez; depodaki 923 girdide (örnekler,
  şablonlar, `tests/ui`, `tests/fixtures`, `tests/real_bugs`, kitabın volt
  blokları) çıktı aynıdır. #170 kapanır; kitabın "Known bugs" listesindeki
  satırı kaldırıldı.
- **Davranış değişikliği.** Bir Volt çocuğunun içindeki saatte (çocuğun
  örneklediği bir `extern` PLL'in çıkışı `p.c0`, ya da bir torununki)
  örneklenen otomatik reset artık ebeveynin reset paylaşımı denetimine
  ulaşır (#539; sessiz yanlış düzeltmesi, ADR-0100; ADR-0158). 0.1.10'da
  ebeveyn aynı otomatik `rst`'yi başka bir alandaki bir register'a da
  verdiğinde reset iki alanda senkronizörsüz paylaşılıyordu: async alanda
  yalnız `W3009`, sync alanda hiçbir tanı yoktu, üretilen SV iki alanı tek
  reset portundan sürüyordu. Aynı tasarım tek modülde yazılınca `E3003` /
  `W3010` alıyordu. Şimdi hiyerarşik biçim de aynı kodu alır; ileti saati
  yoluyla adlandırır (`asynchronous reset 'rst' is shared by 2 clock
  domains`, saatler `'osc'` ve `'w.p.c0'`). Ebeveynde ham reset
  (`in rst : reset(async, active_high)`) ve çocuklarda otomatik reset
  varken 0.1.10 çocuğa `osc`'nin bırakma zincirini sessizce bağlıyordu;
  şimdi `E4011` (`instance 'w' needs the reset port 'rst' on 'w.p.c0', a
  clock inside it, ...`), tek modüllü biçimle aynı. Async biçimler ve ham
  reset biçimi artık derlenmez; sync biçimler `W3010` alır ve derlenir.
  Çocuğa bağlanan bir saat, o çocuk iç saatinde reset örnekliyorsa, yalnız
  çocukta reset örnekliyorsa sayılır: saati yalnız çocuğun PLL'ine giden
  tasarım temiz kalır. Üretilen SV ve kısıt dosyaları değişmez; depoda
  `volt check` çıktısı değişen girdi yok (yeni test dosyaları dışında).
  Kimi etkiler: bir PLL'i ve onun saatiyle çalışan mantığı bir alt modülde
  örnekleyen ve reset'i o alt modülün dışında başka bir saate de veren
  tasarımlar. Ne yapmalı: reset'i tepe modülde ham port olarak bildirin
  (`in rst : reset(async, active_high)`); PLL'in saatiyle çalışan modüle
  kadar yol üstündeki her modüle aynı türde bir ham reset portu verin ve
  her seviyede bağlayın (`rst: rst`); o modül senkronizörü kendi saatinde
  ekler. Tanıların help'i bu yolu modül ve örnek adlarıyla listeler.
- **Davranış değişikliği.** Saat çıkış portu olan bir Volt modülü
  örneklenebilir (#495, ADR-0159): saati dışarı veren modül
  (`out co : clock @ci`, `co = ci`) ve bir `extern` PLL'in saatini dışarı
  veren sarmalayıcı (`out c0 : clock @Core`, `c0 = p.c0`), iç içe de.
  0.1.10'da örnek yanlış bir `E4011` alıyordu ("input port 'co' of instance
  'cp' is not bound") ve tasarım derlenmiyordu. Şimdi çıkış saati extern
  modülün saat çıkışıyla aynı kuralı alır: alanı açıklamasından (`@ci`
  ebeveynin `ci`'ye bağladığı saatin alanıdır), ebeveynin `.sdc`/`.xdc`
  dosyası extern biçimininkiyle aynıdır, ve sarmalayıcının kendi çıkış
  saatinde çalışan register'ları ebeveynin otomatik reset'ini örnekler:
  ebeveyn aynı reset'i başka bir alana da verirse async'te `E3003`,
  sync'te `W3010` (saatler `'osc'` ve `'w.c0'`), extern biçimindeki gibi.
  Kök olarak derlenen saat çıkışlı modülde üç şey değişir: SystemVerilog
  başlığı çıkış saatini `output logic co` yazar (0.1.10'da `input logic co`
  ile `assign co = ci;`, bir girişe atama), modülün kendi kısıt dosyası
  çıkış saati için `create_clock` yazmaz (saat onu süren saattir; modülün
  içinde `sync(x, co)` `ci`'ye eşlenir), `@timing(co = 100.mhz)` artık
  `E0017` alır (bir giriş saati portu ister). Örnek literalinde çıkış
  saatine değer yazmak (`ClkPass { ci: a, co: b }`) veri çıkışındaki gibi
  `E4011`'dir. Depoda saat çıkış portlu Volt modülü yoktu; var olan hiçbir
  girdinin tanısı, SystemVerilog'u ya da kısıt dosyası değişmez. Bilinen
  sınır: sarmalayıcı, çıkış saatinin alanının reset'i için otomatik bir
  reset portu taşır; ebeveyn ham reset'liyse ve o alanda saat portu yoksa
  `E4011` alır (extern biçimi almaz). Osc'nin reset'i varken ebeveynin
  `osc`'yi sarmalayıcıya bağlaması da reset örnekleyicisi sayılır; bu
  yüzden sarmalayıcı biçimi `W3010` alabilir, extern biçimi almaz.

### Diagnostics

- **E2024, üst düzey bir `const`'taki negatif kaydırma miktarında
  ifadedekiyle aynı tanıyı verir** (#491, ADR-0149 Karar 6). 0.1.10'da
  `const C : u8 = 1 << -1` etiket olarak `shift must be in the range
  0..128`, neden olarak `the result exceeds the i128 range`, help olarak
  `use a smaller shift amount` alıyordu; miktar negatif olduğu için ikisi
  de yanlıştı. Şimdi etiket miktarın üstündedir (`this amount is -1 at
  compile time`), neden SystemVerilog'un miktarı işaretsiz okumasıdır,
  help öteki işleci ve mutlak değeri gösterir (`x >> 1 for x << -1`);
  metin tip denetiminin `y = x << -1` için verdiğiyle aynıdır ve tek
  yerden gelir. İleti (`invalid shift amount: -1`), tanı kodu ve 128 ve
  üstü pozitif miktarın tanısı değişmez.
- **E3003 ve W3010'un help'i, bir örneğin saat çıkışında (`p.c0`) reset
  paylaşan biçimlerde, yazıldığı gibi uygulanınca derlenen biçimi
  söyler** (#515; #541'in karışık grubu). 0.1.10'da iki çocuk ham reset
  portuyla aynı PLL saatinde ebeveynin ham reset'ini aldığında (`raw reset
  'rst' is synchronized twice on 'p.c0'`) help çocuğun ham reset portunu
  kaldırmayı söylüyordu; uygulanınca `E4011` geliyordu. Şimdi help o
  saatteki örnekleri ham reset'i alan yeni bir modülün çocukları yapar:
  `instances 'a' and 'b' run on 'p.c0': put them in one new module that
  has a clock port bound to 'p.c0' and a raw reset port of the same kind
  as 'rst'`. Otomatik reset'in paylaşımında da (`E3003`, `W3010`) aynı
  saatte birden çok çocuk, aynı alanda iki PLL saati (`p.c0`, `s.c0`) ya
  da ebeveynin bir örnek saatiyle bir çocuğun içindeki saat (`p.c0`,
  `w.p.c0`) birlikte reset örnekliyorsa help her saat için bir çocuk
  yazar; 0.1.10'da birini yazıyordu ve uygulanınca öteki çocuk `E4011`
  alıyordu. Tek çocuklu biçimlerin help'i, tanı kodları, makine önerileri
  ve üretilen SV değişmez; `volt explain E3003` ve `W3010` bu biçimi
  anlatır.

## [0.1.10] - 2026-12-01

### Behavior changes

- **Davranış değişikliği.** Bir örneğin saat çıkışı (`extern` PLL'in
  `p.c0`'ı) PLL'i örnekleyen modülün `.sdc` ve `.xdc` dosyalarında bir saat
  olarak tanınır (#514; sessiz yanlış düzeltmesi, ADR-0100; ADR-0157).
  0.1.9 bu saati ebeveynin kısıt modelinde hiç bilmiyordu: çıkışın
  bildirilmiş alanının frekansı olsa da (`out c0 : clock @Core`, `domain
  Core { frequency = 100.mhz }`) o saatle çalışan her köprü yorumda `? ->
  ?` ve `set_false_path` alıyordu, `AsyncFifo`'nun `set_bus_skew`'i
  kayboluyordu, tanı yoktu. Kaynağı bir saat tamponunun çıkışında (`out o
  : clock @i`) olan köprü de `? -> cclk` ve `set_false_path` alıyordu.
  Şimdi köprüler çocuğun kendi dosyasındaki sınırları alır (`set_max_delay
  -datapath_only <periyot>`, gray işaretçilerde `set_bus_skew`; `.sdc`'de
  `-ignore_clock_latency`) ve yorumlar iki saati adlandırır; saat
  tamponunun çıkışı girişinin saatidir. PLL saati ebeveynin dosyasında yine
  `create_clock` almaz (pin üstünde saat #494 ile, v0.2.0); `volt build
  --emit=sdc,xdc` bunu frekanslı alanda `W0022` ile söyler (`instance clock
  'p.c0' gets no create_clock in the constraint files of 'Top'`). Kaynağı
  `let` olan `sync()` bu saati `-from [get_clocks ...]` ile adlandıramaz:
  `set_false_path` kalır, nedenini bir yorum satırı söyler. Üretilen SV
  değişmez. Bir saat tamponunun çıkışına (ya da bir saat portunun alanında
  bildirilmiş bir örnek saatine) bağlanan çocuğun `@timing(clk >= F)` /
  `@timing(clk = F)` gereksinimi artık o portun frekansıyla denetlenir,
  çocuk doğrudan o porta bağlanmış gibi: tutmuyorsa `volt check` de
  `E0017` verir (0.1.9 bu denetimi atlıyordu; depoda böyle bir girdi yok).
  Kimi etkiler: frekanslı alanlı bir PLL saatini bir çocuğa bağlayan ve
  ebeveynin kısıt dosyalarını kullanan tasarımlar. Depoda `tests/ui/pass/168` (bir `W0022`, yorumlar),
  `tests/ui/fail/371` (yorumlar), `tests/ui/fail/384` (bir `W0022`) ve
  `examples/sample_link` değişti; örneğin `Core` (100 MHz) ve `Io` (25
  MHz) alanları frekanslarını aldı (önce #514 yüzünden frekanssızdı),
  `ClockedTop`'un köprüleri `Fabric`'inkilerle aynı. Ne yapmalı: `W0022`
  alan ebeveynde o saatin register'larını zamanlamak için kendi kısıt
  dosyanıza pine bir `create_clock` yazın (`pll/core_clk`) ya da saat
  portuna bağlandığı çocuğun dosyalarını kullanın. #514 için ebeveynin
  dosyasına elle eklenen köprü satırları (`set_max_delay`,
  `set_bus_skew`) artık gereksizdir.
- **Davranış değişikliği.** Bir `sync()` kaynağını yakalayan saat,
  otomatik reset portunu örnekleyen saatlerden sayılır (#531; sessiz
  yanlış düzeltmesi, ADR-0100; ADR-0156). Başka alandan gelen bir port
  kaynağı (`in d : bool @A`, `q = sync(d, b_clk)`) senkronizörden önce
  kendi alanının saatinde bir yakalama register'ına (`sync_d_src`) alınır;
  aşamalar hedef saattedir. 0.1.9 (en az 0.1.7'den beri) yakalama saatinin
  bu flop'unu saymıyordu: o saat başka bir flop sürmüyorsa yakalama
  register'ı ile aşamalar aynı otomatik `rst`'yi senkronizörsüz
  paylaşıyordu, tanı yoktu (async alanlarda yalnız `W3009`). Bir reset
  bırakması iki saatten birine senkron, ötekine asenkrondur. Şimdi bu
  tasarım async alanlarda `E3003`, senkron alanlarda `W3010` alır; çocuk
  modülde de (ebeveyn ham reset'li olsa bile) tanı çocuktadır. Üretilen
  SV değişmez. Kimi etkiler: iki saat alanında otomatik reset'i paylaşan
  bir `sync()` köprüsü; kaynak, alanının saati başka hiçbir flop sürmeyen
  açıklamalı bir port (`tests/ui/pass/13_cdc_correct_bridge.volt` ve
  `tests/ui/pass/148_clockless_child_annotated_output.volt`'un 0.1.9
  biçimi). Derleyicinin `E3001` ve `E3012` için önerdiği `sync()`
  düzeltmesi böyle bir tasarımda uygulanınca da bu tanı gelir: düzeltmenin
  eklediği yakalama register'ı o saatin flop'udur. Depoda `pass/13`,
  `pass/148`, `tests/fixtures/parity/p24` ve `tests/suggestions`'ın on
  `E3001`/`E3012` fikstürü ham reset portu aldı (SV'leri değişti: her saat
  kendi zincirini alır); `parity/p01` ve `p19` (`E0003` ile reddedilir)
  ek olarak `W3010` alır. `examples/`, şablonlar ve kitabın blokları
  değişmedi. Ne yapmalı: reset'i ham giriş portu olarak bildirin (`in
  ext_rst : reset(async, active_high)`, senkron alanlarda `reset(sync,
  active_high)`): her saat kendi bırakma zincirini alır. Alanın
  register'ı yoksa `reset = none` de yeter.
- **Davranış değişikliği.** Yalnız bir açıklamada geçen (`in x : bool
  @b_clk`), yalnız bir saat çıkış portuna atanan (`co = b_clk`) ya da
  kenarsız bir alanın (`clock = none`) saati reset örneklemez (#512;
  ADR-0156). 0.1.9 bu saatleri sayıyordu: register'larının hepsi `a_clk`'te
  olan iki async alanlı modül yanlış `E3003` ("asynchronous reset 'rst' is
  shared by 2 clock domains"), senkron alanlarda yanlış `W3010` alıyordu;
  kenarsız saatin bir çocuğa bağlanması da `W3010` veriyordu. Şimdi bu
  tasarımlar derlenir (async kökte `W3009`). Kimi etkiler: bu tanıdan
  kaçınmak için ham reset portu yazan tasarımlar (port kalabilir, sonuç
  aynı) ve uyarıyı bekleyen testler. Depoda `tests/real_bugs/204`'ün ve
  `tests/ui/fail/386`'nın `W3010`'u gitti. Ne yapmalı: bir şey gerekmez.
- **Davranış değişikliği.** Ham reset portlu bir modül, reset'li bir
  `clock = none` alanının saatini otomatik reset'li bir çocuğa
  bağladığında `volt check` ve `volt build` iç hatayla duruyordu
  ("entered unreachable code", çıkış kodu 101). Şimdi `E3016` verilir:
  "raw reset 'rst' would be released on clock 'nclk' of domain 'N', which
  has no clock edge"; help alana `reset = none` yazmayı söyler (#521;
  ADR-0156). Önce kabul edilen hiçbir girdi reddedilmez; zinciri
  kullanılmayan kenarsız saat (çocuksuz) eskisi gibi temiz derlenir. Ham
  reset türü alanınkiyle uyuşmayan biçimde `E3003`'ün yanına `E3016` de
  gelir. Kimi etkiler: önce çöken tasarımlar. Ne yapmalı: kenarsız alana
  `reset = none` yazın; alan register zamanlamalıysa ona bir kenar verin
  (`clock = posedge`).

### Geliştirici notu — Fark testi register, `prev()` ve `prev()`'li değişmez üretir (#458 aşama 2, #413, #209, ADR-0155, 2026-12-01)

- Üreteç geçerli bir ifadenin tam sayı ve `bits<N>` yapraklarının bir
  kısmını o ifadenin register'ı yapar: reset değeri sabit (0 ya da 0
  olmayan), ataması `r <= e`, `if c { r <= e }` ya da `if/else`, bazen
  register'ın kendisinden (sayaç, biriktirici). Geçerli ifadelerin
  yarısına `invariant: prev(e, N) op sağ` eklenir (N 1–4; sağ yan literal,
  gölge register zinciri ya da `e`'nin kendisi).
- Model (`crates/volt-difftest/src/state.rs`) vektör dizisi üzerinde
  çevrim çevrim koşar: reset kenarından sonra register'lar reset
  değerinde, her kenarda kenardan önceki değerlerle güncellenir, atanmayan
  register değerini tutar; `prev(x, N)` ilk N çevrimde karşılaştırılmaz
  (ADR-0040 §5). Değişmez tam modelin yanlış dediği çevrimlerde düşmeli:
  Verilator'ın iletisinin zamanı testbench'in yeni `C <çevrim> <zaman>`
  satırıyla çevrime eşlenir; yeni bulgu sınıfı "contract did not fire".
- Kapsam raporunda `prev(x)`, `prev(x, N)` ve yeni "state" satırları
  (register tipleri, reset değeri, atama biçimleri, register okuma,
  değişmez) üretilir; "stage 2 (#458)" notları kalktı. Rapor bir "state"
  satırı basar (register, değişmez, doğru/yanlış/karşılaştırılmayan
  çevrim sayıları).
- Beklenen ret ölçütüne durum tablosu girdi: portu, `let`'i ya da
  register'ı okuyan reset değeri E2021 (#209'un biçimi; v0.1.7 bu beş
  satırın 40 örneğini kabul eder), `prev()`'in port ya da 0 derinliği ve
  RTL'de `prev()` E5017 (iki ayrı `volt check`: E5017 tip denetiminin
  tanılarını gizler).
- Yeniden bulma: v0.1.3 ile (`cargo run --release -p volt-difftest
  --example volt-difftest-run -- --volt <yol> --skip t`, tohum 20261104,
  2000 ifade) aşama #413'ü buldu; en küçük biçim `invariant: prev(p142 +
  p4, 2) > 1` (`u3`): v0.1.3 `$past(p142 + p4, 2) > 3'd1` yazar, toplamın
  elde biti kaybolur.
- Üretilmeyen iki biçim: register okuyan ifadede `ensures` (derleyici
  E1001; kural `docs/spec`'te yok, kitapta var) ve değişken indeksli seçim
  içeren `prev()` (Verilator 5.054 `$past`'in içindeki değişken indeksi
  reddeder; ADR-0040 `$past`'i Verilator'ın hedefi saymaz).
- Gece süresi: aynı tohum ve sayıyla (2026120100, 12 500 ifade, 53 toplu
  koşu; Docker'da Verilator 5.054) bir parçanın testi main'de 318 sn, bu
  değişiklikle 414 sn (+96 sn, %30). Gece koşusunun test adımı parça
  başına 6–8 dk, zaman aşımı 300 dk: `difftest.yml` değişmedi.

## [0.1.9] - 2026-12-01

### Behavior changes

- **Davranış değişikliği.** Kısıt dosyalarında (`--emit=sdc,xdc`) bir
  register'ın hücre adları üretilen SV'nin adlandırmasından, tek bir
  tablodan türer (#219, #511; sessiz yanlış düzeltmesi, ADR-0100;
  ADR-0154). 0.1.8 struct register'a yazılan `@timing(max_delay)`,
  `@false_path` ve `@multicycle`'ı `get_cells {p_reg*}` diye yazıyordu.
  SV'de o register'ın hücreleri `p_a_reg`, `p_b_reg`'dir; desen hiçbir
  hücre bulmuyor, zamanlama aracı kısıtı bir uyarıyla düşürüyordu
  (OpenSTA `Warning 349`, çıkış 0), tanı da yoktu. Şimdi alan başına bir
  desen yazılır: `get_cells {p_a_reg* p_b_reg*}` (iç içe alan
  `p_i_x_reg*`, dizi alanı `p_arr_reg*`). 0.1.8'de `slow` register'ının
  deseni `slow_reg*`, `slow_reg…` adlı ikinci bir register'ın hücrelerini
  de seçiyordu ve kısıt ona da uygulanıyordu. Şimdi bir niteliğin ya da
  bir `sync()` senkronizörünün aşamalarının deseni modülün başka bir
  flop'unu da seçiyorsa (register, struct alanı, üretilen senkronizör ya
  da reset zinciri register'ı, yerleşik primitif örneği) `E0017` verilir
  ve kısıt dosyası yazılmaz. Tanı iki adı, deseni ve bir yeniden
  adlandırmayı söyler; `volt explain E0017` iki kuralı da anlatır. Kimi
  etkiler: struct register'a zamanlama niteliği
  yazan tasarımlar (kısıt dosyaları değişir) ve kısıtlı bir register'ın
  yanında adı `<ad>_reg` ile başlayan bir register bulunan tasarımlar
  (önce kabul ediliyordu, şimdi `E0017`). Depoda (`examples/`, şablonlar,
  `tests/ui/pass`, fikstürler, `tests/real_bugs`, kitabın blokları) ikisi
  de yoktu: hiçbir dosya `E0017` almadı, hiçbir kısıt satırı değişmedi.
  `examples/sample_link/scaler.volt` #511 yüzünden alanlara ayrılmış
  register'lar kullanıyordu; struct register'lara döndü. Ne yapmalı:
  `E0017` alan bir tasarımda register'lardan birini yeniden adlandırın
  (tanının önerdiği ad, örneğin `slow_reg` → `slow_r`). Struct
  register'ın alanlarını kısıt için ayrı register'lara böldüyseniz
  struct register'a dönebilirsiniz. Kısıt dosyalarını yeniden üretin.
- **Davranış değişikliği.** Kısıt dosyalarında (`--emit=sdc,xdc`) bir
  `sync()` kaynağının saati ve bir saat portunun alanı alan çıkarımından
  okunur (#372, #421; sessiz yanlış düzeltmesi, ADR-0100; ADR-0153).
  0.1.8 kaynağın saatini kaynağın metninden sığ izliyordu. Kaynak 8'den
  çok `let` arkasındaysa, bir örnek çıkışıysa (`let so = s.o`), bir `comb`
  bloğunda sürülen `wire`'sa, bir struct literal `let`'iyse ya da bir saat
  portunun adıyla açıklanmışsa (`in d : bool @a_clk`) `.xdc` köprüyü
  `# sync 'sync_so': ? -> b_clk` yorumu ve `set_false_path` ile yazıyordu:
  senkronizöre giden yol Vivado'da hiç zamanlanmıyordu, tanı da yoktu.
  Şimdi bu köprüler kaynak saatin periyoduyla `set_max_delay
  -datapath_only` alır, yorum iki saati de yazar; `.sdc`'nin
  `set_false_path`'ine `-from` eklenir. Başka bir saat portuyla açıklanan
  saat portu (`in c1 : clock @c0`) o portun alanındadır: yanlış `W0022`
  gider, alanın frekansıyla `create_clock` yazılır. Üretilen SV de
  değişir: `@a_clk` açıklamalı bir port kaynağı, `@A` yazımında olduğu
  gibi, senkronizörden önce kendi saatinde yakalanır (`sync_<x>_src`) ve
  geçiş bir çevrim uzar. Kaynağın alanı kenarsızsa (`clock = none`) bu
  yakalama `E3016` alır; `@A` yazımı 0.1.8'de de aynı tanıyı alıyordu,
  iki yazım artık aynı davranır. Aynı alanda birden çok saat portu varsa
  yorum alanın ilk saat portunu adlandırır. Kimi etkiler: bu biçimlerden
  birini kullanıp kısıt dosyası üreten tasarımlar. Depoda
  `tests/ui/pass/162`'nin altı ve `tests/real_bugs/373`'ün iki köprüsü
  sınırlandı, `141`–`144`'te yalnız yorum satırları değişti;
  `examples/`, şablonlar ve kitabın blokları değişmedi. Ne yapmalı:
  kısıt dosyalarını ve SV'yi yeniden üretin. Bu köprüler için elle
  eklediğiniz `set_max_delay -datapath_only` satırlarını silin: üretilen
  dosya aynı yolu artık kendisi kısıtlıyor, aynı yol için iki satır
  kalmasın. `@a_clk` açıklamalı port kaynağının yakalanmasıyla gelen bir
  çevrimlik gecikmeyi hesaba katın.

- **Davranış değişikliği.** Ebeveynin ham reset'inden bir çocuğun otomatik
  reset portuna (`rst` / `rst_n`) bağlanan bırakma zinciri, çocuğun
  reset'li register'larının saatinden seçilir (#507; sessiz yanlış
  düzeltmesi, ADR-0100; ADR-0152). 0.1.8 çocuğun port sırasındaki ilk
  reset'li saatinin zincirini bağlıyordu; o saat hiç kullanılmıyorsa ya da
  yalnız bir `extern module` örneğine gidiyorsa çocuğun register'ları başka
  bir saatin zinciriyle, kendi saatlerine asenkron bırakılıyordu. Tanı
  yoktu; zamanlama aracı da bu yolu yakalamaz (OpenSTA onu MET gösterir).
  Şimdi extern'e giden ve hiç kullanılmayan saat aday değildir: bu
  tasarımlarda üretilen SV değişir (`.rst(rst_sync_a_clk_stage1)` yerine
  `.rst(rst_sync_b_clk_stage1)`). Çocuğun register'ları bir örneğin saat
  çıkışındaysa (`ca: p.c0`) ve öteki saati yalnız bir extern'e gidiyorsa
  `E4011` alır, çocuğun tek saati `p.c0` olduğunda olduğu gibi (önce
  `osc`'un zinciri bağlanıyordu). Üretici bağladığı zinciri çocuğun reset'i
  okuyan register'larının saatleriyle denetler; zincir hiçbirinin saatine
  ait değilse `E3003` (yeni kod yok). Bu, çocukta `reg(sys_clk)` bildirilip
  hiç yazılmadığı ve reset'li register'ın başka saatte olduğu biçimi de
  reddeder: 0.1.8 orada `W3010` ile yanlış saatin zincirini bağlıyordu.
  `volt check` ve dil sunucusu da bu tanıyı gösterir. Kimi etkiler: ham
  reset portlu bir ebeveynin, birden çok reset'li saat alanı olan bir
  çocuğa otomatik reset verdiği tasarımlar; `examples/`, şablonlar,
  `tests/` ve kitabın blokları bu biçimi kullanmıyor (çıktıları
  değişmedi). Ne yapmalı: üretilen SV'yi yeniden üretin. `E4011` ya da bu
  `E3003`'te çocuğa ham bir reset portu verip ebeveynin ham reset'ini ona
  bağlayın (`in rst : reset(async, active_high)`, `rst: ext_rst`); çocuk
  reset'i kendi saatlerinin her birinde senkronlar. `E3003`'ün help'i bu
  yolu gösterir; `E4011`'in help'i (ebeveyne aynı alanda bir saat portu)
  bir örneğin saatinde çalışan çocuğa uymaz, orada da ham reset portunu
  kullanın.

## [0.1.8] - 2026-11-30

### Behavior changes

- **Davranış değişikliği.** Bir örneğin saat çıkışı kendi saat alanını
  açar: bir `extern module`'ün (PLL, saat tamponu) açıklamasız saat çıkışı
  (`out c0 : clock`) ya da hiçbir giriş saatinin bağlamadığı sembolik
  alanlı saat çıkışı (`out c1 : clock @Out1`) örnek ve port başına yeni
  bir alandır, tanılarda `@p.c0` (#208; sessiz yanlış düzeltmesi,
  ADR-0100; ADR-0150). 0.1.7 böyle bir çıkışa alan vermiyordu: onunla
  çalışan her şey hiçbir alana ait değilmiş gibi denetlenmiyordu; giriş
  saatinden PLL saatine, PLL'in bir çıkışından ötekine ve geri giden
  senkronizörsüz yollar tanısız derleniyordu, ve üst modülün otomatik
  reset'i PLL saatleriyle çalışan register'lara uyarısız gidiyordu
  (bildirilmiş alanlı çıkışta da). Şimdi bu kesişmeler `E3001`, PLL
  saatiyle paylaşılan otomatik reset `W3010` (async reset'te `E3003`)
  alır. PLL saatini üst modülden saat çıkışı olarak vermek
  (`out cout : clock`, `cout = p.c0`) de `E3001` alır. Kimi etkiler:
  açıklamasız ya da sembolik saat çıkışlı bir `extern module` örnekleyen
  tasarımlar; `examples/`, şablonlar ve kitabın blokları böyle bir çıkış
  kullanmıyor. Ne yapmalı: iki saat gerçekten ilişkisizse kesişmeyi, saat
  portu PLL çıkışına bağlı bir alt modülde `sync()` ile yazın (bu modülde
  `sync(x, p.c0)` yazılamaz); PLL çıkışı bilinen bir saatse ona alan
  bildirin (`out c0 : clock @Fast`, `domain Fast { … }`) ve o alanı
  kullanın; PLL saatini dışarı veren portu da aynı alanla bildirin
  (`out cout : clock @Fast`). Paylaşılan reset için reset'i üst modülde
  ham port olarak bildirip PLL saatiyle çalışan çocuğun ham reset portuna
  bağlayın; çocuk onu kendi saatinde senkronlar. Help'ler bu yolları
  gösterir; bu durumda ham port önerisi makine önerisi olarak verilmez.
  Aynı PLL'in iki çıkışı ilişkisiz iki saat sayılır.
- **Davranış değişikliği.** Reset paylaşımı saatleri alan olarak sayar:
  aynı alandaki iki saat portu (`in c1 : clock @c0` ya da ikisi `@Core`)
  tek saattir (#79; ADR-0150). 0.1.7 bunlara yanlış bir `W3010` ("reset
  'rst' is shared by 2 clocks ('c0', 'c1')") veriyordu, async reset'te
  yanlış bir `E3003` ile derlemeyi durduruyordu; yalnız atanan bir saat
  çıkış portu da (`co = ci`, `cout = p.c0`) reset'i örnekleyen bir saat
  sayılıyordu. Şimdi uyarı yok ve async biçim derlenir (birim kökündeyse
  `W3009` ile). Kimi etkiler: aynı alanda birden çok saat portu olan
  modüller ve saat çıkış portu olan modüller. Ne yapmalı: bu tasarımlar
  için eklenmiş ham reset portu artık gerekmez; kaldırılabilir. İki
  ayrı alanın paylaştığı reset aynen `W3010` ya da `E3003` alır; aynı
  alandaki iki saat portunun modülü çok saatli yapması ve açıklamasız
  sinyalin `E3010` alması değişmez.
- **Davranış değişikliği.** Bir register'ın reset değeri bir çalışma
  zamanı değeri okursa `E2021` (#209; sessiz yanlış düzeltmesi, ADR-0100;
  ADR-0151). 0.1.7 reset değerinin sabit olmasını yalnız struct
  register'ında istiyordu; öteki tiplerde reset değeri bir port, `let`,
  register, ifade, `wire` ya da örnek çıkışı olabiliyordu (`reg r : u8 =
  a`). Bu değer reset etkinken yükleniyor ve saat alanı (`E3001`) ile
  güven (`E3009`) denetimlerinin dışında kalıyordu: başka bir saat
  alanından bir sinyal senkronizörsüz, gizli bir sinyal açık bir
  register'a tanısız giriyordu; asenkron reset'te sentez standart bir
  flip-flop değil, mandal ve set/reset flop'larıyla bir öykünme
  üretiyordu. Şimdi reset değeri yalnız literallerden, `const`
  adlarından, enum varyantlarından, generic parametrelerden ve bunların
  fonksiyonlarından kurulabilir; port, register, `wire`, `let`, örnek
  çıkışı, `sync()` ya da `prev()` okuyan reset değeri `E2021` alır: "the
  reset value of register 'r' is not a compile-time constant" (struct
  register'ının iletisi de bu biçimi alır). Kabul kalan biçimler: literal
  (128 bitlik geniş literal dahil), sabit ifade (`K + 1`), `const` adı,
  enum varyantı, generic parametre (`N`), sabitlerden dizi ve struct
  literali, `as` ve `~` ile yazılan sabitler, sabit argümanlı fonksiyon
  çağrısı. Önce yanlışlıkla `E2021` alan iki struct biçimi artık kabul:
  struct reset değerinde bir sabitten bit ya da aralık seçimi (`P { a:
  K[3:0] as u4, b: 0 }`) ve hiç örneklenmemiş generic şablonda generic
  parametre (`= N`). Kimi etkiler: reset değerinde bir sinyal okuyan
  tasarımlar; `examples/`, şablonlar, testler ve kitabın blokları böyle
  bir reset değeri kullanmıyor. Ne yapmalı: register'ı bir sabite
  resetleyin ve sinyali bir `on` bloğunda yükleyin. Bir pin değerini
  reset'te yüklemek isteyen tasarım (strap pinleri) onu reset
  bırakıldıktan bir çevrim sonra yükler: `reg started : bool = false` ve
  `on clk { started <= true; if !started { mode <= mode_pins } }`. Help
  bu deseni gösterir.

### Geliştirici notu — reset değeri çalışma zamanı değeri okumaz (#209, ADR-0151, 2026-11-30)

- Kural yapısal ve tek yerde: `crates/volt-hir/src/typeck/reset_value.rs`
  (struct'a özel `check_struct_reset` kaldırıldı). `reads_runtime_value`
  reset değerinin ağacını yürür; her adın türü ad çözümlemesinden
  `names_a_compile_time_value` ile okunur (pozitif liste, `_` kolu yok;
  yerleşikler için `builtin_is_pure`). Sabit değerlendirici kullanılmaz:
  i128 aralığı ve sabitten seçim kuralı etkilemez. Derleme zamanı
  adlarından kurulan değer hiçbir alana ve güven seviyesine ait olmadığı
  için `domain/walk.rs` ve `trust.rs`'e kural eklenmedi.
- Testler: `crates/volt-driver/tests/reset_value_tests.rs`,
  `tests/ui/fail/372`–`383`, `tests/ui/pass/170`–`171`,
  `tests/real_bugs/209_reset_value_signal.volt`, tohumlanmış hata türü
  `reset.signal-value`; `wide_literal_sim_tests.rs`'in dört #207 testi
  değişmeden geçer. Gevşeyen mevcut test yok; üç testin `tests/ui/pass`
  sayımı iki yeni dosya için 154'ten 156'ya çıktı.
  `typeck_tests.rs` `reg_without_type_infers_from_non_literal_init` tipi
  bir porttan (`reg r = a`) çıkarıyordu; o biçim artık E2021 olduğu için
  çıkarım bir `const` adından sınanır, port biçiminin E2021 aldığı ve
  tipinin yine u8 çıkarıldığı ayrıca denetlenir. Fark testinin üreteci
  register üretmediği için ret tablosuna satır eklenmedi.

### Geliştirici notu — saat kimliği (#208, #79, ADR-0150, 2026-11-29)

- K8 (`crates/volt-hir/src/domain/instance.rs` `open_instance_clocks`):
  haritada anahtarı olmayan açıklamasız ya da sembolik saat çıkışına
  `DomainSource::InstanceClock` kaynaklı yeni alan (`tables.rs`
  `instance_clock_domain`); bütün örnek saat çıkışlarının alanı
  `DomainResult::instance_clocks`'a yazılır.
- RDC: "bir reset'i hangi saatler örnekliyor" tek fonksiyonda
  (`rdc/facts.rs` `reset_samplers`): ham portla beslenmeyen ve flop
  sürebilen saat portları (`ClockFact::drives`: yalnız atanan çıkış saati
  sayılmaz) ve otomatik reset'li çocuk saat portuna bağlanan örnek
  çıkışları (alan `instance_clocks`'tan), alan başına bir üye. `share.rs`
  onu gruplar; R6 (`converge.rs`) değişmedi.
- Help'ler: örnek saatine `sync()` yazılamadığı için hedefi örnek saati
  olan E3001'in help'i alt modül ya da alan bildirimidir; saatten saate
  atamada alan bildirimi; bileşik ve saatsiz örnek E3001'inin `sync()`
  hedefi `sync_target`'tan; örnek saatli paylaşımda W3010/E3003'ün ham
  port önerisi (uygulanınca E4011) yerine help.
- Testler: `crates/volt-hir/tests/clock_identity_tests.rs`,
  `tests/ui/pass/168`–`169`, `tests/ui/fail/370`–`371`,
  `tests/real_bugs/{208_extern_clock_output_domain,79_same_domain_two_clock_ports}.volt`,
  tohumlanmış hata türü `cdc.leak-derived-clock`. Gevşeyen mevcut test
  yok; üç testin `tests/ui/pass` sayımı iki yeni dosya için 152'den 154'e
  çıktı (`ui_pass_build_tests.rs`, `ui_semantic_tests.rs`,
  `parser_tests.rs`); `seeded_bug_tests.rs`'e yeni pass dosyalarının
  mutantları için elle sınıflandırma satırları eklendi.

## [0.1.7] - 2026-11-29

### Behavior changes

- **Davranış değişikliği.** Generic `const S : Trit` parametresi tip
  denetiminde bir Trit'tir: S'nin geçtiği her ifade, aynı yerde bir `Trit`
  sinyali olsaydı alacağı tipi ve değeri alır (#468; sessiz yanlış
  düzeltmesi, ADR-0100; ADR-0148). 0.1.6 S'yi bir tamsayı literali sayıyordu:
  `S * x` (x : `i8`) tamsayı çarpımı kuralıyla `i16`'ydı ve bir işlemin
  işleneniyken `i8`'de sarmıyordu; `M<1>` içinde x = -128 için `(-S * x) as
  i12` +128 veriyordu, aynı ifade `Trit` sinyaliyle (t = -1) -128 verir
  (type-inference.md §3.3, ADR-0145 Karar 8; `volt test` ile Verilator'da
  ölçüldü, #468). Şimdi `S * x` `i8`'dir ve A15 köşesinde sarar; tipsiz bir
  `let`'in teli daralır (`let p = S * x` 16 bitten 8 bite, `let s = S` 32
  bitten 2 bite); `-S`, `S * S` ve `if c { S } else { -S }` `Trit`, `S + 1`
  `i3`'tür. Önce kabul edilen şu girdiler artık reddedilir, bir `Trit`
  sinyaliyle olduğu gibi: indeks olarak S (`x[S]`, `x[S +: 2]`, `x[S + 1 :
  S]`: `E2003`, ADR-0146, ADR-0147), bir tamsayıya atama (`w = S`, w :
  `i8`: `E2003`), `S * u` (u : `u8`) ve `S << 1` (`E2003`), `S * 2` ve
  {-1, 0, +1} dışındaki argüman (`M<2>`: `E2011`). Önce `E2005` alan `S ==
  1` ve `match S` derlenir. Kimi etkiler: generic `const S : Trit`
  parametresi kullanan tasarımlar; `examples/` ve kitabın blokları böyle bir
  parametre kullanmıyor. Ne yapmalı: S'yi bir `Trit` sinyali gibi
  kullanın; indeks için `x[(S as i3 + 1) as u3]`, tamsayı için `S as i8`.
  Trit dışındaki generic const tiplerinin (`const W : u32`, `const K : i8`)
  tiplemesi değişmez.
- **Davranış değişikliği.** Generic argüman bir derleme zamanı sabitidir:
  `Scaled<-1>`, `Scaled<(-1)>`, `Scaled<0 - 1>` ve adlı bir sabit
  (`Scaled<NEG>`, `const NEG : Trit = -1`) kabul edilir ve aynı modülü
  adlandırır (#471; ADR-0148). 0.1.6 ilk üç biçime `E0010` ("comparison
  operators cannot be chained") ve `E0001`, adlı sabite `E2008` veriyordu;
  bir `Trit` parametresine -1 verilemiyordu. İşaretli parametre de negatif
  değer alır (`P<-1>`, `const K : i8`); değer parametrenin tipine sığmalıdır
  (`P<-129>` ve işaretsiz parametreye negatif değer `E2010`, ileti alt
  sınırı söyler). Negatif değerli örneğin modül adı `n` ile yazılır:
  `Scaled<-1>` → `Scaled_n1` (`rtl/Scaled_n1.sv`). `E2008`'in iletisi artık
  `must be a compile-time constant` der. Gerçek bir karşılaştırma zinciri
  (`a < b > c`, `a < -1 > b`) `E0010` almaya devam eder.
- **Davranış değişikliği.** Bir indeks işaretsiz olmalı: tipi işaretli
  tamsayı (`iN`) olan bir indeks artık `error[E2003]: an index must be
  unsigned, found 'i3'` verir; yardımı indeksi tabanın adres genişliğinde
  işaretsize açıkça çevirmeyi gösterir (#475; sessiz yanlış düzeltmesi,
  ADR-0100; ADR-0146, ADR-0147). 0.1.6 `x[i]`'yi (i : `i3`) tanısız
  derliyordu ve SystemVerilog indeksi işaretsiz okuduğu için i = -1 iken
  `x[i]` `x[7]`'yi, `TABLE[i]` ve `arr[i]` 7. elemanı okuyordu (v0.1.6
  hazırlığında `volt test` ile Verilator'da ölçüldü, #475). Aynı ret her
  indeks yolunda geçerlidir: bit seçimi, dizi elemanı (port, const,
  register), aralık seçiminin sınırı (`const K : i8`), parça seçiminin
  başlangıcı (`x[i +: W]`, `x[i -: W]`), atamanın sol tarafı (`on` ve
  `comb`), fn gövdesi, kontrat; indeks işaretli bir ifade olduğunda da
  (`a + b`, `a - b`, `a + 1`, `-a`, `t as i3`, `t * a`, `3i8`). Kural
  değere değil tipe bakar: değeri hiç negatif olmayan bir `iN` indeks de
  (`const K : i8 = 3` ile `x[K]`) reddedilir; negatif değerli sabit
  (`const K : i8 = -1`) E2006 yerine E2003 alır. Kimi etkiler: indeksi
  `iN` ya da işaretli bir ifade olan tasarımlar; `examples/`,
  `tests/ui/pass` ve kitabın blokları böyle bir indeks kullanmıyor. Ne
  yapmalı: indeksi açıkça
  tabanın adres genişliğinde işaretsize çevirin: `x : u8` için
  `x[i as u3]`, `[u8; 4]` için `arr[i as u2]`; i = -1 için bu yine
  `x[7]`'yi okur, ama kaynak bunu söyler. Ya da indeksi baştan `uN`
  tanımlayın. Öteki indeks tipleri (uN, literal, `bits<N>`, `bool`, enum,
  Trit tutmayan dizi) değişmez. Ölçüm: main (b237311a) ile bu dalın
  ikilileri gölgenin girdisinde (`examples/` dahil 500 dosya) ve
  `tests/ui/fail`'de `volt build --single-file --emit=sva,sdc` ve
  `volt check` ile çalıştırıldı: 833 dosyanın 819'unda çıkış kodları,
  üretilen dosyalar ve tanı kodları aynıdır, 14 fark yeni dosyaların yeni
  E2003'leridir; kitabın 31 `volt` bloğu iki ikiliyle aynı sonucu verir.
- **Davranış değişikliği.** Bir kaydırma miktarı işaretsiz olmalı: tipi
  işaretli tamsayı (`iN`) olan bir miktar artık `error[E2003]: a shift
  amount must be unsigned, found 'i3'` verir; yardımı miktarı aynı
  genişlikte işaretsize açıkça çevirmeyi gösterir (#480; sessiz yanlış
  düzeltmesi, ADR-0100; ADR-0149). 0.1.6 `x >> i` ve `x << i`'yi (i : `i3`)
  tanısız derliyordu ve SystemVerilog kaydırma miktarını işaretsiz okuduğu
  için i = -1 iken `x >> i` `x >> 7`, `x << i` `x << 7`, işaretli `s >> i`
  `s >>> 7` oluyordu; i : `i4` = -1 için miktar 15'ti, `u8` sonuç 0 ve
  işaretli sonuç işaret bitleri (#475'in düzeltmesinde `volt test` ile
  Verilator'da ölçüldü). Aynı ret her kaydırmada geçerlidir: `<<` ve `>>`,
  sol işlenen `uN`, `iN` ya da `bits<N>`; miktar port, `let`, register,
  `const` (`const K : i8`), sonekli literal (`3i8`) ya da işaretli bir
  ifade (`a + b`, `a - b`, `-a`, `t as i3`); kaydırma atamanın sağ
  tarafında (`on`, `comb`), sol tarafın indeksinde, `const` bildiriminde,
  fn gövdesinde ve kontratta. Kural değere değil tipe bakar: değeri hiç
  negatif olmayan bir `iN` miktar da (`const K : i8 = 3` ile `x >> K`)
  reddedilir. Kimi etkiler: kaydırma miktarı `iN` ya da işaretli bir ifade
  olan tasarımlar; `examples/`, `tests/ui/pass` ve kitabın blokları böyle
  bir miktar kullanmıyor. Ne yapmalı: miktarı açıkça aynı genişlikte
  işaretsize çevirin: i : `i3` için `x >> (i as u3)`; i = -1 için bu yine
  `x >> 7`'dir, ama kaynak bunu söyler (-1 as u3 = 7; genişlik kadar ya da
  daha fazla kaydırma 0, işaretli `>>`'de işaret bitleri verir). 64 bitten
  geniş bir miktar `u64`'e çevrilir. Ya da miktarı baştan `uN` tanımlayın.
  Öteki miktar tipleri (`uN`, soneksiz literal) değişmez; Trit, `bits<N>`
  ve `bool` miktar bugünkü tanısını (`shift amount must be numeric`) alır.
  Ölçüm: main (8996ba9d) ile bu dalın ikilileri depodaki bütün `volt`
  dosyalarında (gölgenin girdisi, `examples/` dahil 504 dosya;
  `tests/ui/fail`'in 348'i; `tests/suggestions`, `tests/fuzz_regressions`,
  `tests/quickfix`'in 109'u) ve kitabın 31 `volt` bloğunda `volt build
  --single-file --emit=sva,sdc` ve `volt check` ile çalıştırıldı: 992
  girdinin 976'sında çıkış kodları, üretilen dosyalar ve tanı kodları
  aynıdır, 16 fark yeni dosyaların (on beş `tests/ui/fail`, bir
  `tests/real_bugs`) yeni E2003'leridir.
- **Davranış değişikliği.** Değeri derleme zamanında bilinen negatif bir
  kaydırma miktarı artık `error[E2024]: invalid shift amount: -1` verir;
  yardımı negatif olmayan bir miktarı ya da öteki yönün işlecini gösterir
  (`x >> -1` için `x << 1`) (#488; sessiz yanlış düzeltmesi, ADR-0100;
  ADR-0149 Karar 6). Bir önceki maddenin kuralı tipe bakar; soneksiz
  literalin tipi literaldir ve generic `const K : i8` de literal kalır
  (ADR-0148), bu yüzden 0.1.6 `x >> -1`, `x << -1`, `x >> (0 - 1)`, `x >>
  (2 - 3)` ve `G<-1>` ile `x >> K`'yi tanısız derliyordu. Üretilen SV `x
  >> -1`'di; SystemVerilog kaydırma miktarını işaretsiz okur ve 32 bitlik
  -1'i 2^32 − 1 sayar: x : `u8` = 151 için `x >> -1` = 0, `x << -1` = 0,
  işaretli `s >> -1` = -1, `G<-1>` ile `x >> K` = 0 (`volt test` ile
  Verilator 5.054'te ölçüldü). Sabit değerlendirmede aynı miktar zaten
  E2024'tü (`const C : u8 = 1 << -1`; o tanı değişmez ve tek kalır). Aynı
  ret her kaydırmada geçerlidir: `<<` ve `>>`, sol işlenen `uN`, `iN` ya
  da `bits<N>`; miktar soneksiz literal (`-1`, `-0x1`, `(-1)`), literal
  aritmetiği olan sabit ifade, Trit dışı generic const ve onunla kurulan
  ifade (`G<3>` ile `x >> (K - 4)`) ya da açılan bir `for` döngüsünde
  döngü değişkeniyle kurulan ifade (i = 0 için `x >> (i - 1)`); kaydırma
  atamanın sağ tarafında, fn gövdesinde ya da generic modülün gövdesinde
  (her argümanla ayrı: `G<3>` kabul, `G<-1>` E2024). Kimi etkiler: negatif
  sabit miktar yazan tasarımlar; `examples/`, `tests/ui/pass` ve kitabın
  blokları böyle bir miktar kullanmıyor. Ne yapmalı: negatif olmayan bir
  miktar yazın ya da öteki yönün işlecini kullanın (`x >> -1` yerine `x <<
  1`); generic bir modülde argümanı negatif olmayan bir değer yapın.
  Değişmeyenler: pozitif ve sıfır sabit miktar (`x >> 3`, `G<3>` ile `x
  >> K`), sinyal miktar, `uN` tipli miktar (`x >> (K as u8)`); işaretli
  tipli negatif sabit (`const K : i8 = -1`, `-1i8`) bugünkü gibi E2003
  alır, ikinci tanı çıkmaz. Ölçüm: main (7545c463) ile bu dalın ikilileri
  depodaki bütün `volt` dosyalarında (971 dosya: `examples/`,
  `templates/`, `demo/` ve `tests/` altındaki her şey) ve kitabın 31 `volt`
  bloğunda `volt build --single-file --emit=sva,sdc` ve `volt check` ile
  çalıştırıldı: 1002 girdinin 992'sinde çıkış kodları, üretilen dosyalar
  ve tanı kodları aynıdır, 10 fark yeni dosyaların (dokuz `tests/ui/fail`,
  bir `tests/real_bugs`) yeni E2024'leridir.

### Geliştirici notu — negatif sabit kaydırma miktarı (#488, ADR-0149 Karar 6, 2026-11-29)

- `crates/volt-hir/src/typeck/binop.rs` `reject_shift_amount` üçüncü bir
  kural alır: sayısal olma ve işaretli tip kuralından sonra, tipi literal
  olan miktarın değeri tip denetiminin sabit değerlendirmesinden
  (`try_const_eval`) okunur, negatifse E2024 (`negative_shift_amount_error`).
  `uN` tipli miktara bakılmaz: sabit değerlendirme dönüşümü uygulamaz
  (#422) ve `x >> (K as u8)` (K : i8 = -1) yanlış bir E2024 alırdı. Üst
  düzey `const` bildiriminde tanıyı sabit değerlendirme verir
  (`in_const_item`, E2022 ve E2023 gibi).
- Fark testi: ret tablosu yeni `Operand::NegLit` (`-k`, `-(k)`, `a - b`)
  ile `negative integer constant: x << a` ve `... x >> a` satırlarını alır
  (E2024); modelin `Unspecified("negative shift amount")` okuması E2024
  olur. Ret kipi (tohum 458, satır başına 8) main'in ikilisiyle 16 negatif
  sabit örneğini kabul eder (`diffs=16`), bu dalınkiyle `diffs=0`.
- Testler: `crates/volt-hir/tests/negative_shift_amount_tests.rs`,
  `tests/ui/fail/361`–`369`, `tests/real_bugs/488_negative_shift_amount.volt`,
  `crates/volt-driver/tests/negative_shift_amount_sim_tests.rs` (yardımın
  kodu Verilator'da). Değişen mevcut test:
  `signed_shift_amount_tests.rs`'in `a_negative_unsuffixed_literal_amount_is_unchanged`'i
  #488'in bugünkü davranışını sabitliyordu; adı
  `a_negative_unsuffixed_literal_amount_is_e2024_not_e2003`, beklentisi
  E2024 oldu. `reject_tests.rs`'in kaydırma satırları testi miktarı
  satırın işlenenine göre denetler (`iN` satırında işaretli tamsayı,
  negatif sabit satırında negatif literal).

### Geliştirici notu — kaydırma miktarının kuralı tek fonksiyonda (#480, ADR-0149, 2026-11-29)

- `crates/volt-hir/src/typeck/binop.rs` `synth_shift` miktarı yeni
  `reject_shift_amount`'a sorar: sayısal olma kuralı (bugünkü tanı ve
  iletisi) ve işaretli tamsayı kuralı (tip arenasının `is_signed`'ı,
  ADR-0147'nin yüklemi) orada, bu sırayla; Trit sayısal olmadığı için
  bugünkü tanısını alır. Yardımın genişliği miktarın doğal genişliğidir,
  en çok 64. Reddedilen miktara W2013 ayrıca çıkmaz; kaydırmanın tipi sol
  işlenenin tipi kalır.
- Fark testi: ret tablosu (`reject::UNDEFINED`) yeni `Op::ShiftBy` ile
  `iN: x << a` ve `iN: x >> a` satırlarını alır (E2003; kaydırılan `uN`,
  `iN` ya da `bits<N>` portu); modelin `Unspecified("signed shift
  amount")` okuması E2003 olur. Ret kipi (tohum 458, satır başına 8)
  main'in ikilisiyle 16 işaretli miktar örneğini kabul eder (`diffs=16`),
  bu dalınkiyle `diffs=0`.
- Testler: `crates/volt-hir/tests/signed_shift_amount_tests.rs`,
  `tests/ui/fail/345`–`360`, `tests/real_bugs/480_signed_shift_amount.volt`,
  `crates/volt-driver/tests/signed_shift_amount_sim_tests.rs` (yardımın kodu
  Verilator'da). Mevcut testlerin hiçbiri işaretli miktarı kabul edilen
  girdi olarak kullanmıyordu; değişen mevcut test yok.

### Geliştirici notu — generic Trit sabitinin tipi tip denetiminden (#468, #471, ADR-0148, 2026-11-28)

- Monomorfizasyon parametrenin yerine geçen literali, parametrenin
  bildirilen tip referansıyla `GenerateInfo::generic_literals`'a yazar;
  ayrıştırıcı tipi yorumlamaz. Tip denetimi (`synth.rs` `is_generic_trit`)
  bildirilen tipi `Trit` olan parametrenin literalini Trit tipler; check
  kipinin literal kolu ve literal katlaması (`literal_fold.rs`) ona
  uygulanmaz.
- `CheckedTypes` tipi Trit olan ifadeleri ayrıca işaretler (`insert_trit`,
  `is_trit`). Üretici literalin Trit olduğunu ve genişliğini oradan okur
  (`trit.rs` `is_trit`'in literal kolu, `let_width.rs` `checked_trit`,
  `checked_trit_sig`); `is_trit`'in sözdizimsel tanıması büyümez (#467).
- Generic argüman ayrıştırıcının sabit değerlendirmesiyle hesaplanır
  (`mono/mod.rs` `arg_info`, `named_const`; değer `ArgValue`: işaret ve
  büyüklük). İleri bakış (`stmt.rs` `instance_generics_ahead`) sabit
  ifadenin aritmetiğini ve parantezlerini kabul eder; `parse_generic_args`
  parantezli sabit ifadeyi tip değil ifade olarak ayrıştırır.
- Fark testi: yeni t biçimi (`Variant::T`) ifadenin okuduğu ilk Trit portunu
  bir generic modülün `const S : Trit` parametresi yapar ve S = +1, 0, -1
  örneklerinden portun değerine göre birini seçer; beklenen değer a
  biçimininkidir. Elle hesaplanmış değerler t biçiminde de karşılaştırılır;
  `regress.rs` #468'in üç örneğini sabitler.
- Testler: `crates/volt-hir/tests/generic_trit_const_tests.rs`,
  `crates/volt-syntax/tests/generic_arg_tests.rs`,
  `crates/volt-driver/tests/generic_trit_sim_tests.rs` (Verilator'da S'li ve
  t'li biçimlerin eşitliği), `crates/volt-difftest/tests/generic_trit_form_tests.rs`,
  `tests/real_bugs/468_generic_trit_const.volt`,
  `tests/real_bugs/471_generic_trit_minus_one.volt`. Gölgenin girdisi
  `tests/ui/pass/167_trit_recognition_shapes.volt` `Scaled<-1>`'i ve S'li
  biçimleri alır. `trit_index_tests`'in
  `a_const_generic_trit_index_is_a_literal_and_is_accepted` testi
  `a_const_generic_trit_index_is_e2003` oldu (karar: `x[S]` E2003);
  `cross_file_visibility_tests`'in generic argüman durumu adlı sabiti kabul
  eder (sıradaki tanı özel şablonun `E1004`'ü), görünmeyen sabit için
  `E2008` durumu eklendi.

### Geliştirici notu — indeksin tipi tek fonksiyonda denetlenir (#475, ADR-0147, 2026-11-28)

- `crates/volt-hir/src/typeck/select.rs` `reject_trit_index`'in adı
  `reject_index_type` oldu ve işaretli tamsayıyı da reddeder; Trit kuralı
  (ADR-0146) ve iletisi değişmez. Yardımın genişliği `address_width`'ten:
  tabanın konum sayısını işaretsiz tutan en dar genişlik, en az 1. Adresi
  olmayan tabanda (hata ya da seçilemeyen tip) ret yoktur, tabanın kendi
  tanısı çıkar.
- Fark testi: ret tablosu (`reject::UNDEFINED`) `iN: x[a]`,
  `iN: x[a +: W]` ve `iN: x[a -: W]` satırlarını alır (E2003); modelin
  `Unspecified("signed index")` ve `Unspecified("signed part-select
  start")` okuması E2003 olur. Ret kipi (tohum 458, satır başına 8)
  main'in ikilisiyle 24 işaretli indeks örneğini kabul eder (`diffs=24`),
  bu dalınkiyle `diffs=0`.
- Testler: `crates/volt-hir/tests/signed_index_tests.rs`,
  `tests/ui/fail/332`–`344`, `tests/real_bugs/475_signed_index.volt`,
  `crates/volt-driver/tests/signed_index_sim_tests.rs` (yardımın kodu
  Verilator'da). `trit_index_tests`'in `other_index_types_are_unchanged`
  testinden `i3` satırı çıktı: `iN` indeks artık bu kuralla E2003'tür.
  `part_select_wide_start_tests`'in (#282) işaretli 127 ve 128 bitlik
  başlangıçları aynı genişlikte `bits<N>` seçimine döndü (değerler
  aynı); işaretli biçimin E2003'ü `a_signed_wide_start_is_e2003`'te.

## [0.1.6] - 2026-11-28

### Behavior changes

- **Davranış değişikliği.** Bir `Trit` indeks olamaz: tipi `Trit` tutan
  bir indeks artık `error[E2003]: an index must not be a Trit, found
  'Trit'` verir, yardımı Trit'i açıkça işaretsiz bir indekse çevirmeyi
  gösterir (#465; sessiz yanlış düzeltmesi, ADR-0100; ADR-0003,
  ADR-0142, ADR-0146). 0.1.5 `x[t]`'yi (t : `Trit`) tanısız derliyordu ve
  indeks Trit'in iki bitlik kodunu (-1 = `11`) işaretsiz okuyordu: t = -1
  için `x[t]` `x[3]`'ü, const dizide `TABLE[t]` `TABLE[3]`'ü okuyor,
  `x[t +: 2]` `x[4:3]`'ü seçiyor, `wa[t] <= d` `wa[3]`'e yazıyordu
  (main'de `volt test` ile Verilator'da ölçüldü). Aynı ret her indeks
  yolunda geçerlidir: bit seçimi, dizi elemanı (port, const, register),
  aralık seçiminin sınırı (`const K : Trit`), parça seçiminin başlangıcı
  (`x[t +: W]`, `x[t -: W]`), atamanın sol tarafı (`on` ve `comb`), fn
  gövdesi, kontrat; indeks `-t`, Trit çarpımı, dalları Trit olan `if`,
  Trit dizisinin elemanı ya da Trit dizisinin kendisi
  (`found '[Trit; 2]'`) olduğunda da. Kural değere değil tipe bakar.
  Kimi etkiler: indeksi `Trit` olan tasarımlar. Ne yapmalı: Trit'i
  istediğiniz işaretsiz indekse açıkça çevirin, örneğin
  `x[(t as i3 + 1) as u3]` t = -1, 0 ve +1 için x[0], x[1] ve x[2]'yi
  okur; indeksi tabanın adres genişliğinde yazın (`[u8; 4]` için
  `as u2`). Öteki indeks tipleri (uN, iN, `bits<N>`, `bool`, enum, literal)
  değişmez. Generic `const S : Trit` parametresiyle indeks (`x[S]`)
  kabul edilmeye devam eder: ayrıştırıcı onu literale çevirir ve değeri
  doğrudur (#468). Ölçüm: main (4608a47d) ile bu dalın ikilileri
  gölgenin girdisinde (`examples/` dahil 500 dosya) ve `tests/ui/fail`'de
  `volt build --single-file --emit=sva,sdc` ve `volt check` ile
  çalıştırıldı: 819 dosyanın 805'inde çıkış kodları, üretilen dosyalar
  ve tanı kodları aynıdır, 14 fark yeni dosyaların yeni E2003'leridir;
  kitabın 31 `volt` bloğu derlenir.

### Geliştirici notu — Trit indeksi tip denetiminde tek yerde reddedilir (#465, ADR-0146, 2026-11-28)

- Kural `crates/volt-hir/src/typeck/select.rs` `reject_trit_index`'te;
  `index_result`, `range_result` ve `part_select_result` onu çağırır, küme
  `synth.rs` `holds_trit`'ten (ADR-0142 ile ortak). Aralık sınırları
  artık ifadede ve sol tarafta sentezlenir.
- Fark testi: ret tablosu (`reject::UNDEFINED`) `Trit: x[a]`,
  `Trit: x[a +: W]` ve `Trit: x[a -: W]` satırlarını alır (E2003); model
  Trit indeksini ve parça başlangıcını E2003 sayar. Ret kipi main'in
  ikilisiyle 24 örneği kabul eder, bu dalınkiyle `diffs=0`.
- Testler: `crates/volt-hir/tests/trit_index_tests.rs`,
  `tests/ui/fail/319`–`331`, `tests/real_bugs/465_trit_index.volt`;
  `crates/volt-driver/tests/trit_index_sim_tests.rs` yardımın kodunu
  `volt check` çıktısından alır ve Verilator'da sınar.

## [0.1.5] - 2026-11-27

### Behavior changes

- **Davranış değişikliği.** Trit aritmetiğini tipsiz `let`'te tutan
  tasarımların teli artık tip denetiminin verdiği genişliktedir (#463;
  sessiz yanlış düzeltmesi, ADR-0100; ADR-0145). `let s = t * x`
  (t : `Trit`, x : `iN`) `iN`, `let p = t * u` ve `let n = -t` `Trit`
  (2 bit), modül `let`'inde ve `on`/`comb` bloğunun yerelinde. Önce
  üretici Trit'i iki bitlik bir tamsayı sayıyordu: `let s = t * x * u`
  (x : i14) `wire signed [3:0]` bildiriliyor ve değer dört bite
  kesiliyordu; `let n = -t` 3 bitlik teldi ve `n`'yi Trit koduyla
  karşılaştıran SV Verilator'da WIDTH uyarısı veriyor, `volt test`
  duruyordu. Kimi etkiler: Trit çarpımını ya da `-t`'yi tipsiz bir
  `let`'te tutan tasarımlar. Ne yapmalı: yükseltin; değer artık spec'in
  söylediğidir (type-inference.md §3.3, §3.4).
- **Davranış değişikliği.** Trit çarpımının eksisi (`-(t * x)`, x :
  `iN`) bir bit genişler, `i(N+1)`'dir (#463; sessiz yanlış düzeltmesi,
  ADR-0145). Önce `N` bitte alınıyordu: `(-(t * y))[17:1]` (y : i17)
  t = +1, y = 1 için 0x1FFFF yerine 0x0FFFF veriyordu; tipsiz `let`'te ve
  bit ya da aralık seçiminde değer değişir. `on`/`comb` bloğunun yereli
  olan bir Trit (`let t : Trit = ...` ya da Trit değerli tipsiz yerel)
  artık Trit sayılır: onunla yapılan çarpım seçici olarak üretilir ve
  aynı genişlik kuralını alır (önce `let s = -(t * x)` 8 bitte kalıyordu).
  Kimi etkiler: Trit çarpımının eksisini alan tasarımlar. Ne yapmalı:
  yükseltin.
- **Davranış değişikliği.** Trit çarpımının ya da `-t`'nin literalle
  karşılaştırması (`t * x == 1`, `-t * u < 0`, literal çarpanlı
  `-(t * 1 * u) * -(1 * v * w) == 1`) artık derlenir; önce geçerli tasarım
  `error[E2005]: cannot determine the width of the literal` alıyordu
  (#463, ADR-0145). Literal çarpanı Trit'in tipini alır: `t * 1` Trit'tir. Literal karşı yanın tipinde
  boyutlanır. Tip denetimi bir Trit işlemine genişlik vermezse üretici
  tahmin etmez, E2005 verir ("cannot determine the width of this Trit
  operation"); sürücünün yolunda bu olmaz.
- **Davranış değişikliği.** Trit × iN çarpımı bir işlemin işleneniyken
  (`as`, `+` ve `-` işleneni, bit işlemi, karşılaştırma, seçim) `iN`
  içinde ikiye tümleyenle sarar: t = -1, x = iN::MIN için sonuç
  iN::MIN'dir (#463; sessiz yanlış düzeltmesi, ADR-0100; ADR-0145 Karar
  8). Önce üretilen SV iki yanı aynı genişlikte olan çarpımı (Trit ile
  `i2`) işlemin bağlamında hesaplıyordu ve +2^(N-1) veriyordu: t = -1,
  x : i2 = -2 için `(t * x) as i12` ve `if s { t * x } else { 0 }` (hedef
  i12) +2 verirdi, şimdi -2'dir (0xFFE); `x * t & -1`, `z - (t * u) * x`
  ve `((t * x | 1) as i55)[41:7]` de değişir. En üstte geniş bir hedefe yazılan çarpım
  değişmez: `let acc : i16 = t * w` hedefe itilir ve hedef genişliğinde
  hesaplanır (ADR-0041, ADR-0062 Karar 2); t = -1, w : i8 = -128 için
  +128. Kimi etkiler: Trit -1 ile iN::MIN'in çarpımını bir işlemin
  işleneni olarak kullanan tasarımlar. Ne yapmalı: yükseltin; değer artık
  kuralın söylediğidir. Matematiksel sonucu isteyen tasarım iN yanını önce
  genişletir: `t * (x as i(N+1))`. `(t * x) as i(N+1)` sarmış değeri
  verir. Örnek: x : i8 = -128, t = -1 için `t * (x as i9)` → +128,
  `(t * x) as i9` → -128.

### Geliştirici notu — Trit aritmetiğinin genişliği tip denetiminden (#463, ADR-0145, 2026-11-27)

- `volt-sv-emit` `let_width.rs`: `int_range` `-t`'nin, Trit'li çarpımın
  ve `t ± u`'nun aralığını hesaplamaz, ADR-0141'in `CheckedTypes`
  tablosundan okur; `binary_range`'in Trit kolu kalktı. fn açılımının
  kopyaları gövdedeki özgün düğüme bağlanır (`InlineNotes::origins`).
- `volt_sv_emit::validate_unit` dördüncü parametre olarak tabloyu alır;
  LSP onu `volt check` gibi verir. Tablosuz `emit`/`emit_full` Trit
  aritmetiğinde E2005 verir; testler `tests/typed`'ın yolunu izler.
- Fark testi: `VOLT_DIFFTEST_TRIT_ARITH` kaldırıldı, `-t` ve Trit çarpımı
  her koşuda üretilir. `regress.rs` #463'ün iki sessiz yanlışını ve A15
  köşesinin örneklerini elle hesaplanmış değerlerle sabitler; bir
  regresyon örneği w biçiminin hedefini sabitleyebilir
  (`Regression::pin_wide`). A15'in açıklaması kuralı söyler (ADR-0145
  Karar 8); etiket raporda kalır.
- `volt-sv-emit`: Trit × iN çarpımı `width_dependent`'te bağlama bağlıdır
  ve ADR-0106 §6'nın yoluyla kendi genişliğinde yalıtılır; doğal
  genişliği tablodaki iN yanından okunur (`trit_product_int_side`). fn
  açılımında parametre ve `let` adının yerine geçen kopya gövdedeki adın
  değerini okur (`clone_of_name`).
- `tests/ui/pass/167_trit_recognition_shapes.volt`: gölgenin girdisi;
  Trit struct alanında, dizi elemanında, fn parametresinde, generic
  const'ta, `comb` ve `on` yerelinde.
- `tests/real_bugs/463_trit_product_width.volt`: genişlik gölgesinin ve
  real-bug testinin girdisi; main'de ikisi de kırmızıydı.

### Geliştirici notu — Fark testi kapsamını sayar, Trit üretir, tanımsız işlemlerin reddini bekler (#458, #463, ADR-0144, 2026-11-27)

- Fark testinin raporu üretilen tipleri, işlemleri, literal yazımlarını
  ve biçimleri sayar; dilin ifade düzeyindeki listesi
  (`crates/volt-difftest/src/coverage.rs`, `LANGUAGE`) hiç üretilmeyenleri
  gösterir. `coverage_tests` CI tohumuyla Verilator'suz koşar ve bir tür
  sıfıra düşünce kırmızıdır.
- Üreteç ve referans model `Trit`'i taşır: Trit portları ve literalleri,
  `t ± u` (i3), `t as iN` ve karşılaştırma, bütün biçimlerde; `-t` ve
  Trit çarpımı (`t * u`, `t * x`) #463'ün düzeltmesine kadar yalnız
  `VOLT_DIFFTEST_TRIT_ARITH=1` ile (kapı ADR-0145'le kalktı).
  Yeni varsayım etiketleri A15 (Trit çarpımının taşması) ve A16 (Trit
  sıralaması).
- Beklenen ret ölçütü (`crates/volt-difftest/src/reject.rs`): her tipin
  tanımsız işlemleri tek tablodan üretilir ve tam beklenen kodla
  reddedilmelidir; `difftest_reject_tests` her işte koşar. Eski bir
  ikiliyle: `cargo run -p volt-difftest --example volt-difftest-reject --
  --volt <yol>` (v0.1.3 `~t`'yi kabul eder, #434).
- Fark testi #463'ü buldu: SV üreticisi `-t`'ye ve Trit çarpımına yanlış
  genişlik aralığı veriyordu (önceden var olan hata, v0.1.3'te de):
  literalle karşılaştırmada E2005, tipsiz `let`'te ve `-(t * x)`'te kesilen
  değer (sessiz yanlış), WIDTH uyarıları. Fark testi `-t`'yi ve Trit
  çarpımını #463 kapanana kadar yalnız `VOLT_DIFFTEST_TRIT_ARITH=1` ile
  üretiyordu; kapı ADR-0145'le kalktı, ikisi her koşuda üretilir (#463'ün
  notu). İki sessiz yanlışın yeniden üretimi
  (`tests/real_bugs/463_trit_product_width.volt`) #463'ü düzelten PR'da
  genişlik gölgesinin girdisine girdi: gölge ve real-bug testi main'de
  kırmızıydı, düzeltmeyle yeşile döndü.

### Geliştirici notu — Fuzz başarısızlıkta kapalı kalır; gece derlemi küçülür, PR tohumlardan fuzz eder (#305, ADR-0143, 2026-11-26)

- libFuzzer'ın `-max_total_time`'ı derlemin yeniden oynatmasını da sayar.
  Önceden gece işi 1800 s'nin 1530'unu yeniden oynatmaya harcıyor, 370 s
  fuzz ediyordu (koşu 45739110046); PR'daki "Fuzz (60 s)" 924 s yeniden
  oynatıp 0 s fuzz ediyordu (koşu 45873059789). İkisi de yeşildi.
- Yeni `scripts/ci/fuzz_health.py` libFuzzer çıktısını zaman damgalı bir
  loga yazar ve iki işte "Fuzz health (fail closed)" adımında okur:
  `INITED` ya da `Done` yoksa ya da gerçek fuzz süresi (`INITED` → `Done`)
  bütçenin yarısından azsa iş kırmızıdır. Her koşunun özetinde derlem
  boyutu, yeniden oynatma süresi, gerçek fuzz süresi, exec/s ve slow-unit
  sayısı vardır.
- Gece işi geri yüklenen derlemi 4 KB'a keser ve `-merge=1` ile
  küçültür (115 692 dosyanın ~14 000'i kapsam ekler); birleşmiş derlem,
  kapsamı (cov/ft) aynı ikiliyle korunduysa kaydedilir.
- PR işi ("Fuzz (120 s, seeds)") gece derlemini okumaz; `tests/ui/` ve
  `tests/fuzz_regressions/`'tan 120 s fuzz eder.
- İki işte `-timeout=10` (önceden 1200 s) ve `-report_slow_units=2`;
  `fuzz/artifacts` (slow-unit, crash, timeout) koşu yeşil olsa da
  artifact olarak yüklenir (gece 30, PR 14 gün).

## [0.1.4] - 2026-11-26

### Behavior changes

- **Davranış değişikliği.** `~` bir `Trit` üzerinde tanımlı değildir:
  `~t` artık `error[E2003]: operator '~' is not defined for 'Trit'`
  verir, yardımı `-t`'yi gösterir (#434; sessiz yanlış düzeltmesi,
  ADR-0100; ADR-0003, ADR-0139, ADR-0142). Önce `~t` `Trit` tipliydi ve
  tanısız derleniyordu, ama `~` değeri değil iki bitlik kodu (+1 = `01`,
  0 = `00`, -1 = `11`) tersliyordu: t = +1 için `10` kodunu, yani
  `Trit`'in değer kümesinin dışındaki -2'yi; t = 0 için -1'i; t = -1
  için 0'ı veriyordu (main'de `volt test` ile Verilator'da ölçüldü).
  Aynı ret `~`'nin Trit'e ulaştığı her yolda geçerlidir: port, register,
  struct alanı, Trit dizisinin elemanı ve dizinin kendisi
  (`operator '~' is not defined for '[Trit; 2]'`), fn gövdesi, bağlamdan
  `Trit` tipini alan literal (`y = ~1`, `-(~1)`, `t * ~1`, `reg r : Trit
  = ~0`), `const C : Trit = ~1` ve generic `const S : Trit`
  parametresinin `~S`'i. `~0`'ın kodu (`11`, -1) bir Trit değeri olsa da
  reddedilir: kural değere değil tipe bakar. Kimi etkiler: bir `Trit`'i
  (ya da `Trit` dizisini) `~` ile çeviren tasarımlar, örneğin üçlü bir
  ağırlığı `~w` ile olumsuzlayan bir MAC. Ne yapmalı: `~t` yerine `-t`
  yazın (-(+1) = -1, -0 = 0, -(-1) = +1; `-Trit` `Trit`'tir); bir `Trit`
  dizisini eleman eleman çevirin: `a : [Trit; 2]` için
  `for i in 0..2 { y[i] = -a[i] }` (yardım dizinin gerçek uzunluğunu yazar).
  `&`, `|`, `^`, `<<`, `>>` ve bit seçme `Trit`'te önceden de E2003'tü;
  değişmez. Ölçüm: main (ad6b0d4d) ile bu dalın ikilileri gölgenin
  girdisinde (`examples/` dahil 497 dosya) `volt build --single-file
  --emit=sva,sdc` ile çalıştırıldı: çıkış kodları ve üretilen 688 dosya
  yeni `tests/real_bugs/434_trit_bit_not.volt` dışında aynıdır; kitabın
  31 `volt` bloğu derlenir.

- **Davranış değişikliği.** `prev(x)`'in değeri `x`'in işaretini taşır
  (#413; sessiz yanlış düzeltmesi, ADR-0100; ADR-0040: `prev(x: T) -> T`;
  ADR-0141). Önce `volt test` ve `volt verify` her `prev()` yardımcı
  register'ını işaretsiz bildiriyordu (`logic [7:0] past_sa_1;`): `i8`
  bir `sa` için `prev(sa) < sb` -1'i 255 olarak karşılaştırıyor,
  `prev(sa) as i16` sıfırla genişletiyordu; işaretli struct alanında
  (`prev(p.y)`, `prev(p).y`) ve `Trit`'te (`prev(t) < t`) de aynısı
  oluyordu. Kontrat tanısız olarak başka bir değeri sınıyor, gerçek bir
  ihlali kaçırabiliyor ya da sahte ihlal verebiliyordu. Sonra:
  `logic signed [7:0] past_sa_1;`, `prev(sa) < sb` işaretli karşılaştırılır.
  Kimi etkiler: kontratında işaretli bir değerin (`iN`, işaretli struct
  alanı, `Trit`, işaretli aritmetik) `prev()`'ini sıralı karşılaştırma
  (`<`, `<=`, `>`, `>=`), genişletme ya da aritmetikle kullanan tasarımlar.
  Eşitlik (`==`, `!=`) aynı sonucu verir: `examples/hybrid_accel` ve
  `examples/systolic/pe_array.volt`'ün `prev(act) == act_out` ve
  `prev(a_in) == a_out` kontratlarında yalnız bildirim değişir. Ne
  yapmalı: önce geçen bir kontrat şimdi ihlal verebilir, önce ihlal veren
  geçebilir; sonuç kontratın Volt'taki anlamıdır, tasarımı ve kontratı
  buna göre gözden geçirin. Sınırlamalar sayfasının önerdiği elle tutulan
  register (`reg p : i8 = 0`, `on clk { p <= sa }`) artık gerekmez.
  `--emit=sva` çıktısında işaret değişmez (`$past` argümanın tipini
  korur).

- **Davranış değişikliği.** `prev(x)`'in değeri `x`'in doğal
  genişliğindedir (#413; sessiz yanlış düzeltmesi, ADR-0100; ADR-0025;
  ADR-0141). Önce bir aritmetik `x`'in yardımcı register'ı ve
  karşılaştırması işlem genişliğindeydi: `u8` `a`, `b` için `prev(a + b)`
  8 bitti, `prev(a + b) != 300` 300'ü `8'h2C` (44) yazıp 44 ile
  karşılaştırıyordu; `--emit=sva` `$past(a + b) != 8'h2C` yazıyordu
  (`$past`'in argümanı öz-belirlenimlidir, toplam 8 bitte hesaplanıyordu).
  Sonra: `volt test` ve `volt verify`'da `logic [8:0] past_e1_1;`,
  `past_e1_1 <= 9'(a) + 9'(b);`, `past_e1_1 != 9'd300`; `--emit=sva`'da
  `$past(9'(a) + 9'(b)) != 9'd300`. Genişlik tip denetiminden gelir; tip
  denetimi argümana genişlik vermiyorsa (boyutsuz literal, `prev(5)`)
  register bir bit sayılmaz, `volt test` ve `volt verify`
  `error[E2005]: cannot determine the width of the prev() argument` verir
  (aynı girdi önce de E2005 alıyordu, literalin kendisi için). Kimi
  etkiler: kontratında `prev()`'in argümanı taşabilen bir işlem (`+`,
  `-`, `*`) olan tasarımlar. Ne yapmalı: değer artık taşma bitini taşır;
  işlem genişliğinde karşılaştırma isteyen kontrat bunu dönüşümle yazar
  (`prev((a + b) as u8)`, W2010 daraltma uyarısıyla). Sınırlamalar
  sayfasının önerdiği `reg p : u9` geçici çözümü artık gerekmez.

  İki maddenin ortak ölçümü: main (dccaeda4) ile bu dalın ikilileri
  gölgenin girdisinde (482 dosya) `volt build --single-file
  --emit=sva,sdc,xdc,rust,c,regmap` ile çalıştırıldı: çıkış kodları,
  stdout, stderr (çıktı yolu ve süre dışında) ve üretilen 980 dosya,
  #413'ün iki yeni girdisinin üç `.sva` dosyası dışında aynıdır. Üretici
  bütün girdi birimlerinde (371 birim ve kitap blokları) dört kipte
  (yalnız RTL, `--emit=sva`, `volt test`, `volt verify`) çalıştırıldı:
  tanılar aynıdır; fark, yeni girdiler dışında, yedi örnek dosyasının
  dokuz yardımcı register bildirimindedir (`logic [7:0]` →
  `logic signed [7:0]`). Son hanede çıkar.

### Diagnostics

- `prev()`'in argümanının genişliği belirlenemezse (`volt test`,
  `volt verify`) E2005 artık argümanı gösterir ve `prev()`'i adlandırır:
  `cannot determine the width of the prev() argument`; öneri değere
  genişliği olan bir tip vermeyi söyler (`prev(x as u8)`) (#413).

### Düzeltildi — Kardeş `for` döngülerinin açılımı karesel süre alıyordu (#446, 2026-11-26)

- Aynı modülde `let` açan bir `for`dan sonra gelen her modül düzeyi `for`
  açılımı, yinelemesi başına önceki döngülerin açtığı bütün adları
  kopyalıyordu: n `let` açan döngüden sonraki n yinelemeli döngü n²
  kapsam girdisi kopyalıyordu. 4 KB'tan küçük girdilerin ayrıştırılması
  saniyeler sürüyordu: gece fuzz koşusunun (45739110046) üç yavaş girdisi
  (25, 31 ve 35 s, fuzz derlemesinde) release derlemede `volt check` ile
  8-11 s sürüyordu, şimdi 0,3 s'nin altında. `volt build` ve dil sunucusu
  aynı ayrıştırıcıyı kullanır. Kapsam zinciri artık kapsamları paylaşır
  ve yalnız yazılan kapsamı kopyalar; tanılar ve üretilen dosyalar
  değişmez. Gece derleminin (115 764 dosya) release ayrıştırıcıyla
  taramasında 1 saniyeyi aşan girdi 23'ten 0'a, toplam ayrıştırma süresi
  143 s'den 68 s'ye indi. 23 girdi ve küçültülmüş biçimi
  `tests/fuzz_regressions/slow_for_scope_clone_*` altındadır.

### Geliştirici notu — Üretici `prev()`'in genişliğini ve işaretini tip denetiminden okur (#413, ADR-0141, 2026-11-26)

- `volt_ast::checked::CheckedTypes`: tip denetiminin kök AST'nin her
  ifadesine verdiği genişlik ve işaret; tek doldurucu
  `TypeckResult::checked_types` (genişlik `TypeArena::bit_width`, işaret
  yeni `TypeArena::is_signed`, struct alanları `TypeArena::struct_fields`).
  Sürücü tabloyu `volt_sv_emit::emit_unit`'e verir; üretici `volt-hir`'e
  bağlanmaz. Struct indirgemesinin yeni yaprak `prev()` düğümleri
  kökenlerini `StructNotes::prev_leaves`'e yazar.
- Genişlik gölgesi `prev()` yardımcı register'larını ve karşılaştırmanın
  `prev()`'e verdiği genişliği de kapsar (`volt test` ve `volt verify`
  kipleri, `prev_helper_registers_have_the_type_checkers_width_and_sign`):
  aynı girdide eski karar mantığıyla (yardımcı `width_of(x)`'ten,
  işaretsiz) (a) 106 karşılaştırma (70 ayrı bulgu: 42'si yalnız işaret,
  28'i genişlik), (b) 0; bu dalda (a) 0, (b) 0, kökeni yazılmamış kopya
  düğüm 0.
- `volt-sv-emit`'in testleri sürücünün yolunu izler (`tests/typed`,
  `volt-hir` yalnız dev-dependency).

## [0.1.3] - 2026-11-25

### Behavior changes

- **Davranış değişikliği.** Bir `domain` bildiriminde aynı alan
  anahtarının ikinci yazımı E1003'tür (#420; sessiz yanlış düzeltmesi,
  ADR-0100; ADR-0140). Önce `reset = none` ardından `reset = sync
  active_high` yazılan domain tanısız derleniyordu: SV ve reset alanı
  denetimleri son alanı alıp reset senkronizörünü (`rst_sync_clk_stage0/1`)
  üretiyor, kısıt modeli alanı reset'siz sayıyor, XDC o zincirin `set_property
  ASYNC_REG TRUE` satırını, SDC de `# rst_sync_clk` yorumunu yazmıyordu.
  Sonra: `error[E1003]: field 'reset' is written twice in domain 'Sys'`;
  ikincil etiket ilk alanı gösterir, `= help:` iki satırdan birinin
  silinmesini söyler; çıkış kodu 1, dosya yazılmaz. Kural ayrıştırıcının
  tanıdığı her anahtar için geçerlidir (`clock`, `frequency`, `reset`,
  `reset_cycles`, `reset_sequence`, `trust_level`), aynı değerin
  yinelenmesi de E1003'tür; bilinmeyen anahtar (W0020) sayılmaz. Bildirimi
  okuyan her geçit alanları tek ortak okuyucudan alır. Gölgenin girdisinde
  başka çıktı değişmez: 493 dosya ve 25 kitap bloğunda, #420'nin
  `tests/real_bugs` örneği dışında, çıkış kodu, tanılar ve çıktılar
  (`--emit` ile 1016 dosya) main'dekiyle aynıdır. Son hanede (v0.1.3)
  çıkar.

- **Davranış değişikliği.** Bir tipin bit genişliği tek fonksiyondan
  gelir; `Trit` her yerde 2 bittir (#419; sessiz yanlış düzeltmesi,
  ADR-0100). `ShiftRegister<Trit, N>`'in `taps`'ı artık `bits<2N>`'dir
  (ADR-0029: `bits<LEN * width(T)>`). Önce tip denetimi `Trit`'i bir bit
  sayıyordu: `taps` `bits<N>` oluyor, `bits<4>` porta atama `volt check`'te
  temiz geçiyor, `volt build` `assign window = 4'(sr_taps);` yazıp dört
  aşamanın ikisini atıyordu; doğru `bits<8>` port E2001 alıyordu. Sonra:
  `bits<4>` port `error[E2001]: bit width mismatch: a bits<8> value cannot
  be assigned to a bits<4> target`, `bits<8>` port temiz. Yeni W3003
  uyarıları: genişliği 1'den büyük her `sync()` verisi W3003 alır
  (domain-inference.md); önce `Trit` (2 bit) ve dizi (`[bool; 4]`, 4 bit)
  almıyordu, şimdi alır (`two-flop synchronization does not guarantee
  bit coherence for 2-bit signals`). `taps`'ın genişliği sınırı (65535)
  aşarsa E2025: önce çarpım 16 bite kesiliyordu,
  `ShiftRegister<bits<2000>, 64>`'ün 128000 bitlik `taps`'ı `bits<62464>`
  sayılıyor ve o porta atama temiz geçiyordu; şimdi `error[E2025]:
  ShiftRegister<bits<2000>, 64>: 'taps' would be 128000 bits wide (64
  stages × 2000 bits), above the width limit 65535`. RAM ailesinin
  `Trit` öğeli E2009 önerisi `Ram<u1, ...>` yerine `Ram<u2, ...>` der.
  Tek elemanlı `[bool; 1]` tek bittir: alan geçişindeki E3001 artık
  `bool`'unki gibi `sync(a, clk)` önerisini taşır. Gölgenin girdisinde başka çıktı değişmez: main'deki 489 dosya
  ve 25 kitap bloğunda (`--emit` ile 1107 dosya) çıkış kodu, tanılar ve
  çıktılar aynıdır. Son hanede (v0.1.3) çıkar.

- **Davranış değişikliği.** Volt'un yazdığı her dosya çıktı kökünün
  altında kalır; kökün altındaki yolda ya da hedefte bir sembolik
  bağlantı varsa yazım reddedilir (#221; güvenlik düzeltmesi,
  ADR-0138). Önce: klonlanan bir depoda `build/rtl/Top.sv` depo dışındaki
  bir dosyaya bağlantıyken `volt build` o dosyanın üzerine yazıyordu;
  `build` dizininin kendisi bağlantıysa bütün çıktılar onu izliyordu.
  Sonra: `error: cannot write 'build/rtl/Top.sv'`, `= reason:` satırı
  bağlantıyı adlandırır, `= help:` bağlantıyı kaldırmayı ya da
  `--target-dir` ile başka bir dizin seçmeyi önerir; çıkış kodu 3, hiçbir
  dosya yazılmaz. Daha önce yazılan, şimdi reddedilen yollar: kökün
  altında bağlantı olan bir parçadan geçen ya da kendisi bağlantı olan
  her hedef; `build`, `run`, `test`, `verify` için kök çalışma dizinidir
  (`build/` dahil denetlenir), `--target-dir` verilmişse o dizindir;
  `volt new`'de proje dizini, `volt init`'te çalışma dizini (orada
  bekleyen, hedefi olmayan bir bağlantı da reddedilir), `volt run --vcd`'de
  VCD'nin dizini. Kökün kendisi ve üstü denetlenmez: bağlantı olan bir
  ana dizin ya da açıkça verilen bir `--target-dir` bağlantısı eskisi
  gibi çalışır. Windows'ta junction da bağlantı sayılır: Rust'ın standart
  kütüphanesinin tanımıyla (`FileType::is_symlink`) yazımı başka bir yola
  yönlendiren (name surrogate) reparse point; OneDrive yer tutucusu,
  sıkıştırma ya da tekilleştirme gibi yazımı yerinde bırakan reparse
  point'ler bağlantı değildir, yazım eskisi gibi yapılır (#427). Bağlantı taşıyan bir Verilator obj dizini silinip baştan
  kurulur; `build/formal` altında bağlantı varsa `volt verify` reddeder.
  Bağlantısız yollarda üretilen dosyalar bayt bayt aynıdır (gölgenin 489
  girdi dosyasında `build`, `test` ve `verify` çıktıları main ile
  karşılaştırıldı); yeni tanı kodu ya da seçenek yok.

- **Davranış değişikliği.** Tip genişliğinin üst sınırı tek bir sabittir,
  65535 (#418; sessiz yanlış düzeltmesi, ADR-0100): `bits<65536>`,
  `uint<65536>` ve `sint<65536>` artık E2025 ile reddedilir. Önce E2025
  `1..=65536`'yı kabul ediyor, tip denetimi ise 65535'in üstünü tanısız
  hata tipine çeviriyordu: `in x : bits<65536>`, `out y : bits<8>` ve
  `y = x` ile `volt check` 0 hata veriyor, `volt build` `assign y =
  8'(x);` yazıp üstteki 65528 biti atıyordu. Sonra: `error[E2025]:
  invalid width: 65536`, yardım satırı `width must be in the range
  1..=65535`; SV yazılmaz. 65536'ya çıkan sabit ifade (`256 * 256`) ve
  generic argüman (`G<65536>`) da E2025 alır. Tip takma adının hedefi
  (`type Wide = bits<65536>`), blok içi `let` ve fonksiyon imzası
  sınırı aşınca önce sessizdi, şimdi E2025 alır; aynı konumlarda
  `bits<0>` önce yanıltıcı E2005 ("cannot be determined at compile
  time") alıyordu, şimdi E2025 alır. 65535 ve altındaki genişlikler
  değişmez: gölgenin 488 girdi dosyasında üretilen çıktı aynıdır. Son
  hanede (v0.1.3) çıkar.

- **Davranış değişikliği.** Tip takma adıyla yazılan saat ve reset
  portları (`type Clk = clock`, `type Rst = reset(async, active_low)` ve
  `type Clk = ClkBase` gibi zincirler) artık her denetimde doğrudan
  yazılanlarla aynı davranır (#234; sessiz yanlış düzeltmesi, ADR-0070
  §6). Önce: iki asenkron alanın saatleri `in fast_clk : Clk @Fast` ve
  `in slow_clk : Clk @Slow` iken `volt check` sessizdi; `clock` yazılınca
  `error[E3003]: asynchronous reset 'rst_n' is shared by 2 clock domains
  without synchronization` veriyordu. `volt build --emit=sdc` takma adlı
  saat için kısıt dosyası yazmıyor, `Note: no module with a clock port in
  the unit; --emit=sdc produced nothing` deyip 0 ile çıkıyordu. Sonra:
  iki biçim de E3003 alır, `.sdc` `create_clock` ile yazılır. Daha önce
  kabul edilen bir tasarım şimdi E3003, W3009, W3010, W3011 (reset alanı,
  ADR-0065) ya da E8503 (testte saat portu sürmek) alabilir;
  `--emit=sdc` takma adlı saatin ve ham reset portunun kısıtlarını
  (`create_clock`, senkronizörler, `set_false_path -from [get_ports
  rst_n]`) yazar, `--emit=sva` otomatik FSM ve `@mmio` kontratlarını
  üretir. Daha önce reddedilen ya da uyarı alan tasarımlar artık kabul
  edilir: `@mmio` modülünde E1003, pipeline'da E5011, `@timing`'de E0017,
  `@strict_timing`'de `sync(x, clk)` üzerinde E5010, takma adlı ham reset
  portunda W1001, E2003 ve E3010. E0019'un önerisi `on <clock>` yerine
  saat portunun adını yazar; LSP'nin `on ` tamamlaması takma adlı saati
  önerir. Sınıf tek yerden okunur: tip denetiminden sonra koşan geçitler
  tip denetiminin çözdüğü tipten (`volt_hir::port_class`), tip
  denetiminden önce ya da onsuz koşanlar takma ad zincirinden
  (`volt_ast::alias::signal_class`). Gölgenin 487 girdi dosyasında üç
  dosyanın çıktısı değişir: saati takma adla yazılmış
  `tests/ui/pass/92_type_alias_signal_types.volt`,
  `149_handshake_clock_alias.volt` ve
  `tests/fixtures/parity/q03_alias_chain_ok.volt` artık `--emit=sdc` ile
  `.sdc` (ve W0022) alır, `clock` yazılmış biçimleriyle aynı. Takma ad
  pipeline'dan ya da modülden sonra bildirilirse ayrıştırma sırasında
  koşan iki geçit (pipeline saati, E0019 önerisi) onu görmez (#415). Son
  hanede (v0.1.3) çıkar.

- **Davranış değişikliği.** `match` ifadesi artık `if` ifadesiyle aynı
  genişlikte üretilir (#215; sessiz yanlış düzeltmesi, type-inference.md
  §3.9). 0.1.2'de `a`, `b` `u8` iken `let m = match c { true => a + b,
  _ => a - b }` SV'de `logic [7:0] m` oluyordu ve 200 + 100 = 44
  veriyordu; doğrusu 9 bit ve 300'dür. Aynı hata match'in sınananında da
  vardı: `match a + b { 44 => …, 300 => … }` 8 bitlik bir `case`'e
  iniyor, `300` `44`'ün etiketine düşüyordu (Verilator CASEOVERLAP);
  karşılaştırmanın işleneni (`(match …) == 44`) ve indeks konumu
  (`p[(match …) +: 1]`) taşma bitini kaybediyordu. Kolları yalnız
  literal olan tipsiz `let` (`let l = match c { true => 5, _ => 6 }`)
  `if` biçimi gibi `i32` olur; önceden E2005 ile reddediliyordu. Üretici
  iki ifadenin kollarını tek yerden okur (`value_arms`). Gölgenin 487
  girdi dosyasında değişen tek çıktı #215'in kendi örneğidir. `prev()`'in
  genişliği ayrı izlenir (#413). Son hanede (v0.1.3) çıkar.

- **Davranış değişikliği.** Struct değerli bir `sync()` kaynağının
  `.sdc`/`.xdc` kısıtları artık kaynağın tipi bildirilmemiş olsa da alan
  başına yazılır (#373; sessiz yanlış düzeltmesi). 0.1.2'de tipsiz bir
  `let` ya da `reg` (struct literali, başka bir struct sinyali ya da
  sabiti, `if`/`match`, örneğin struct çıkışı, struct öğeli FIFO'nun
  `rd_data`'sı) `sync()` edildiğinde SV alan başına senkronizör üretiyor
  (`sync_p_a_stage0`, `sync_p_b_stage0`), kısıtlar ise var olmayan
  `sync_p_stage0_reg*` hücresini hedefliyordu: `get_cells` hiçbir şey
  bulmuyor, ilk aşamaya giden false path (ya da `set_max_delay`) ve
  `ASYNC_REG` sessizce düşüyordu; tipsiz `reg`'in `-from` deseni de
  (`ru_reg*`) boştu. Sinyalin struct tipi artık tek yerde hesaplanır;
  SV üreticisi ve kısıt yürüyücüsü aynı cevabı okur. Hiçbir tasarımın SV'si
  değişmez; yalnız bu biçimlerdeki `sync()`'lerin kısıt satırları değişir
  (ADR-0065 §4.2). Son hanede (v0.1.3) çıkar.
- **Davranış değişikliği.** Aynı ham reset'i aynı saatte ayrı ayrı
  senkronlayan iki örnek, saat bir örneğin çıkışı olduğunda da (ör. bir
  PLL'in `p.clk_o`'su) artık E3003 alır (#371, ADR-0065 R6; sessiz yanlış
  düzeltmesi). 0.1.2'de R6 yalnız üst modülün kendi saat portunu
  sayıyordu: `volt check` sessizdi ve Yosys'in düzleştirilmiş
  netlist'inde ham reset aynı saat ağında iki bağımsız zincirle
  bırakılıyordu (iki register grubu reset'ten farklı çevrimlerde
  çıkabilir). Tanı saati `p.clk_o` olarak adlandırır. Hiçbir geçerli
  tasarımın SV'si değişmez. Son hanede (v0.1.3) çıkar, ADR-0100'ün sessiz
  yanlış istisnası.
- **Davranış değişikliği.** Yerleşik bir primitif örneğinin portuna atama
  (`cnt.overflow = true`, `f.rd_data = d`, `on` bloğunda `cnt.overflow <=
  true`) artık E4011'dir (#378; sessiz yanlış düzeltmesi). 0.1.2'de bu
  yazım kabul ediliyordu ve SV aynı ağı hem primitifin `always_ff`'inden
  hem bir `assign`'dan sürüyordu: geçersiz SV (IEEE 1800-2017 §6.5).
  `volt build` 0 ile çıkıyor, Yosys iki sürücülü bir netlist üretiyor,
  Verilator `MULTIDRIVEN` ile düşüyordu (`on` bloğundaki yazım "compiler
  bug" diyen E0020 alıyordu). Kural kullanıcı modülü örneği için zaten
  vardı (ADR-0072: `inst.port = ...` E4011); artık her örnek için tip
  denetiminde tek yerde uygulanır, SV üreticisindeki kopya kalktı. Tanı
  portun yönünü söyler: çıkışı örnek sürer, giriş örnekleme literalinde
  bağlanır. Yerleşik bir girişe yazım önce "input port cannot be read via
  field access" (E1009) alıyordu; artık E4011'dir. Hiçbir geçerli
  tasarımın SV'si değişmez. Son hanede (v0.1.3) çıkar, ADR-0100'ün sessiz
  yanlış istisnası.
- **Davranış değişikliği.** `volt check-regmap`, bir makrosunu yeniden
  tanımlayan ya da `#undef` eden C başlığını ve aynı adı iki kez taşıyan
  register haritasını artık ayrışma sayar: E9003, çıkış 1 (#374; sessiz
  yanlış düzeltmesi). 0.1.2'de başka bir Volt sürümünün imzasını taşıyan
  (erişimci kodu karşılaştırılmayan) dosyada iki durum da "Match", çıkış 0
  veriyordu. C başlığında ayrıştırıcı bir makronun ilk tanımını okuyordu,
  C önişlemcisi ise genişlettiği yerde yürürlükte olan tanımı kullanır:
  `#undef PWM_REGS_DUTY` + `#define PWM_REGS_DUTY (PWM_REGS_BASE + 0x14U)`
  ile başlığın erişimcileri çözülmeyen bir adrese yazıyordu. JSON'da adla
  eşleme ikinci `duty` register'ını ne eksik ne fazla sayıyordu. Artık
  görünüm son tanımı okur. Modül önekli bir makronun iki farklı değeri ya
  da `#undef`'i, aynı adla ikinci register ya da alan bir iç çelişkidir
  (ADR-0063 §3 adım 4). Aynı metinle yeniden tanım (C'de geçerli ve anlamı
  aynı) ayrışma değildir. Volt'un ürettiği dosyaların sonucu değişmez. Son
  hanede (v0.1.3) çıkar, ADR-0100'ün sessiz yanlış istisnası.
- **Davranış değişikliği.** Bütün-struct karşılaştırmasında
  (`assert_eq(dut.q, P { .. })`, `assert_ne`) literalin her alanı artık
  alanın tipine sığmalıdır (#375, ADR-0131; sessiz yanlış düzeltmesi).
  0.1.2'de testbench alanı alan genişliğine maskeleyip paketliyordu:
  `a : u4` iken `P { a: 17, .. }` `a: 1` gibi karşılaştırılıyor,
  `assert_eq` `q.a = 1` tutan donanımda geçiyordu; hesaplanmış alan da
  aynı biçimde maskeleniyordu (`P { a: v + 16 }`). Artık kural
  bütün-struct yazımınınkiyle aynıdır (ADR-0059): sığmayan sabit alan
  E8512 alır (ikincil etiket alanı adlandırır), hesaplanmış alan
  karşılaştırmadan önce denetlenir ve sığmıyorsa test `port_overflow`
  ile düşer. İşaretli alanda aralıktaki negatif sayı (`0 - 1`) geçerli
  kalır. Alanına sığan literallerin testbench'i ve sonucu değişmez. Son
  hanede (v0.1.3) çıkar, ADR-0100'ün sessiz yanlış istisnası.
- **Davranış değişikliği.** Test bloğunda takma adla (`type Nib = u4`) ya
  da sabit ifadesiyle (`const W : u32 = 2 + 2`, `uint<W>`) genişliği
  verilen portların ve belleklerin genişliği artık bilinir (#376, ADR-0132;
  sessiz yanlış düzeltmesi). 0.1.2'de test dili bu genişlikleri
  "bilinmiyor" sayıyordu: `dut.a = 31` ve hiç eşleşemeyecek
  `assert_ne(dut.q, 300)` E8512 almıyordu; hesaplanmış 31 yalnız C++
  depolama tipine göre denetlenip 4 bitlik porta ulaşıyor, Verilator girişi
  maskelemediğinden 4 bitlik çıkış 31 okuyor ve `assert_eq(dut.q, 31)`
  geçiyordu; `[uint<W>; N]` belleğe `load` eleman genişliği ve uzunluk
  denetiminden kaçıyordu. Uzun bir sabit zinciriyle (`const K0 : u32 =
  K1`, …, 33 ile 64 sabit) verilen genişlik de SV'de 4 bit, test dilinde
  bilinmiyordu: test dili 32 düzeyde duruyor, SV üreticisi 64'e iniyordu.
  Artık sabit değer E8512/E8510 alır, hesaplanmış değer koşuda
  `port_overflow` ile testi düşürür. Takma ad çözümü ve derleme zamanı
  sabitleri SV üreticisinin port genişliğini hesaplayan tek değerlendiriciden
  (aynı anlam, aynı sınır: 64 düzey) gelir; sınırı aşan sabitte genişlik
  tahmin edilmez, SV üreticisi E2005 verir. Üretilen SV, SVA, SDC ve XDC
  değişmez. Son hanede (v0.1.3) çıkar, ADR-0100'ün sessiz yanlış istisnası.
- **Davranış değişikliği.** Alan genişliği `if`, `match` ya da bit
  işlemiyle yazılmış (`a : uint<if WIDE { 4 } else { 8 }>`, `b :
  uint<6 & 3>`) ya da 33 ile 64 sabitlik bir zincirle verilmiş struct
  artık SV'ye iner (#376, ADR-0132). 0.1.2'de tip
  denetimi böyle bir struct'ı kabul ediyor, SV üreticisi ise struct
  düzenini ayrı ve daha dar bir değerlendiriciyle hesaplıyor ve "not
  supported yet: struct type 'P' as a signal type" (E0003) diyordu. Artık
  struct düzeni port genişliğiyle aynı değerlendiricidendir. Kabul edilen
  girdi genişler; önceden derlenen tasarımların SV'si değişmez.
- **Davranış değişikliği.** `volt test` benzetimin beklenmedik bitişini
  artık testlerle uzlaştırır (#377, ADR-0130; sessiz yanlış düzeltmesi).
  0.1.2'de sürücü benzetimin çıkış kodunu okumuyor ve yalnız
  `VOLT-TEST-END` satırlarını sayıyordu: bir `extern` gövdesindeki
  `$fatal`, `$error`, `$stop` ya da başarısız `assert` testbench'i bir
  testin ortasında kesince o test ve ondan sonrakiler rapordan sessizce
  düşüyor, koşu "test result: ok" diyip 0 ile çıkıyordu (düşmesi gereken
  bir test hiç koşmadan). Artık yarıda kalan test `FAILED` olur ve
  ayrıntısında çıkış kodu ile simülatörün iletileri (`%Fatal: ...`)
  yazılır; hiç başlamayan testler `test <ad> ... not run` satırıyla ve
  ayrı bir listeyle raporlanır, geçti sayılmaz; özet `test result:
  FAILED. P passed; F failed; N not run` olur ve koşu 5 ile çıkar.
  Verilator koşuyu keserken de 1 ile çıktığından (normal düşüşle aynı
  kod) ayrım eksik `VOLT-TEST-END`'den yapılır. Olağan koşuların raporu
  ve çıkış kodu değişmez; `; N not run` yalnız N > 0 iken yazılır.
  `--nocapture` artık simülatörün stderr'ini de basar. `$finish` süreci
  bitirmez ve kapsam dışıdır (#382). Son hanede (v0.1.3) çıkar,
  ADR-0100'ün sessiz yanlış istisnası.
- **Davranış değişikliği.** Bir reset artık `sync()` ya da `sync3()`'ten
  geçirilemez ve bir örneğin reset portuna yalnız bu modülün reset giriş
  portunun adı bağlanabilir (#340, ADR-0124; sessiz yanlış düzeltmesi).
  0.1.2'de `let rst_s = sync(rst, clk)` ile `Child { clk: clk, rst: rst_s }`
  hatasız derleniyordu, ama `sync()`'in flip-flop'larını bu modülün aynı
  porttan türetilen reset'i temizlediğinden active_high bir reset örneğe
  hiç ulaşmıyordu: extern hiç reset görmüyor, Volt alt modülünün
  register'ları reset'ten geçmeden sayıyordu. Artık E2003 alan yazımlar:
  `sync(rst, clk)` ve `sync3(rst, clk)` (iki kutupta da; active_low'da devre
  tesadüfen bir reset veriyordu, yanındaki register'lardan 2 çevrim geç),
  reset portuna tipsiz ya da tipli bir `let` üzerinden bağlama
  (`let rs = rst`; bu yazım "aynı reset iki kez senkronlanıyor" E3003'ünü
  ve extern'de W3011'i susturuyordu), `if`/`match` ile reset seçme
  (`rst: if c { rst } else { rst }`; SV'de reset yolunda bir çoklayıcı).
  Doğru yol: alt modüle reset portu yazmayın; Volt onun otomatik reset
  portunu bu modülün o saat için senkronize ettiği reset'e bağlar (tanı bu
  düzeltmeyi makinece uygulanabilir öneri olarak verir). Bir extern
  senkronize kopyayı henüz alamaz (#93): reset giriş portunun kendisini
  bağlayın (`rst: rst`; yanındaki register'lar senkronize kopyayı
  kullanıyorsa W3011) ve bırakmayı SystemVerilog modülünün içinde
  senkronlayın. Kabul edilmeye devam eden tasarımların SV'si değişmez.
  Son hanede (v0.1.3) çıkar, ADR-0100'ün sessiz yanlış istisnası; sürüm
  notunun "Behavior changes" bölümüne girer.
- **Davranış değişikliği.** Bir reset artık veri olarak `match`'in
  sınananı ya da karşılaştırma işleçlerinin (`==`, `!=`, `<`, `>`, `<=`,
  `>=`) operandı olamaz: E2003 (#356, ADR-0065 R3; sessiz yanlış
  düzeltmesi). 0.1.2'de `let t = match rst { true => true, _ => false }`
  ile `y = sync(t, clk)` hatasız derleniyordu; `t` reset'in kendisiydi ve
  `sync()`'in flip-flop'larını aynı reset'in senkronize kopyası
  temizlediğinden `y` her çevrimde 0'dı. `rst == rst`, `rst != rst`, iki
  reset portunun karşılaştırılması ve reset taşıyan dizilerin
  karşılaştırılması da kabul ediliyordu. `if rst`, `!rst`, `rst && …`,
  fn argümanı ve `let b : bool = rst` zaten E2003 alıyordu ("type
  mismatch: expected 'bool', found 'reset'"), `rst == true` da ("comparison
  operands must have the same type"); artık hepsi aynı denetimden aynı
  tanıyı alır: kod aynı (E2003), metin reset'in neden okunamadığını söyler
  ("a reset cannot be used as a value of type 'bool'"). `rst as bool`
  E2009 kalır. Reset'e bağlı davranış
  için register'ın reset değerini, yazılımın tetiklediği yumuşak reset
  için ayrı bir `bool` giriş portunu kullanın. Kabul edilmeye devam eden
  tasarımların SV'si değişmez. Son hanede (v0.1.3) çıkar, ADR-0100'ün
  sessiz yanlış istisnası; sürüm notunun "Behavior changes" bölümüne
  girer.
- **Davranış değişikliği.** Bir `match` deyiminde (`on`/`comb` içinde,
  sayısal, `bool` ya da enum sınanan) ilk joker koldan (`_` ya da `A | _`)
  sonraki kollar artık SystemVerilog'a yazılmaz ve W2014 alır (#216;
  sessiz yanlış düzeltmesi, sv-mapping.md §19.1). 0.1.2'de bu kollar
  `default:`'tan sonra `case`'e yazılıyordu; SystemVerilog `default`'u
  yalnız başka hiçbir etiket eşleşmediğinde seçtiğinden kendi değerleri
  için jokerin önüne geçiyorlardı: `comb { match s { 0 => { y = 1 } _ =>
  { y = 7 } 1 => { y = 9 } } }` s = 1 için 9 veriyordu. Şartnameye göre
  ilk eşleşen kol kazanır: artık 7, aynı kolları taşıyan match ifadesi
  (`y = match s { 0 => 1, _ => 7, 1 => 9 }`) ve `const` match'i gibi.
  SV'si ve değeri değişen yalnız jokerden sonra kolu olan match
  deyimleridir; match ifadesinin ve `const`'un SV'si aynı kalır (onlar
  zaten ilk eşleşen kolu veriyordu). W2014 artık jokerden sonraki her
  kolda, üç biçimde de çıkar (önce hiçbirinde çıkmıyordu); metni "an
  earlier '_' arm already matches every value". Jokerden sonraki muhafızlı
  kol (`1 if c => …`) deyim biçiminde E0003 ("'match' arm guards") yerine
  W2014 alır, ifade biçiminde olduğu gibi: kol yazılmadığından muhafız
  SV'ye inmez. Yalnız jokerden sonraki bir kolda atanan sinyal artık hiç
  sürülmez (kol hiç seçilmez). Otomatik FSM kontratları (ADR-0066) da
  jokerden sonraki kolu görmez: o koldaki geçişin cover'ı artık üretilmez
  ve joker kolun geçiş cover'ının kaynağı yalnız önceki kollarda adı
  geçmeyen durumlardır (0.1.2'de jokerden sonraki kolların değerleri de
  kaynaktan çıkarılıyordu); düzeltilmiş donanımda ulaşılamayacak cover
  üretilmez. `volt explain W2014` metni de jokeri anlatır. Son hanede (v0.1.3) çıkar, ADR-0100'ün sessiz yanlış istisnası;
  sürüm notunun "Behavior changes" bölümüne girer.
- **Davranış değişikliği.** Bir `match` deyiminde ilk joker koldan sonraki
  koldaki atama artık sürücü sayılmaz (#328; sessiz yanlış düzeltmesi,
  sv-mapping.md §19.1, type-inference.md §11): o kol tasarıma yazılmadığı
  için atama donanımda yoktur. Önce derlenen kod artık reddedilebilir:
  yalnız böyle bir kolda atanan çıkış portu E4002 ("output port 'c' is
  not driven") alır. `comb { match s { 0 => { a = 1 } _ => { a = 7 } 1 =>
  { a = 9; c = 3 } } }` 0.1.2'de hatasız derleniyordu (kol `default:`'tan
  sonra yazılıp `c`'yi bir mandal yapıyordu, #216), #216'nın
  düzeltmesinden sonra yalnız W2014 alıyor ve SV'de `c` sürücüsüz (Z)
  kalıyordu; artık W2014 ve E4002 alır. Tersine, önce reddedilen kod artık
  derlenebilir: böyle bir koldaki atama, aynı sinyalin başka bir
  sürücüsüyle E4001 çakışması yaratmaz (`c = 5` ile birlikte E4001
  veriyordu, artık yalnız W2014). Kısmi atama da aynı kuralı izler: çıkışın
  bir bölümü yalnız böyle bir kolda atanıyorsa o bitler E4012 alır
  (`c[3:0]` canlı kolda, `c[7:4]` ölü kolda: "bits 4..=7 of 'c' are never
  driven"). Ölü kol W2014'ü almaya devam eder; SV çıktısı değişmez.
  Son hanede (v0.1.3) çıkar, ADR-0100'ün sessiz yanlış istisnası; sürüm
  notunun "Behavior changes" bölümüne girer.
- **Davranış değişikliği.** Önceki kolların kapsadığı `match` kolundaki
  atama da artık sürücü sayılmaz (#331; sessiz yanlış düzeltmesi,
  sv-mapping.md §19.1, type-inference.md §11.1): ilk eşleşen kol
  kazandığından `0 => { a = 1 } 0 => { a = 9; c = 3 } _ => { a = 7 }`
  içindeki ikinci `0` kolu hiç seçilmez, SV'ye yazılmaz ve W2014 alır;
  enum'da aynı varyantı ikinci kez adlandıran kol da öyle. Önce derlenen
  kod artık reddedilebilir: yalnız böyle bir kolda atanan çıkış E4002,
  yalnız orada atanan bitleri E4012 alır (0.1.2'de ve #216'dan sonra
  yalnız W2014 alıyor, SV'de `c` sürücüsüz kalıyordu). Tersine böyle bir
  koldaki atama başka bir sürücüyle E4001 çakışması yaratmaz. Son hanede
  (v0.1.3) çıkar, ADR-0100'ün sessiz yanlış istisnası.
- **Davranış değişikliği.** Tasarıma yazılmayan `match` kolu (ilk joker
  koldan sonraki kol ve önceki kolların kapsadığı kol, deyim ve ifade
  biçiminde) artık donanımı inceleyen hiçbir analize girmez (#332): saat
  alanı (E3001, E3011, E3012), güven seviyesi (E3009), `@strict_timing`
  zamanlaması (E5010), el sıkışma (E4007), saatsiz alt modül özeti (K8b),
  `@mmio` alan sahipliği (E4006) ve `@w1c` temizleme yeri, SDC'deki `sync`
  köprüsünün kaynak saati, otomatik FSM kontratları ve iç konumdaki match
  zincirinin yükseklik/boyut sınırı (E0018, E2027). Önce reddedilen kod
  artık derlenebilir: `comb { match s { _ => { slow = 1 } 1 => { slow =
  fast } } }` E3001 veriyordu, artık yalnız W2014 alır. Kol tip
  denetiminden geçmeye ve W2014 almaya devam eder. Otomatik FSM
  kontratları kapsanan koldaki yazmayı geçiş saymaz: o geçişin cover'ı ve
  ulaşılamayan joker kaynağının cover'ı artık üretilmez.
- **Davranış değişikliği.** Üretilen SV iki durumda değişti; geçerli
  girişlerde değer aynıdır, önce Verilator tasarımı derlemiyordu. (1) Enum tipli `const` adı
  deseni (`START => …`, `const START : S = S::B`, ADR-0085) SV üreticide
  de değerinin varyantını adlandırır: kapsadığı sonraki kol (`S::B => …`)
  yazılmaz ve her varyantı adlandıran `_`'sız match'te son kol `default`
  olur (ADR-0074 Karar 4); geçersiz kodlar da o kolu alır. 0.1.2'de desen
  joker sayılıyordu: `case` iki `S_B` etiketi taşıyor, `default`'u yoktu;
  Verilator `CASEOVERLAP`, `CASEINCOMPLETE` ve `LATCH` ile durup `volt
  test` düşüyordu. Son kolu zaten `default` olan match ifadesinde
  değişen, o satıra eklenen `// <Enum>_<Varyant> (and invalid codes)`
  yorumudur. (2) Bir
  `on` bloğunda tasarıma yazılmayan koldaki yazma, o bloğun reset dalına
  artık reset ataması eklemez; önce register iki `always_ff`'te sürülüyor,
  Verilator `MULTIDRIVEN` ile duruyordu.
- **Davranış değişikliği.** Değeri ad zinciri olmayan enum tipli `const`
  (`const START : Mode = if c { Mode::Idle } else { Mode::Run }`, fonksiyon
  çağrısı) `match` deseni olarak artık E0003 alır ("not supported yet: enum
  constant 'START' as a pattern, whose variant the SystemVerilog emitter
  cannot resolve"); sayısal sabitin "cannot fold" kuralıyla aynı biçim.
  Önce derlenen kod reddedilir. Değeri doğrudan bir varyant
  (`const START : Mode = Mode::Idle`) ya da böyle bir sabitin adı olan
  zincir, uzunluğu ne olursa olsun, eskisi gibi derlenir. Nedeni: HIR böyle
  bir sabitin varyantını bulur ve kapsadığı kolu tasarıma yazmaz, sürücü
  saymaz; SV üretici bulamaz ve kolu yazardı. #331'in düzeltmesiyle bu,
  kapsanan koldaki atamayı başka bir sürücüyle birlikte sessizce kabul
  ettirip SV'de sinyali iki yerden sürüyordu (0.1.2'de aynı program E4001
  alıyordu). Depoda ve kitapta böyle bir desen yok. Son hanede (v0.1.3)
  çıkar, ADR-0100'ün sessiz yanlış istisnası.
- **Davranış değişikliği.** İşaretli `>>`'nin genişlik kadar ya da daha
  büyük sabit miktarı SystemVerilog'da `>>> (w-1)` yazılır (#302; sessiz
  yanlış düzeltmesi, ADR-0120). 0.1.2'de `a >> 64` (`a : i63`) `a >>> 64`
  olarak yazılıyordu; IEEE'ye göre iki yazımın değeri aynıdır (bütün bitler
  işaret biti), ama Verilator 5.050–5.052 sabit miktar C++ kelime
  genişliğine eşit ya da büyükken negatif değere 0 veriyordu: `volt test`
  ve `volt run` 0, sentez, Yosys ve `volt verify` -1 veriyordu. Artık
  Verilator da negatif değerde -1 verir. Değişen çıktı yalnız W2013 alan
  işaretli `>>` ifadeleridir (sabit miktar `const`, literal, generic,
  satır içine açılan fonksiyon argümanı ya da işaretsiz tipe `as` olabilir);
  işaretsiz `>>`, `<<`, genişlikten küçük ve çalışma anı miktarları aynı
  kalır. W2013'ün metni de değişti: işaretli `>>`'de "sonuç hep 0" yerine
  işaret bitiyle dolduğunu (0 ya da -1) söyler; kod aynı. Son hanede
  (v0.1.3) çıkar, ADR-0100'ün sessiz yanlış istisnası; sürüm notunun
  "Behavior changes" bölümüne girer.
- **Davranış değişikliği.** Önerilen ve sabitlenen Verilator 5.054'tür
  (#309; sessiz yanlış düzeltmesi, ADR-0121). Verilator yerelde
  kurulu değilken `volt test` ve `volt run` artık
  `verilator/verilator:v5.054` imajını (özetle sabit) koşturur: ilk koşu
  yeni imajı bir kez indirir (~250 MB) ve bildirim satırı `(verilator/verilator:v5.054)`
  der; `volt doctor` "Verilator 5.054, g++ 13.3" yazar. CI ve fark testi
  de aynı sürümle sınar. Neden: 5.050–5.052, miktarı bir örneğin sabite
  bağladığı port olan işaretli `>>`'de (`G { a: a, k: 64 }`, `y = a >> k`)
  negatif değere 0 veriyordu; Volt bu miktarı sabit göremediğinden
  ADR-0120'nin `>>> (w-1)` biçimi orada devreye giremiyordu. 5.054 -1
  verir, sentez, Yosys ve `volt verify` ile aynı. Derleyicinin ürettiği SV
  değişmez; `-fno-dfg` kalır (Verilator #9060 5.054'te de açık). Bilinen
  sınır: 64 bitten geniş, genişliği 32'nin katından bir fazla (65, 97,
  129), bir ifadeyle hesaplanan işaretli değer sabite bağlı bir port
  miktarıyla kaydırılınca 5.054 de negatif değerde `…0001` verir
  (Verilator #9256; kitabın "Known limitations" sayfası). Yerelinde
  5.050–5.052 olan kullanıcı 5.054'e geçmeli ya da
  `VOLT_TOOL_BACKEND=docker` kullanmalı. Son hanede çıkar.
- **Davranış değişikliği.** Aynı genişlikte ve aynı işaretli `as`
  dönüşümlerinden oluşan bir zincirin bileşik işleneni, daha geniş bir
  bağlamda (daha geniş hedef, tipli `let`, daha geniş aritmetik ya da
  karşılaştırma, işaretli genişletme) artık sınırla yazılır (#303):
  `y = ((a | K1) & K2) as bits<43> as u43` (`y : u49`) 0.1.2'de
  `49'(((a | …) & …))` idi, şimdi `49'($unsigned(((a | …) & …)))`;
  `(s ^ (0x35 & t)) as i8 as i11` `11'((…))` yerine `11'($signed((…)))`.
  Tek bir aynı genişlik dönüşümü (`e as u8`) zaten bu biçimde yazılıyordu.
  Eski biçimde SV işlenenleri hedef genişlikte hesaplıyordu; Verilator
  WIDTHEXPAND veriyordu ve uyarı varsayılan olarak ölümcül olduğundan
  geçerli Volt kodunda `volt test` ve `volt run` duruyordu. Değer
  değişmez: #303 taramasında (2466 tasarım, önce uyarı veren 180'i Yosys
  ile de) Icarus ve Yosys iki biçimde de şartnamenin değerini verdi.
  SV'si değişen yalnız şu biçimdir: bileşik bir ifade, aynı genişlikte ve
  aynı işaretli bir dönüşümden sonra ikinci bir dönüşümle (yine aynı
  genişlikte ve işaretli, ya da işaretli genişletme) zincirlenmiş ve daha
  geniş bir bağlamda; zincirin en içteki işleneni ad, seçim ya da literal
  ise SV aynı kalır. ADR-0100 §1'e göre üretilen SV'nin
  değişmesi orta hanedir; sessiz yanlış istisnası uygulanmaz (değer
  aynıdır). Düzeltme ADR-0122'nin değer korumalı SV düzeltmesi
  istisnasıyla son hanede çıkar: her değer aynı kalır (Icarus ve Yosys),
  geçerli tasarımda duran `volt test` ve `volt run` artık durmaz.
- **Davranış değişikliği.** İç konumdaki (işlenen, koşul, indeks, port
  bağlaması, kontrat) 256 kollu bir `match` ifadesi artık E0018 almaz
  (#336; yanlış ret düzeltmesi, sv-mapping.md §19.1): zincirin yüksekliği
  kol sayısıdır, E0018 257 koldan başlar. 0.1.2'de yükseklik yaprak kol
  gövdesine bir kat ekliyordu, `y = (match s { 0 => 254, …, 254 => 0, _
  => 255 }) ^ a` (255 sabit kol ve `_`) E0018 veriyordu. Aynı kat her
  ölçüden düştü, önce reddedilen başka kod da artık derlenir: kolunda ya
  da sınananında başka bir match taşıyan match'te sınır, yol üzerindeki
  kol sayılarının toplamı 256'yı aştığında gelir (128 kollu match'in
  kolundaki 128 kollu match artık geçerli), gövdeleri işleç olan match'te
  255 kol geçerlidir. Gövdedeki işleç zincire bir kat eklemeye devam eder:
  gövdeleri `a ^ k` olan 256 kollu match E0018 almaya devam eder (256 kol
  + `^` = 257). Kök konumdaki match (tüm sağ taraf) her boyutta `case`
  olarak kalır; SV çıktısı değişmez. Son hanede (v0.1.3) çıkar.
- **Davranış değişikliği.** `@strict_timing` modülünde bir `let`, `wire`
  ya da çıkış portundaki `Delayed<T, N>` bildirimi, değerin gecikmesi tam
  biliniyorsa N ile karşılaştırılır; uyuşmazlık bildirimde E5010
  ("declared delay does not match the value") (#354, ADR-0126; sessiz
  yanlış düzeltmesi, type-inference.md §12). 0.1.2'de bu bildirim yalnız
  register'da denetleniyordu: `let s : Delayed<u32, 1> = b` (`b` 2
  çevrimlik register) derleniyor ve sonraki `s + a` hizalı görünüyordu;
  simülasyonda iki ayrı çevrimin değerleri toplanıyordu. Çıkış portunun
  bildirimi (`out y : Delayed<u32, 5>`) çıkarımla sessizce eziliyordu;
  artık sürücüsüyle denetlenir. Önce derlenen kod artık reddedilebilir,
  ama yalnız bildirimi kanıtlanabilir biçimde yanlış olan kod. Aşamaları
  karıştıran bir değerin üstündeki bildirim (ileri besleme) bugünkü gibi
  yeniden zamanlama iddiasıdır ve derlenir (v0.2.0'da işaretli kaçış,
  #358). Hiçbir tasarımın SV'si değişmez. `volt explain E5010` bir cümle
  kazanır. Son hanede (v0.1.3) çıkar, ADR-0100'ün sessiz yanlış
  istisnası; sürüm notunun "Behavior changes" bölümüne girer.
- Bu bölümdeki diğer değişikliklerden "Diagnostics" yalnız tanı metnini
  değiştirir (ADR-0125 §7); geliştirici notları yalnız CI'ı ve geliştirme
  sürecini etkiler. Derleyicinin kabul ettiği girdi ve ürettiği SV aynıdır.

### Diagnostics

- **E2005, 64 düzeyden derin bir genişlik ifadesinde sınırı söyler**
  (#376, ADR-0132). 0.1.2'de help "N must be a constant expression (e.g.
  bits<8>)" diyordu, oysa ifade sabitti (ör. 65 sabitlik bir zincir).
  Artık help "N is nested more than 64 levels deep (each operation and
  each constant name in a chain of constants is a level); write it with
  fewer levels, …" der. Tanının hangi girdide çıktığı ve üretilen SV
  değişmez; makine önerisi yoktur.
- **E5010'un tavsiyesi: önce gerçek aşama register'ı, `delay<K>` en son
  ve bir iddia olarak** (#232, ADR-0127; sessiz yanlış düzeltmesi).
  0.1.2'de help "align the younger value with delay<K>(...)" diyordu ve
  `volt explain E5010`'un ÇÖZÜM'ü `let sum = delay<1>(a) + b // ✓ both
  sides are 2 cycles old` idi. `delay<K>` register eklemez (ADR-0037 §2):
  öneri uygulanınca E5010 gidiyor, modül uyarısız derleniyor, ama devre
  hâlâ farklı çevrimlerin değerlerini topluyordu (Verilator'da 60 yerine
  70). Artık etiketler her değerin kaç çevrim yaşında olduğunu, neden
  satırı farklı çevrimlerin değerlerinin birleştiğini söyler; help genç
  değer için aşama register'ının kodunu ve bedelini verir (`reg a_d2 :
  Delayed<u32, 2> = 0`, `on clk` içinde `a_d2 <= a`, burada `a_d2`;
  "1 register of 32 bits") ve en son `delay<K>`'nın donanım eklemeyen,
  Volt'un denetlemediği bir iddia olduğunu yazar. Register kuralının help'i
  de aynı sırayı izler. Explain'in ÖRNEK ve ÇÖZÜM blokları tam modüldür
  ve derlenir (ÖRNEK'te `in clk` eksikti, E1001). Tanının hangi girdide
  çıktığı ve üretilen SV değişmez; E5010'un makine önerisi yoktur.
  `tests/ui/pass/44` artık gerçek aşama register'ıyla hizalar; README'nin
  `Delayed` örneği de odur.

### Kitabın adresi (ADR-0135, 2026-11-23)

- Kitap artık https://volthdl.org/ adresindedir (son sürüm) ve
  https://volthdl.org/dev/ (main); kurulum komutları
  `irm https://volthdl.org/install.ps1 | iex` ve
  `curl -fsSL https://volthdl.org/install.sh | sh`'tir. `volt explain`'in
  DAHA FAZLA bağlantıları, kurulum betiklerinin iletileri, README ve kitap
  yeni adresi gösterir; eski https://volt-hdl.github.io/volt/ adresleri
  yeni adrese yönlenir ve çalışmaya devam eder. Tanı kodları, üretilen SV
  ve JSON çıktısı değişmez.

### Geliştirici notu — Yama sürümünün adımları; Windows PowerShell 5.1 notu (#278, 2026-11-25)

- `RELEASING.md` artık bir yama sürümü için yazılmıştır (örnek v0.1.3):
  sürüm numarasının geçtiği dokuz dosya ve onları değiştiren komutlar,
  `docs/release-notes/vX.Y.Z.md` ve onun "Behavior changes" bölümünün
  CHANGELOG'daki "Davranış değişikliği" maddelerinden kurulması,
  `notes.py --check`, README ve kitap sayfaları, eksiksiz `git add`
  listesi ve `just clippy-strict`. "The patch rules" bölümü ADR-0100 §1'i
  (son hane yalnız düzeltme; sessiz yanlış istisnası), ADR-0119'un geçiş
  uyarısını ve ADR-0125 §7'yi (tanı metni) özetler. v0.1.0'a özgü 1. adım
  bir ek bölümde kayıt olarak durur; "Undo" bölümü etiket silinince
  kitabın kökünün kalan son sürüme döndüğünü söyler.
- Dal stratejisi kararlaştırılmadı: main'de v0.2'ye özgü bir değişiklik
  yokken yama sürümü main'den çıkar (ADR-0100 §2); ilk v0.2 değişikliği
  main'e girmeden önce bakımcı 0.1.x sürümlerinin nereden çıkacağına
  (ör. `release/0.1`) yeni bir ADR ile karar verir.
- `AGENTS.md`, "Windows PowerShell 5.1": `gh` çıktısı `gh`'nin kendi
  `--jq`'suyla süzülür; PR, issue ve yorum gövdesi dosyaya yazılıp
  `--body-file` ile verilir, çünkü 5.1 argümandaki çift tırnağı kaçırmaz
  ve argüman bölünür.

### Geliştirici notu — Mutasyon kapısının özeti başarısızlıkta kapalı kalır (#398, ADR-0134, 2026-11-23)

- "Mutation test summary" 2026-11-23'ten beri main için zorunlu
  denetimdir (#366). Özet artık koşu iptal edilmedikçe koşar ve önce
  önceki işlerin sonucunu denetler: "Tools and the mutants in scope"
  geçmediyse, ya da planladığı temel koşu veya parçalardan biri geçmediyse
  (düştü, iptal edildi, atlandı) özet kırmızıdır. Önceden tools işi
  düşünce özet atlanıyordu ve GitHub atlanan işi geçmiş sayıyordu (koşu
  43730310580); sonuçları tam olduğu hâlde düşen bir parça da yeşil
  özet verebiliyordu.
- Kırmızı özet işi ve sonucunu adlandırır, neden kırmızı olduğunu ve ne
  yapılacağını yazar (günlükteki ilk hata; `gh run rerun <koşu> --failed`).
- Mutant listesi ve sonuçları değişmez. Yeniden kullanım anahtarı iş
  akışını içerdiğinden açık PR'ların bir sonraki kapı koşusu tam koşar.

### Geliştirici notu — Mutasyon hariç tutma kayıtları satıra bağlı değil (ADR-0133, 2026-11-22)

- `.cargo/mutants.toml`'daki bir `exclude_re` kaydı dosyayı, değişikliği
  ve fonksiyonu adlandırır; satırı hiç sabitlemez (`\d+:\d+`). Aynı
  değişiklik aynı fonksiyonda birden çok kez geçiyorsa ayırt edici ipucu
  sütundur (`\d+:93`): üste satır eklenince değişmez. Satırı sabitleyen
  dokuz kayıt sütuna çevrildi; hariç tutulan mutant kümesi aynı.
- `# expect:` satırları dosya, sütun, değişiklik ve fonksiyonla
  karşılaştırılır; satır numarası bilgidir. Kod kayınca denetim geçer ve
  yeni satırı not olarak yazar; `python scripts/ci/mutants_exclusions.py
  check --fix-lines` yeni satırları yazar. Belirsiz bir kayıt (yazılmadığı
  bir mutantı da eşleyen) denetimi düşürür.
- `just check` denetimi `--offline` ile koşar (C kayıtlarının issue
  durumlarını yalnız CI okur). `mutants.yml`'nin sabitlediği cargo-mutants
  sürümü kurulu değilse (hiç yoksa ya da başka sürümse) `just check`
  denetimi atlar, bunu kurulum komutuyla söyler ve hata vermez; CI her
  PR'da denetler ve orada araç yoksa düşer.

### Geliştirici notu — Geliştirme derlemesinde hata ayıklama bilgisi ve disk (2026-11-22)

- `Cargo.toml`: geliştirme ve test profilinde çalışma alanı crate'leri
  yalnız satır tablosu taşır (`debug = "line-tables-only"`), bağımlılıklar
  hata ayıklama bilgisi taşımaz (`[profile.dev.package."*"] debug = false`).
  Panik yığın izinde çalışma alanının çerçeveleri dosya:satır gösterir.
  Sürüm profilleri değişmedi; mutasyon kapısı ortamında iki düzeyi de 0
  yaptığından derlediği birimler aynıdır.
- Ölçüm (Windows 11, `CARGO_BUILD_JOBS=2`, boş target, `15491142`):

  | | Önce (tam bilgi) | Sonra |
  |---|---|---|
  | `cargo build` | 78 / 67 sn, 1,55 GB | 59 / 55 sn, 0,86 GB |
  | `just check` | 366 / 354 sn | 314 / 305 sn |
  | target, `just check`'ten sonra | 10,1 GB | 6,0 GB |

- `AGENTS.md`, "Machines with limited resources": uzun bir yerel işten önce
  ve iş boyunca boş disk denetlenir, 20 GB'ın altında iş durur; Docker
  içinde ağır iş (mutasyon, kapsam, tekrar tekrar derleme) koşmaz, çünkü
  sanal diski büyür ve kendiliğinden küçülmez; mutasyon kapısı yerelde
  koşmaz; işi biten worktree ve target dizinleri kaldırılır.
- CI: `mutants.yml` dışındaki her `Swatinem/rust-cache` adımının anahtarı
  `Cargo.toml`'un özetini de taşır. rust-cache'in kendi anahtarı yalnız
  bağımlılıkları özetlediğinden profil değişikliği önbelleği yenilemiyor,
  her iş bağımlılıkları yeniden derliyordu.
- `just disk` (`scripts/disk.py`): boş disk, her worktree'nin `target/`
  boyutu ve Docker Desktop'ın sanal diski; sınırın altında 1 ile çıkar,
  hiçbir şey silmez.

### Geliştirici notu — Test dosyası değişen push'ta mutasyon kapısının yeniden denemesi (#364, ADR-0129, 2026-11-21)

- PR'ın son tam kapı koşusundan beri yalnız paketlerin `tests/`'indeki
  dosyalar değiştiyse kapı bütün listeyi baştan denemez. Mutantlar ve
  ortam da aynı olmalıdır. Kapı yalnız şunları yeniden sınar:
  - o koşunun missed, timeout ve bellek sınırı mutantları;
  - o koşunun sınamadığı mutantlar;
  - yakalayan test ikilisi bu push'ta değişen caught mutantlar.
- Kalanın sonucu taşınır; özet "retest: run …, k of N retested" der.
  Başka her durumda kapı tam koşar.
- Elle: `-f gate_base=<revizyon> -f retest_from=<koşu>`.
- Başka bir paketin testinin adıyla okuduğu ya da içeri aldığı bir test
  dosyası değişirse okuyan ikili de değişmiş sayılır
  (`crates/volt-tools/tests/verilator_flags_tests.rs` volt-driver'ın iki
  test dosyasını okur). Test dışı kod (src/, build.rs) okuyorsa kapı tam
  koşar.
- Missed bir mutant için yazılan testi kaynak dosyanın
  `#[cfg(test)] mod tests`'i yerine bir test dosyasına koyun: sonraki
  push yalnız gerekeni yeniden sınar.

### Geliştirici notu — Mutasyon kapısında koşu başına tek temel koşu ve sabit zaman aşımı tabanı (#366, ADR-0128 §2–§3, 2026-11-21)

- **Tek temel koşu.** Temel koşu parçalardan çıktı: koşu başına bir iş
  ("Mutation baseline"), parçalarla aynı anda. Bütün testleri araçlar
  zorunlu ve bellek bekçisi altında koşar; bellek tepe uyarısı, yeniden
  kullanım damgası ve defterin `--min-ran 60` denetimi oradadır. Parçalar
  `--require-zero-skips`'i korur. Temel koşu geçmezse özet mutant kararı
  vermeden düşer.
- **Zaman aşımı tabanı.** Mutant başına test zaman aşımı
  max(2 × temel koşu, 3610 sn). Parçalar 3610 sn ile başlar; temel koşu
  daha yavaşsa özet bunu denetler.
- Mutant listesi ve her mutantın sonucu değişmez; aynı gün koşulan A/A ve
  A/B karşılaştırmaları ADR-0128'de.

### Geliştirici notu — Mutasyon kapısının test sırası ve gereksiz yeniden derleme (#366, ADR-0128, 2026-11-20)

- **Test sırası.** Kapının parçaları testleri nextest'in `mutants`
  profiliyle koşar (`.config/nextest.toml`): PR'ın dokunduğu test
  ikilileri önce, `volt-driver` dışındaki crate'ler sonra, yavaş
  Verilator ikilileri en sonda. Yakalanan bir mutant ilk düşen testte
  durduğundan daha erken durur; hangi testlerin koştuğu ve her mutantın
  sonucu değişmez (referans karşılaştırması ADR-0128'de). Elle koşuda
  geçici `-f nextest_order=default` eski sırayı koşturur.
- **Karşılaştırma aracı.** `scripts/ci/mutants_compare.py A B` iki kapı
  koşusunu mutant mutant karşılaştırır; liste ya da bir sonuç farklıysa 1
  ile çıkar.
- **Gereksiz yeniden derleme.** `volt-sv-emit/build.rs` yalnız var olan
  git dosyalarını izler. CI'ın sığ checkout'unda `.git/packed-refs`
  yoktu; cargo var olmayan yolu her çağrıda değişmiş sayıp build script'i
  yeniden koşturuyor, `volt-sv-emit`, `volt-lsp` ve `volt-driver` her
  `cargo` çağrısında yeniden derleniyordu (kapıda mutant başına medyan
  13,7 sn). `volt --version` yeni commit'te güncellenmeye devam eder.
- Derleyicinin girdisi ve çıktısı değişmedi.

### Geliştirici notu — Fark testinin büyük koşusu her gece; gecelik saatler ve tohum (#255, ADR-0123, 2026-11-18)

- **Gecelik tetik.** `difftest.yml` her gece main'de koşar; elle tetik
  kalır. k. parçanın tohumu `YYYYMMDD00 + k`'dir. Tohumu ayrı bir "Seed of
  this run" işi bir kez alır; günlüğe `::notice`, iş özetine her parçanın
  komutu yazılır. `VOLT_DIFFTEST_SEED=<tohum + k>
  VOLT_DIFFTEST_COUNT=12500` bir parçayı sabit Verilator'la yeniden
  üretir. Elle koşuda `seed` girdisi boşsa gecenin tohumu kullanılır
  (önceki varsayılan 20261105'ti; aynı koşu için `-f seed=20261105`).
- **Gecenin tarihi.** Fark testinin ve metamorfik gecenin tohumu koşunun
  başladığı andan 12 saat önceki UTC tarihinden türer
  (`scripts/ci/nightly_seed.py`, self-test'i her PR'da): gecikme koşuyu
  gece yarısının ötesine itse de her gecenin tek bir tohumu olur, iki
  gece aynı tohumu koşmaz. Metamorfik gecenin tohumu önceden koşunun UTC
  tarihiydi (ADR-0117 §5; ADR-0123 onun yerini alır).
- **Kırmızı gece** "Nightly differential test is red (ADR-0108)" başlıklı
  issue'yu açar ya da açık olanına tohumla, komutlarla ve dört parçanın
  raporuyla yorum ekler; yeşil gece bir şey yazmaz. Kırmızı elle koşu
  yalnız `-f issue=on` ile yazar. `scripts/ci/nightly_issue.py` artık iki
  türü taşır (`--kind metamorphic|difftest`, metamorfik gece de türünü
  verir); sahte `gh` ile self-test'i sekiz durumu sınar ve her PR'da
  `known-failures.yml`'de koşar.
- **Saatler.** Fark testi 17:03, metamorfik gece 18:21 (önceden 02:41),
  fuzz gecesi 18:40 UTC (önceden 03:00); sıra ve boşluklar (78 ve 19
  dakika) korundu. GitHub zamanlanmış koşuları Kasım 2026'da 6,5-8,6 saat
  geç başlattı; eski saatlerle gece işleri Türkiye saatiyle öğlen, PR'ların
  CI'ıyla aynı saatlerde koşuyordu. Yenileriyle gecikme yoksa Türkiye
  akşamı, 8 saat gecikirse Türkiye gecesi koşarlar. Gerçek gecikmeler
  2026-11-25'te ölçülüp saat yeniden değerlendirilecek
  (`.github/workflows/README.md`, "Gecelik saatler").
- **Ölçüm** (elle koşu 44237991576, gecenin tohumu 2026111800): duvar
  saati 7 dk 10 s; dört parça 325-423 s (test adımı 297-400 s), toplam
  ≈ 24 iş-dakikası; en çok dört eşzamanlı iş. Dört parçada `diffs=0`,
  `SKIP: 0`.
- **ccache yalnız iş içinde** (`.github/actions/ccache`, yeni `persist:
  off` girdisi). Rastgele tasarımlar koşudan koşuya tekrar etmez: koşu
  44112926993'te soğuk parça 159, önbelleği geri yüklenen parçalar 162
  isabet aldı, her parça ~1 GB kaydetti. Gecelik koşuda bu her gece
  ~4 GB, deponun 10 GB'lık önbellek kotasında main'in önbelleklerini
  silerdi.
- Derleyicinin girdisi ve çıktısı değişmedi.

### Geliştirici notu — Mutasyon kapısı anahtarı aynı, temiz geçmiş koşuyu yeniden kullanır (#318, ADR-0109 eki "Kapının önceki sonucu", 2026-11-18)

- **Yeniden kullanım.** Kapı parçalardan önce bir anahtar hesaplar
  (`scripts/ci/mutants_reuse.py`): hariç tutmalardan önceki mutant
  listesi; etkisiz yollar (`scripts/ci/mutants_inert.txt`: `docs/adr/`,
  `docs/spec/`, `docs/design/`, `docs/research/`, `docs/release-notes/`,
  `docs/roadmap.md`, `CHANGELOG.md`) ve `.cargo/mutants.toml` çıkarılmış
  birleştirme ağacı; ortam (`exclude_re`'siz yapılandırma, iş akışı,
  Verilator sabiti, araç sürümleri, rustc, koşucu imajının haftalık sürümü ve ölçülen araç zinciri: g++, glibc, binutils, make, python3, git). Aynı PR'ın
  anahtarı aynı en yeni koşusu tamamlanmış, `success` bitmiş, missed,
  timeout ve bellek sınırı 0, her parçası `SKIP: 0` ve damgası anahtarla
  aynıysa parça koşmaz; özet `reused: run <id> (SHA <sha>), key <özet>`
  der ve kararı o koşunun sonuçlarından, bugünkü `exclude_re` ile verir.
  Yalnız belge değişen bir push kapıyı dakikalar içinde geçer. Başka bir
  PR'ın, fork'un ya da elle koşunun sonucu kullanılmaz; sonuç
  `actions/cache`'ten değil, o koşunun artifact'larından gelir, zip'lerin
  özeti GitHub'ın kaydıyla karşılaştırılır.
- **Parçalar etkisiz yolları siler.** Her parça temel koşudan önce
  etkisiz yolları çalışma kopyasından siler; sonuçlar onlarsız hesaplanır.
  Parça yapıtına damga (`stamp.json`: rustc, cargo-mutants, nextest,
  Verilator, Yosys, imaj, etkisiz yolların yokluğu) ve araç defteri
  (`tool-ledger.tsv`) girer.
- **Tutarlılık kontrolü 22.** Etkisiz listedeki her yol gerekçeli ve
  depoda; `crates/` altında hiçbir kod onları okumaz, hiçbir test ya da
  `build.rs` depo kökünü veya `docs/`'u taramaz.
- Derleyicinin girdisi ve çıktısı değişmedi.

### Geliştirici notu — sabit koşucu imajı ve Rust önbelleği politikası (2026-11-17)

- **Sabit koşucu imajı.** Bütün Linux işleri `ubuntu-24.04` etiketinde
  koşar; `ubuntu-latest` (2026-11-13/15 arasında habersiz 24.04'ten
  26.04'e geçti) iş akışlarında yazılmaz. 24.04, sabit Verilator hakeminin
  imajıyla aynı sistem ve derleyicidir (g++ 13.3); 26.04'te kurulum testi
  düşüyordu. Tutarlılık denetiminin kontrol
  20'si `.github` YAML'larında `ubuntu-latest`'i ve birden çok Ubuntu
  sürümünü reddeder. Başka imaja geçiş ayrı bir PR'dır
  (`.github/workflows/README.md`, "Koşucu imajı").
- **Rust önbelleklerini yalnız main kaydeder** (`save-if`); PR'lar main'inkini
  okur. Anahtar `ImageOS`'u içerir (`env-vars`). Kontrol 21 her
  `Swatinem/rust-cache` adımında ikisini de arar. Mutasyon kapısının
  parçaları için `mutants.yml` main'e her push'ta `cache-warm` işini koşar.
  Araç önbellekleri, fuzz corpus'u ve ccache değişmedi.

### Geliştirici notu — CI'da Verilator derlemeleri için ccache (2026-11-16)

- **Verilator derlemeleri ccache'ten geçer.** Yeni eylem
  `.github/actions/ccache` "Verilator lint", gecelik metamorfik test,
  kitabın örnekleri ve fark testinin büyük koşusu işlerinde ccache'in
  sabitlenmiş sürümünü (4.14.2, sha256 denetimli) kurar ve `OBJCACHE`'i
  ona yöneltir (`verilated.mk` her derlemeyi
  `$(OBJCACHE) $(CXX)` ile çağırır). İşin sonunda günlük, `::notice` ve iş
  özeti isabet ve ıska sayılarını yazar (`scripts/ci/ccache_report.py`);
  ccache kurulamazsa ya da başarılı bir işte hiç derleme görmezse iş düşer.
- **Koşular arası önbellek** `actions/cache` ile; anahtar koşucu imajını
  (`ImageOS`, `ImageVersion`), `verilated.mk`'nin derleyicisinin sürümünü
  ve Verilator ile ccache sürümlerini içerir. Önbellek yoksa ya da bozuksa derlemeler
  ıska olur, sonuç değişmez. Her koşunun sonunda kullanılmayan girdiler
  silinir; PR yalnız soğuk başlangıcını kaydeder.
- **ccache kapalı koşu:** `ci.yml` ve `metamorphic-nightly.yml` elle
  `-f ccache=off` ile koşar; ayrıntılar `.github/workflows/README.md`,
  "ccache".
- **Kullanmayanlar:** Docker arka ucu işi (her derleme yeni bir konteynerde)
  ve `mutants.yml` (mutant başına süre sınırı temel koşudan ölçülür);
  gerekçe README'de.
- **Ölçüm** (aynı commit, "Verilator lint" işi; metamorfik PR katmanı):
  ccache kapalı 20 dk 50 s / 456,0 s, önbellek boş 7 dk 14 s / 65,8 s,
  önbellek dolu 5 dk 35 s / 45,9 s. Gecelik iş ccache kapalı 10 dk 57 s,
  önbellek boş 2 dk 30 s. Test sonuçları ve metamorfik rapor her durumda
  aynı. #254'teki PR katmanı sınırı (N = 15) bu sürelerle gerekmiyor.

### Geliştirici notu — Metamorfik testin kalan yeniden yazımları (#254 1. aşama PR 2, ADR-0117 eki, 2026-11-16)

- **Altı yeni yeniden yazım**, her biri şartname dayanağıyla
  (`crates/volt-driver/tests/metamorphic/rewrites/`):
  `if-to-match`/`match-to-if` (bool üzerinde `if`/`else` ↔ iki kollu
  ifade match'i, type-inference.md §3.9; #215), `wire-to-let`/`let-to-wire`
  (alan ve güven açıklaması `wire` ↔ `let` üzerinde, ADR-0088 ve K1, K11;
  #211), `clock-to-alias`/`alias-to-clock` (`clock` ↔ `type C = clock`,
  ADR-0070 §6; #234). Her biri PR katmanının derleminde en az iki
  tasarımda uygulanıyor.
- **Bulunanlar.** Üç açık issue yeniden üretildi ve bilinen başarısızlık
  listesine numarasıyla girdi: #234 (PR derleminde 20, gecelikte 4 tasarım
  daha: sıfırlama alanı denetimleri E3003, W3009, W3010, W3011'i kaybediyor;
  SDC'de sahte E0017; issue'da adı geçmeyen iki yer daha: `@mmio`
  açılımında sahte E1003, pipeline denetiminde sahte E5011), #215 ve #211
  (yeni gerçek hata yeniden üretimleri `tests/real_bugs/215_…`,
  `211_…`). `wire`/`let` açıklamasının E3001'i iki biçimde farklı simgede
  gösteriliyor (`location`); karar #298'de.
- **Rapor** her katmanda karşılaştırma ve Verilator çağrı sayısını ve
  Verilator'da geçen süreyi yazar; karşılaştırma sayısı çağrı sayısını
  aşarsa test düşer.
- **Eklenmeyen.** Alt modülün satır içi alınması ↔ örneklenmesi (#210):
  şartname iki yazımı güven seviyesinde (K11'in tutucu örnek özeti) ve
  saatsiz modülün tanı yerinde (K8b) bilerek ayırıyor; karar #296'da.

### Geliştirici notu — Metamorfik test ve gerçek hata derlemi (#254 1. aşama, ADR-0117, 2026-11-16)

- **Gerçek hata derlemi.** `tests/real_bugs/`: v0.1.0'dan beri kapanan
  her sessiz yanlış issue'sunun en küçük yeniden üretimi (21 issue; #148
  Verilator'ın kendi hatasıdır, Volt tasarımıyla gösterilemez, kanaryası
  `verilator_canary_tests`'tedir). İlk satırlar beklenen kodlardır
  (`//~ E3001` ya da `//~ PASS`); yanlış değer hatalarının dosyaları
  şartnameden elle hesaplanmış değerlerle `test` blokları taşır ve
  Verilator'da koşar. Silent-wrong düzelten PR yeniden üretimini ekler ve
  bilinen başarısızlık kaydını siler (`AGENTS.md`).
- **Metamorfik test.** `crates/volt-driver/tests/metamorphic_tests.rs`:
  şartnamenin aynı tasarım dediği iki yazım arasında yeniden yazımlar
  (bu aşamada alan başlatma kısaltması ↔ uzun biçim, #204; deyim match'i
  ↔ ifade match'i, #216). `volt check` ve `volt build` üzerinden aynı tanı
  kodları, hatalarda yeniden yazıma göre aynı birincil konum, aynı
  güvenlik kararları ve hatasız tasarımda Verilator'da rastgele uyaranla
  aynı çıkışlar beklenir; SV metni karşılaştırılmaz. PR katmanı
  (`tests/real_bugs/`, `tests/ui/`) `cargo test` içinde koşar, bütün
  derlem (örnekler, kitap) gecelik `metamorphic-nightly.yml`'dedir;
  kırmızı gece bir issue açar ya da günceller (`scripts/ci/nightly_issue.py`,
  sahte `gh` ile self-test'i her PR'da koşar). Uyaranın tohumu PR'da
  sabittir, gece koşunun tarihidir; günlüğe ve issue'ya yazılır,
  `VOLT_METAMORPHIC_SEED` aynı koşuyu yerelde yeniden üretir.
- **Bilinen başarısızlıklar.** Açık bir issue'nun yeniden ürettiği
  başarısızlık `crates/volt-driver/tests/metamorphic/known_failures.json`'da
  issue numarasıyla durur (bugün #216: deyim match'inde jokerden sonraki
  kol kazanıyor). Listede olmayan başarısızlık da artık düşmeyen kayıt da
  testi düşürür; yalnız `hardware` kaydı "artık düşmüyor" diye sabit
  tohumla (PR katmanı ya da `VOLT_METAMORPHIC_SEED=pr`) yargılanır,
  tarihli gece tohumunda raporda not olarak kalır. Yeni "Known failures" iş akışı kaydın issue'su
  kapandığında ya da PR onu kapattığı hâlde kayıt durduğunda düşer
  (#283'ün mekanizması).

### Geliştirici notu — Her PR'da değişen satırların mutasyon testi (#253 1. aşama, ADR-0109 eki, 2026-11-15)

- **PR kapısı.** `mutants.yml` artık her pull request'te koşar: PR'ın
  değiştirdiği Rust satırlarındaki mutantlar (`cargo mutants --in-diff`),
  ölçülen mutant süresine göre parçalara bölünmüş. `exclude_re`'nin
  kapsamadığı her missed mutant özet işini kırmızı yapar; özet onları ve
  ADR-0109'un sınıflandırma kurallarını (B: test; A1/A2: kanıtlı hariç
  tutma; C: issue) listeler. Kapsamdaki Rust kaynağına dokunmayan PR'da
  iş hiçbir şey denemeden yeşil biter ve bunu söyler. Aynı PR'a gelen
  yeni push eski koşuyu iptal eder. Kontrol zorunlu değildir. Elle:
  `gh workflow run mutants.yml --ref <dal> -f gate_base=<revizyon>`.
- **Varsayılan kapsam.** `.cargo/mutants.toml`'da her crate'in `src/`'i
  kapsamdadır (3169 mutanttan 11 617'ye); dosya yalnız `exclude_globs`'ta
  adıyla ve kendi gerekçesiyle dışarıda kalır (bugün volt-difftest'in on
  bir dosyası). Tutarlılık denetiminin 19. kontrolü (`.sh` ve `.ps1`)
  kapsam kararı olmayan kaynak dosyada düşer.
- **Kaymayan hariç tutmalar (#239).** Her `exclude_re` kaydı yazıldığı
  mutantları `# expect:` satırlarında adlandırır; yeni "Mutation
  exclusions match their mutants" işi her kaydın tam bu mutantlarla
  eşleştiğini `cargo mutants --list` ile denetler. Dönüştürmede beş kayan
  kayıt bulundu ve taşındı; biri (`expr.rs:1605:48`) 63e4ffe7'den beri
  sınıflandırılmamış bir mutantı gizliyordu.
- **Bellek sınırı (#160).** Bir parçanın derleme ve testleri bir bekçinin
  (`scripts/ci/mutants_watchdog.py`) altında koşar: süreç ağacı 12 GiB'ı
  aşınca en büyük süreç öldürülür, mutant "memory limit" (yakalandı) diye
  raporlanır ve parça devam eder; sınırsız bellek büyüten bir mutant artık
  runner'ı ve bütün parçayı düşürmez.
- **Tek parçalı özet (#179).** Tek parçalı koşunun özeti artık parçayı
  bulur (`download-artifact` tek yapıtı alt dizinsiz çıkarır).
- **Ölçüm.** Kapı son üç PR'ın farkıyla koşuldu: 48, 111 ve 159 mutant;
  3, 6 ve 8 parça; 81, 102 ve 186 dakika. #276'nın farkında kaçan bir
  mutant (Türkçe açıklama tablosu) bulundu; onu yakalayan test eklendi.
  Kapı bir hafta bilgilendirici kalır; süre gerçek PR'ların süreleriyle
  yeniden ele alınacak.
- **Bellek sınırı kapıyı düşürmez.** Bekçinin süreç öldürdüğü mutant,
  cargo-mutants onu missed ya da unviable yazsa da "memory limit"
  (yakalandı) sayılır; timeout gibi özette listelenir.

### Geliştirici notu — Kapı zorunlu yapılmadan önce: C kayıtları, temel koşunun belleği, hedefli koşuda beklenen sayı (#253, #283, ADR-0109 eki, 2026-11-16)

- **C kayıtları (#283).** Şüpheli (C) bir mutant artık kapıyı kırmızı
  tutmaz: "silent-wrong?" issue'su açılır ve mutant `exclude_re`'de
  kendi kaydıyla bekler. Kaydın gerekçesi `C.` ile açılır, tek bir
  `# issue: #N` satırı issue'yu adlandırır. "Mutation exclusions match
  their mutants" işi issue kapalıysa ya da yoksa düşer; PR'da, PR o
  issue'yu kapatıyorsa (`Closes #N`) ve kayıt duruyorsa da düşer:
  hatayı düzelten PR kaydı da kaldırır. İş issue'ları iş akışının
  jetonuyla okur; jeton ya da ağ yoksa geçmez, düşer. Denetim kendi
  iş akışındadır (`mutants-exclusions.yml`): PR açıklaması
  düzenlenince de koşar, mutant kapısını yeniden başlatmaz ve
  koşusunu iptal etmez; main'e her push'ta da koşar. Kapı özeti C
  kayıtlarının dışarıda tuttuğu mutantları issue numarasıyla listeler.
- **Temel koşunun belleği.** Her parçanın temel koşusunun derleme ve
  testlerinin en yüksek belleği özetin parça tablosundadır; bekçinin
  sınırının (12 GiB) yarısını aşan uyarı verir. Sınırı aşan mutant
  yakalanmış sayıldığından, sınıra yakın bir temel koşu bir kör noktayı
  gizleyebilir.
- **Hedefli koşuda beklenen sayı.** `mutants.yml`'in hedefli koşusu
  `-f expect=<n>` girdisini alır (`-f re=` ile zorunlu); son liste başka
  sayıda mutant tutuyorsa ilk iş düşer. 43754250315'te regex iki
  mutanttan birini sessizce kaçırmış, koşu yeşil bitmişti.

## [0.1.2] - 2026-11-13

### Behavior changes

- **Davranış değişikliği.** 2¹²⁷ ve üstündeki tam sayı literalleri artık
  değerleriyle yazılır (#207; sessiz yanlış düzeltmesi). 0.1.1'de
  üretici literali `i128`'e çevirirken sığmayanı `i128::MAX`'e
  doyuruyordu: `0x8000_…_0001 as bits<128>` gibi 2¹²⁷ ile 2¹²⁸ - 1
  arasındaki her literal (reset değeri, maske, karşılaştırma; `bits<256>`
  bağlamında da) `128'h7FFF…FFFF` olarak yazılıyordu. Değişen çıktı
  yalnız bu yanlış derlenen literallerdir; 2¹²⁷'nin altındaki
  literallerin yazımı aynı kalır. Aynı doyurma generic argümanda da vardı
  (`const K: uint<128>` parametreli `G`'nin
  `G<0x8000_0000_0000_0000_0000_0000_0000_0001>` örneği, yani 2¹²⁷ + 1,
  gövdede 2¹²⁷ - 1 oluyordu), kalktı. Sabit
  değerlendirici de literali artık sarmaz: `const` ifadesinde i128'e
  sığmayan literal (2¹²⁷ ve üstü) E2022'dir; önceden -1'e ya da
  i128'in en küçük değerine sarılıyor, derleme zamanı başka bir değer
  görüyordu: `const K : u64 = 0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF /
  0x1_0000_0000_0000_0001` (2¹²⁸ - 1 bölü 2⁶⁴ + 1) derleme zamanında 0
  çıkıyor, `volt build` nedenini söylemeyen bir E0003 ile duruyordu.
  -2¹²⁷ ise i128'in aralığındadır, artık E2022 vermez; onu kullanan
  sabit SV'ye yazıldığı yerde E0003 almaya devam eder. 128 bitten geniş
  literal önceden de E0005'ti, öyle kalır. 128 bitten geniş işaretli bağlamdaki literal
  (`-(a * b) > -0x8000_0000_0000_0000_0000_0000_0000_0000`, yani -2¹²⁷;
  a, b : i64, i129 bağlam) 0.1.1'de -(2¹²⁷ - 1) olarak yazılıyor, hata
  ayıklama derlemesinde derleyiciyi çökertiyordu (`attempt to shift left
  with overflow`); artık doğru yazılır.
- **Davranış değişikliği.** Beklenen tipine sığmayan negatif literal
  artık E2010 verir (#213; sessiz yanlış düzeltmesi). `-<literal>` çıplak
  literal gibi denetlenir: 0.1.1'de `b : i8 = -129` `8'sh7F` (+127),
  `i < -500` (`i : i8`) `i < 12`, `reg r : i8 = -200` +56, `const K : i4 =
  -9` +7, `i + -300` `i - 44`, `a : u8 = -1` 255 olarak, `match`'te
  `-5 =>` (`i3`) `i == 3` olarak derleniyordu. -2¹²⁷ i128'in en küçük
  değeridir, i64'e sığmaz: E2010. Sığan negatif literallerin çıktısı
  değişmez.
- **Davranış değişikliği.** 127 bit ve üstü bağlamda da literal
  ifadesi beklenen tipe sığmalıdır, sığmazsa E2010 (#272; sessiz yanlış
  düzeltmesi). 0.1.1'de bu genişliklerde aralık denetimi yoktu:
  `a * b == -1` (a, b : u64, u128 bağlam) hatasız derleniyor, `-128'd1`
  yani 2¹²⁸ - 1 ile karşılaştırıyordu.
- **Davranış değişikliği.** Const generic argüman parametrenin tipine
  sığmalıdır, sığmazsa E2010 (#262; sessiz yanlış düzeltmesi). 0.1.1'de
  `G<0xFFFF_FFFF_FFFF_FFFF_FFFF>` (`const K: u64`) kabul ediliyor, donanım
  80 bitlik değer görüyordu. Denetim `uN`, `iN` ve `uint<W>`/`sint<W>`
  parametrelerindedir; W literal ya da önceki bir const parametredir
  (`<const W: u32, const K: uint<W>>` için `G<4, 16>` E2010).
- **Davranış değişikliği.** Pipeline aşama uzaklığı (`stage(+K)`) her
  tam sayı literali gibi okunur: `stage(-0x1)` artık `stage(-1)`'dir
  (#263). 0.1.1'de yalnız ondalık `i64` okunuyor, gerisi `i64::MAX`
  oluyordu: `stage(-0x1)` E5012 alıyor, `stage(+0x1)` ve i64'ten büyük
  uzaklık derleyiciyi çökertiyordu (hata ayıklama derlemesi). Hiçbir
  aşamaya düşmeyen uzaklık E5012'dir.
- **Davranış değişikliği.** Hedefine sığmayan soneksiz literalin `as`
  dönüşümü artık W2010 uyarısı verir (#207, ADR-0115). `0x1FF as bits<8>`
  ve `300 as u8` 0.1.1'de de hedefin alt bitlerine kesiliyordu (`8'hFF`,
  `8'h2C`), ama uyarısız. Üretilen SV değişmez; sığan literal (ör.
  `0x8000_…_0001 as bits<128>`) uyarı almaz. Parantezli negatif literalin
  dönüşümü (`(-128) as i8`, `(-1) as u8`) 0.1.1'de E2005 alıyordu; artık
  derlenir ve hedefin bit örüntüsünü taşır (−128 → `8'sh80`, `(-1) as u8`
  → 255 ve W2010). Parantezsiz `-1 as u8`, `-(1 as u8)`'dir (E2002).
- **Davranış değişikliği.** Generic bir modülün generic argümansız
  örneği artık E2003 verir (#249; sessiz yanlış düzeltmesi). Generic
  parametrelerin varsayılan değeri yoktur; `let q = M_1 { x: x }` (şablon
  `M_1<const C: u32>`) 0.1.1'de kabul ediliyor, `volt build` 0 ile çıkıyor
  ve hiç üretilmeyen `M_1` modülünü örnekleyen bir `Top.sv` yazıyordu; tek
  tanı yanıltıcı bir W1006'ydı ("`M_1` hiç örneklenmiyor"). Başka bir
  açılım aynı adı kurmuşsa (`M<1>` → `M_1`) örnek sessizce o açılımın
  gövdesine bağlanıyor, `x ^ C` yerine `x + 1` hesaplıyordu. Tanı
  parametreleri adlarıyla söyler; çözüm argümanları yazmaktır
  (`M_1<8> { x: x }`). Generic olmayan modüllerin argümansız örnekleri
  değişmez.
- **Davranış değişikliği.** Bir birimin iki modül adı yalnız harf
  büyüklüğüyle ayrılırsa artık E1003 verilir (#250; sessiz yanlış
  düzeltmesi). Her modül adını taşıyan dosyalara yazılır; SVA dosyası ve
  denetleyicisi adın küçük harflisini kullanır. 0.1.1'de `module Foo` ile
  `module foo` (ya da `M<8>`'in kurduğu `M_8` ile `module m_8`) her
  işletim sisteminde tek `formal/foo.sva` yazıyor, bir modülün kontratları
  `--emit sva` çıktısından sessizce düşüyordu; Windows ve macOS'ta
  `rtl/Foo.sv`, `constraints/Foo.sdc` ve `constraints/Foo.xdc` de tek
  dosyaydı ve bir modülün SystemVerilog'u kayboluyordu. Kural kullanıcı
  modüllerini, hiç örneklenmeyen generic modülleri ve generic örneklerin
  ürettiği adları kapsar; örneklenen generic modülün kendi adı dosya
  yazmadığı için sayılmaz. Çözüm modüllerden birini yeniden
  adlandırmaktır (Volt üretilen adı kendiliğinden değiştirmez). Adları
  harf büyüklüğünden fazlasıyla ayrılan tasarımların çıktısı değişmez.
- **Davranış değişikliği.** İki farklı generic modül aynı SystemVerilog
  modül adını kurarsa artık E1003 verilir (#205; sessiz yanlış
  düzeltmesi). Generic örnek `<modül>_<argüman değerleri>` adını alır;
  0.1.1'de `M<1, 8>` ve `M_1<8>` ikisi de `M_1_8` oluyor, yalnız
  `M_1_8.sv` (M'nin gövdesi) yazılıyor ve ikinci örnek de bu gövdeye
  bağlanıyordu: `M_1<8>` örneği `x ^ 8` yerine `x + 1` hesaplıyordu. Tek
  tanı yanıltıcı bir W1006'ydı ("`M_1` hiç örneklenmiyor"). Daha önce
  böyle yanlış derlenen tasarımlar artık reddedilir; tanı iki örneği ve
  iki generic modülü gösterir. Çözüm modüllerden birinin adını
  değiştirmektir (Volt üretilen adı kendiliğinden değiştirmez). Çakışma
  içermeyen tasarımların ürettiği SystemVerilog değişmez.
- **Davranış değişikliği.** Bir uyarı artık ardından gelen hatayı yutmaz
  (#206; sessiz yanlış düzeltmesi). 0.1.1'de ayrıştırıcının kaskad
  bastırma penceresini uyarılar da (W0010, W0020) açıyordu: uyarıdan bir
  iki token sonraki hata raporlanmıyor, hatalı kaynak çıkış 0 ile kabul
  ediliyordu. `r = a & b | c )` satırındaki fazladan `)` E0001 almıyor ve
  sonraki `invariant` üretilen `.sva`'ya girmiyordu; W0010'lu bir satırın
  ardından iki noktası eksik yazılan `invariant cnt < 200` sessizce
  düşüyordu. Dosyanın son deyimindeki bir uyarı `@mmio` desugar'ının
  bütün hatalarını yutuyor, geçersiz register'lar RTL'den ve sürücülerden
  kayboluyordu; pipeline'ın son deyimindeki bir uyarı geçersiz bir
  `stall`'ın E5013'ünü yutuyor, stall mantığı hiç üretilmiyordu. Alan
  tanımındaki `frequency = 100mhz` (doğru yazımı `100.mhz`) W0020
  "unknown domain key: 'mhz'" ile kabul ediliyor, frekans 100 Hz
  okunuyor ve SDC'ye `create_clock -period 10000000.000` yazılıyordu
  (#223); artık W0020'nin ardından E0001 alır. Bu kaynaklar artık hatanın kendi koduyla reddedilir (E0001, E0015, E5013
  ...). Aynı `@mmio` modülündeki ya da aynı pipeline'daki birden çok
  desugar hatası artık hepsi raporlanır; önce ilki görünüyor, gerisi
  yutuluyordu. Hatasız kaynakların ürettiği SystemVerilog değişmez.
- **Davranış değişikliği.** Kısaltılmış alan ve port yazımı (`S { x }`,
  `Inst { x }`) artık uzun biçimiyle (`S { x: x }`, `Inst { x: x }`)
  aynı denetimlerden geçer (#204; sessiz yanlış düzeltmesi). 0.1.1'de
  değeri yazılmamış alan tip, saat alanı, güven, el sıkışma ve zamanlama
  denetimlerinin hepsinde atlanıyordu: `o = S { a }` (16 bitlik `a`, 8
  bitlik alan) hatasız derleniyor, `let w = Flag { fast_flag }` ile
  `slow_flag = w.fast_flag` senkronizörsüz bir alan geçişi üretiyordu.
  Kısaltmayla yazılmış ve bu denetimleri atlayan tasarımlar artık
  reddedilir: E2001/E2002/E2003 (tip ve genişlik), E3001 (saat alanı),
  E3009 (güven), E4007 (el sıkışma), E5010 (zamanlama). Çözüm hatanın
  söylediği düzeltmedir (`sync()`, `declassify()`, açık dönüşüm ya da
  `valid`'i register'da üretmek); kısayolun kendisi değişmez. Temiz
  tasarımların ürettiği SystemVerilog değişmez.
- **Davranış değişikliği.** Saatsiz bir modül ya da saatsiz bir `extern`
  üzerinden başka bir saat alanına geçen kombinasyonel yol artık E3001
  alır (#189, ADR-0114; sessiz yanlış düzeltmesi). Saatsiz modülün
  çıkışı, örneklendiği yerde bağlı olduğu girişlerin saat alanını taşır:
  `let p = Pass { a: fast_flag }; slow_flag = p.y` 0.1.1'de hatasız
  derlenip senkronizörsüz bir `assign` üretiyordu. Saatsiz modül iki
  alandan gelen girişleri aynı çıkışta birleştirirse E3001 örneğin
  olduğu yerde verilir, çıkış okunmasa da. Öneri çıkışı önce adlandırır:
  `let p_y_raw = p.y` + `sync(p_y_raw, <saat>)`.
- **Davranış değişikliği.** Saatsiz `extern` için şartname değişti (#189):
  domain-inference.md K8a bu durumu izinliyordu (saatsiz extern portları
  `Timeless`); güvenlik nedeniyle artık gövdesi görünmeyen saatsiz
  extern'in anotasyonsuz her çıkışı her girişine bağlı sayılır
  (en kötü durum, ADR-0114 K4). Bağımsız yolları farklı alanlarda olan
  bir extern'in portlarına `@Alan` anotasyonu yazılır.
- **Davranış değişikliği.** Saatsiz bir `extern`'in bağımsız yolları
  farklı alanlardan beslenirse artık E3001 verilir (#189): 0.1.1'de saatsiz
  extern'in portları `Timeless` sayıldığı için `Bank { a1: fast_in, a2:
  slow_in }` hatasız derleniyordu; şimdi anotasyonsuz her çıkış iki
  girişe de bağlı sayılır ve iki alan aynı çıkışta birleşir (ADR-0114
  K4). Çözüm portlara `@Alan` anotasyonu yazmaktır (`in a1 : bool @Fast`,
  `out y1 : bool @Fast`); saatsiz extern'de anotasyonlu çıkışın
  bağımlılıkları kullanıcının beyanıdır, Volt onları denetlemez;
  anotasyonlu girişe bağlanan değer denetlenir.
- **Davranış değişikliği.** Saatsiz bir Volt modülünün `@Alan` anotasyonlu
  çıkışına bağlı olduğu girişten başka bir alanın değeri ulaşırsa artık
  örneğin olduğu yerde E3001 verilir (#189, ADR-0114 K8; sessiz yanlış
  düzeltmesi): `out y : bool @Fast` ile `y = a` yazılan saatsiz `P`'nin
  `P { a: slow_flag }` örneği 0.1.1'de hatasız derlenip `@Slow` değeri
  senkronizörsüz `@Fast` tarafa taşıyordu. Denetim deyim sırasına bağlı
  değildir: girişe anotasyonsuz bir `wire` bağlanıp `wire`'ın başka alandan
  sürücüsü örnekten sonra yazılsa da E3001 verilir (o satırda). Öneri,
  girişi örnekten önce çıkışın alanına senkronize eder.
- **Davranış değişikliği.** Alt modül, saatsiz `extern` ve yerleşik
  `EdgeDetect`, `RoundRobinArbiter`, `PriorityArbiter` üzerinden
  `ready`'den `valid`'e giden yol artık E4007 alır (#193, ADR-0114);
  tanının notu yolu örnekle yazar (`tx.valid <- g.y (AndGate: y <- b) <-
  tx_ready`). Saatli `extern` bu denetim için opak kalır (#196).
  Saatsiz extern'in en kötü durum varsayımı gerçekte olmayan bir yolu
  gösterse de yol E4007'dir; tanının notu yolun bu varsayıma dayandığını
  söyler, çözüm `valid`'i register'da üretmektir. `@no_protocol_check`
  E4007'yi etkilemez (yalnız portun otomatik protokol kontratlarını
  kapatır); bu sürümde varsayımsal yol için kaçış yolu yok, açık
  bağımlılık bildirimi v0.2.0'da.
- **Davranış değişikliği.** Bir atamanın hedef indeksi (`y[sel] = d`,
  `y[sel +: 2] = d`) artık modül özetinde ve E4007 grafında işlenendir:
  `sel` değişince `d`'yi taşıyan bit değişir, `y` `sel`'e de
  kombinasyonel bağlıdır (domain-inference.md K5). Saatsiz bir alt
  modülün böyle sürülen çıkışı indeksin alanını da taşır (E3001, #189
  ile aynı sessiz yanlış). E4007 tarafındaki açık 0.1.1'de de vardı:
  `ready`, `valid`'e giden yolda yalnız bir hedef indeksi olarak
  okunuyorsa (`vv[tx.ready as u1] = valid_r; tx.valid = vv[1]`) tanı
  yoktu; artık E4007.
- Depodaki tasarımların, kitabın ve tohumlanmış hata derleminin temiz
  tasarımlarının hiçbiri yeni tanı almıyor (ölçüm PR açıklamasında).
- **Davranış değişikliği.** Yeni uyarı W2016 (#266'nın geçici uyarısı;
  ADR-0116): `+`, `-` ya da `*`'nın işleneni, doğal genişliği işlemin
  yapıldığı genişlikten (esnek aralıkların kesişiminin üst ucu + 1, `*`
  için iki katı; type-inference.md §3.3, ADR-0025) geniş bir aritmetik
  değerse ve kesme okunan değeri değiştirebiliyorsa, ör. `p = a * b - a
  == -1048576` (a, b : i32) içinde `a * b`: "this operand of '-' is cut
  to 33 bits before the operation (its natural width is 64); the rule
  changes in v0.2.0 (#266)". Bugün bu ifade 33 bitte hesaplanır ve a = b
  = 2²⁰ için yanlış sonuç verir. Uyarı reddetmez; kural ve üretilen SV
  değişmez; bu işlemlerin değeri v0.2.0'da değişir. Yardım satırı ara
  sonucu genişliği açık bir `let`'e almayı gösterir (`let d : i64 = a *
  b - a`); i64/u64 çarpımında henüz yeterince geniş tip yoktur ve yardım
  bunu söyler. Uyarı almayanlar: bildirilmiş genişliğe atanan sonuç
  (biriktirici deseni `acc <= acc + a * b`), değeri işlem genişliğine
  sığan sonuç (modül düzeyi `for`'un dizinleri), W2015'li bölmenin ya da
  daraltan `as`'ın okuduğu sonuç (bu yerlerde W2015 ya da W2010 tek
  uyarıdır). Depodaki 785 `.volt` dosyası ve 30 kitap bloğunun hiçbiri
  W2016 almıyor. Uyarıları hata sayan derlemeler (CI betikleri) düşebilir.

### Belgeler

- Kitabın "Limitations" sayfası: `+`, `-` ve `*`'nın işleneni işlem
  genişliğine kesilir; kural v0.2.0'da değişir, o zamana kadar W2016
  (#266, ADR-0116). ADR durum sözlüğüne `Önerildi` eklendi (bakımcının
  onayını bekleyen karar; `docs/adr/README.md`, tutarlılık kontrolü 9).

- Kitabın "Limitations" sayfası (ADR-0114): `Handshake<T>` denetimi alt
  modüllerin içinden geçer, saatli `extern`'ün içine bakmaz (#196);
  alt modül bağımlılıkları bit düzeyinde değil port düzeyinde izlenir.

- Kitabın "Limitations" sayfası: güç alanı anahtarları (`voltage`,
  `always_on`, `retention`, `isolation`) ayrılmış sözcüktür ve E0003
  alır, E3006–E3008 hiç üretilmez; `Handshake<T>` denetimi (E4007) bir
  alt modülün içinden geçen `valid` → `ready` yolunu izlemez (ADR-0050).
  Yol haritası aynı notu taşır; `docs/design/` altındaki iki plan belgesi
  güç alanını uygulanmış gibi anlatan yerlerde durum notu aldı.

### Tests

- W2016 (ADR-0116, #266): `arith_cut_warning_tests` #266'nın i32 örneğini
  (uyarı), `let d : i64` ikizini (uyarı yok), i64 örneğini (kaçınma yolu
  olmadığını söyleyen yardım), bölme ve dönüşüm ikizlerini (W2015 ya da
  W2010 ile aynı yerde çift uyarı yok), atanan ve itilen sonuçları ve
  depodaki her `.volt` dosyasını (W2016 yok) denetler; Verilator davranış
  testi uyarılı biçimin bugünkü kuralın değerini (a = b = 2²⁰ için
  -2²⁰), `let`'li biçimin gerçek değeri (2⁴⁰ - 2²⁰) verdiğini gösterir.
  `arith_cut_property_tests` susturma kuralının sağlamlığını rastgele
  sınar: derleyiciden bağımsız bir model, uyarının çıkmadığı her programda
  kesilmiş ve kesilmemiş işlenenle hesabın aynı sonucu verdiğini, uyarı
  çıkan programlarda farkın gerçekten bulunduğunu denetler (atama,
  karşılaştırma, dönüşüm, bölme; bağlam başına 4000 program, her birinde
  48 rastgele girdi; girişleri toplam 12 bit ya da daha az olan
  programlarda bütün girdiler). `arith_cut_precision_tests` susturma
  kurallarının sınırlarını sınar (döngü değişkeninin aralığı, işaretli ve
  işaretsiz sınır, boş döngü, kesen düğüm, bölme ve aynı genişliğe `as`);
  hedefli mutasyon koşusunun 23 B mutantını yakalar. Yeni
  `tests/ui/fail/274` ve `tests/ui/pass/153`.

- Tohumlanmış hata testi (ADR-0113, #190): `seeded_bug_tests` örneklerin,
  kitabın ve fikstürlerin temiz derlenen her tasarımına tek noktalı
  tehlike mutasyonları uygular (`sync()`'i kaldırmak, register'ı başka
  saate taşımak, ham reset'i kaldırmak, `declassify`'ı kaldırmak, …) ve
  güvenlik denetimlerinin onları şartnamenin verdiği kodla reddettiğini,
  tehlikeli görünen ama güvenli değişikliklerde ise sustuğunu denetler.
  Beklenen kodlar şartnameden elle belirlenir; kaçırılan mutantlar issue
  numaralarıyla katı bir listededir (bugün bir tane: saatsiz bir alt
  modül üzerinden geçen CDC, #189). `cargo test` içinde araçsız koşar.
- Tohumlanmış hata testine örnek sınırı türleri (#189, #193): saatsiz alt
  modülde iki alanın birleşmesi, iç içe saatsiz modül ve saatsiz extern
  üzerinden geçen CDC; saatsiz ve saatli alt modül, `for` içindeki örnek,
  saatsiz extern, `EdgeDetect`, `PriorityArbiter` ve `RoundRobinArbiter`
  üzerinden `ready`'den `valid`'e giden yol. Derleyici bugün bunların
  onunu da kaçırıyor; hepsi issue numaralarıyla bilinen açıklar
  listesinde. Güvenli ikizleri (bağımsız iki yol, sabit çıkış, `sync()`
  ile köprülenen saatsiz çıkış, anotasyonlu saatsiz extern, register'lı
  alt modül çıkışı, FIFO boşaltma deseni) tanı üretmemeli.
- Modül özeti (ADR-0114): yukarıdaki on bir bilinen açık kapandı, liste
  boş. Yeni `tests/ui` dosyaları (fail 246–255, pass 141–146, 148 ve
  149), altı öneri gidiş-dönüş fikstürü, `module_summary_tests` (tanı notları,
  `@no_protocol_check`'in E4007'yi etkilemediği, saatsiz çocuğun `comb`,
  `if` ve `match` bloklarından geçen değer) ve `builtin_summary_tests`: yerleşik
  primitif özet tablosunun her satırı primitifin ürettiği SystemVerilog'un
  Yosys ile kombinasyonel yol analizine karşı denetlenir (araçlı işte).
  Modül özeti dosyaları mutasyon testinin kapsamında (ADR-0109); hedefli
  koşunun kaçırdığı dokuz mutantın sekizi testle yakalanır, biri
  erişilemez koddadır ve gerekçesiyle dışlanır. Beş dosyanın tamamını
  deneyen koşuda (228 mutant) kaçan 24 mutantın 21'i yeni testlerle
  yakalanır: yerleşik primitiflerin E2025, E2008 ve E2003 iletileri ve
  yardımları iki dilde (`builtin_param_diag_tests`); sabit ya da hatalı
  sürücünün kısıtsız teli bir alana bağlamaması (K6); koşullu atamada
  kaynak etiketinin yeri; E3016'nın çocuğun saat bağlamasında, E3014
  iletisinin sembolik alanı adlandırması; bağlanmamış saatte port
  alanları; aynı alanda iki anotasyonlu girişte birleşme önerisi. Üçü
  erişilemez koddadır ve gerekçesiyle dışlanır (ADR-0109 eki).
- PR incelemesinin bulguları (ADR-0114): tohumlanmış hata derlemine üç
  tür ve iki güvenli ikiz (saatsiz çocukta hedef indeksi, anotasyonlu
  çıkışın sonradan yazılan sürücüsü, `valid`'e giden yolda hedef
  indeksi); örnek zincirinde her (örnek, çıkış) çiftinin bir kez
  açıldığını sayıyla denetleyen birim testi (zamana bakmaz);
  `type Clk = clock` ile saatli extern'in E4007'de opak kaldığı
  `tests/ui/pass/149`; birleşmede anotasyonlu girişin alanına
  senkronize eden öneri fikstürü.

## [0.1.1] - 2026-11-08

### Behavior changes

- **Davranış değişikliği.** Satır içi açılan bir `fn`'in tipsiz `let`'i,
  çağrı `comb` içinde (ya da başka bir ikame konumunda: blok içi `for`,
  kontrat, reg başlangıcı) olduğunda da esnek genişliğini korur (#132;
  type-inference.md §3.3, ADR-0025, ADR-0081 Karar 12.2). `let`'i
  kullanan işlem, modül düzeyindeki çağrıda olduğu gibi aralıkların
  kesişiminde yapılır: `fn g(a: u8, b: u8, c: u8) -> u9 { let s = a + b;
  (s | c) + c }`, a = b = c = 255 iken `comb { x = g(a, b, c) }` 0.1.0'da
  254 veriyordu (`s | c` 9 bitte, 511), modül düzeyindeki `y = g(a, b, c)`
  510; şimdi ikisi de 510. Aynı sınıfın bir kısmı Verilator WIDTH
  uyarısıyla `volt test`'i durduruyordu (`(s | c) as u16`, `(s ^ ~c) as
  u14`); o tasarımlar artık simüle olur. Yükseltme: `comb` içinden çağrılan
  ve tipsiz `let`'ini dar bir işlemde kullanan `fn`'lerin SV'si değişir.
- **Davranış değişikliği.** Ayrıştırıcının ad çözümünden önce koşan
  adımları dosya görünürlüğünü çözücüyle aynı kuralla uygular (#139;
  name-resolution.md §3.3; ADR-0042 §3 ve eki "Ayrıştırıcının birim sonu
  adımları dosya görünürlüğünü izler"). Başka dosyanın `use` ile
  getirilmemiş ya da `pub` olmayan const'u modül düzeyi `for` sınırında,
  bundle dizisinin uzunluğunda ve indeksinde, struct'u bundle tipi ya da
  `Handshake` payload'ı olarak artık E1001 verir: 0.1.0 onu sessizce
  okuyordu (`y = rx[K].data` başka dosyanın private `K = 1`'iyle
  `rx_1_data`'yı seçiyor, `for` onunla açılıyor, port açılıyordu). Glob
  (`use a::*`) private öğeyi getirmez. Generic modülün gövdesi
  tanımlandığı dosyada çözülür: örnekleyen dosyanın private const'u
  orada E1001. `use a::X as J` ile getirilen const ve bundle tipi
  bu konumlarda artık çözülür (0.1.0'da E2008, E2021 ya da E4001). Döngü
  değişkeni başka dosyanın görünmeyen adıyla aynıysa W1002 verilmez.
  0.1.0'da derlenen bir tasarım şimdi E1001 veriyorsa üretilen SV başka
  dosyanın görünmemesi gereken değerini kullanıyordu.

  0.1.0'dan yükseltirken: yeni bir E1001, adı kullanan dosyanın onu
  görmediğini söyler; adı tanımlayan dosyada `pub` yapın ve kullanan
  dosyaya `use paket::Ad;` ekleyin.
- **Davranış değişikliği.** Ayrıştırıcının ad eşleyen öteki adımlarında
  da ad kapsam zincirinde çözülür (#136, #137, #138; name-resolution.md
  §2, §4, §6; ADR-0081 eki "Ayrıştırıcının öteki adımları da kapsam
  zincirinden geçer"). Bir blok `let`'i ya da döngü değişkeni bundle
  portunu, çift yönlü portu, `@mmio` tutamacı `regs`'i ya da pipeline
  aşama değerini gölgelediğinde kullanım artık yereli okur. Üretilen SV
  değişir (#137): `let tx : Flags = …` sonrası `tx.fired` 0.1.0'da
  portun `tx_valid && tx_ready`'siydi, şimdi yerelin alanı; `let dq : St
  = …` sonrası `dq.released` `!dq_oe` değil yerelin alanı; `let regs :
  Regs = …` sonrası `regs.control.enable` register haritası değil
  yerelin alanı; aşamadaki `for a in 0..2 { r[a] <= x }` 0.1.0'da iki
  kez `r[a_a_r]`'ye yazıyordu, şimdi `r[0]` ve `r[1]`'e. Bundle dizisinin
  indeksi ve uzunluğu kullanıldığı yerde değerlendirilir (#136): kök
  const'u gölgeleyen port, modül `let`'i, blok `let`'i ya da döngü
  değişkeni artık E2008 verir (0.1.0 kök const'u okuyup `rx[0]`'ı
  seçiyordu). Çıkarılan sözleşme değişir (#138): sınırı ya da sabit
  yazması bir blok `let`'i olan sayaç ve FSM artık sözleşme almaz; 0.1.0
  `let`'i gölgelediği kök const sanıp tasarımda doğru olmayan bir
  `invariant` (`volt test`'te ihlal, `volt verify`'da karşı örnek) ya da
  hiç olmayan bir geçişin kapsam ölçüsünü üretiyordu. FSM register'ını
  gölgeleyen enum tipli yerelin `match`'i (`comb { let st : Color = c;
  match st { … } }`) artık FSM'i düşürmez: 0.1.0 o `match`'i register'ın
  sanıp geçiş kapsam ölçülerinin hiçbirini üretmiyordu. Önceden reddedilen
  girdiler derlenir (pipeline'ın modül düzeyi `comb`'undaki yerel `let`,
  aşama değeriyle aynı adda olunca E5012 veriyordu); bundle portunu ya da
  `regs`'i gölgeleyen yerel yeni bir W1002 alır, bundle portunu
  gölgeleyen `u8` yerelin alanına erişim artık E2003, `inout` portu
  gölgeleyen yerelde `dq.drive(v)` E0001, yerelin `regs` alanına yazma
  E4006 yerine E4001 verir.

  0.1.0'dan yükseltirken: bir port, tutamaç, aşama değeri ya da kök
  const'la aynı adı bir blokta yeniden kullanan tasarımın SV'si ve
  çıkarılan sözleşmeleri değişebilir; yeni W1002 uyarıları ve E2008
  hataları bu yerleri gösterir.
- **Davranış değişikliği.** Yalnız literal içeren aritmetik (iki literal,
  generic parametre, `comb` içi `for` değişkeni) derleme anında tam
  değeriyle hesaplanır ve SystemVerilog'a tek bir literal olarak yazılır
  (#144; type-inference.md §3.3, §4; const-eval.md §1, §4). 0.1.0 her
  literali bağlamın genişliğine kesip işlemi SV'ye bırakıyordu: `y : u2 =
  7 / 3` 0.1.0'da `2'h3 / 2'd3` (1) yazıyordu, şimdi `2'd2`; `x == 7 / 3`
  ve `x < 5 % 3` da yanlış sağ yanla karşılaştırılıyordu. Sonucu hedefe
  sığmayan literal aritmetiği artık E2010 verir (`y : u2 = 5 + 2`,
  `const X : u8 = 200 + 100`, `x < 3 - 1` x : u1 iken; 0.1.0 sessizce
  sarıyordu), sıfıra bölme ve sıfıra göre kalan E2023 verir
  (`7 / 0`, `5 % (2 - 2)`); `comb` içi `for` değişkeni hedefe sığmazsa da
  E2010 (`ys[i] = i` ile i hedefin aralığını aşarken; iç içe döngülerde
  her bileşim denetlenir, #152; ağacın derinliğinden bağımsız, #153).
  0.1.0'dan yükselten kullanıcı için: derleme yeni bir E2010 ya da E2023
  veriyorsa o satırın 0.1.0'daki SV'si zaten yanlış değeri hesaplıyordu.
- **Davranış değişikliği.** `volt test`, `volt run` ve `volt test
  --waves` Verilator'ı artık `-fno-dfg` ile çalıştırır, yerelde de Docker
  arka ucunda da: Verilator 5.052'nin DFG eniyileyicisi doğru
  SystemVerilog'u yanlış derleyip simülasyonda yanlış değer basabiliyor
  (#148). Ölçülen maliyet gürültü düzeyinde: `examples/`'ın
  dokuz test dosyası ve kitabın testleri toplamda %−0,5 (ADR-0107, "Ek:
  DFG kapalı"). Üretilen SV değişmez; Verilator'ı
  üretilen SV üzerinde kendisi çalıştıran kullanıcı da `-fno-dfg`
  eklemelidir.
- **Davranış değişikliği.** Generic modülün ve modül düzeyi `for`'un
  gövdesinde ad, ayrıştırıcının ikamesinde de kapsam zincirinde çözülür
  (#130; name-resolution.md §2, §6; ADR-0081 eki). Generic parametreyi ya
  da döngü değişkenini gölgeleyen iç bildirim (blok `let`'i, `comb` içi ya
  da iç içe `for`, döngü gövdesinin `let`'i) artık literale ikame edilmez;
  kullanım iç bildirimi okur. Üretilen SV değişir: `G<3>` içinde `comb {
  let N = s  y = N }` 0.1.0'da `y = 3` yazıyordu, şimdi `y = s`; `for i in
  0..1 { let i = s  y = i }` 0.1.0'da `y = 0`, şimdi `y = s`. Önceden
  reddedilen girdiler derlenir (`comb { for N in 0..2 { ys[N] = N } }`
  generic `N`'li modülde E2006 veriyordu; kısaltılmış bağlama `P { i }`
  E1001 veriyordu).
- **Davranış değişikliği.** Yeni W1002 uyarıları (#130): modül düzeyi `for`'un
  değişkeni bir kök öğeyi, portu, modül sinyalini ya da generic
  parametreyi gölgelediğinde; döngü gövdesinin `let`'i döngü değişkenini,
  kök öğeyi ya da dış gövdenin `let`'ini gölgelediğinde; örneklenen generic
  modülde generic parametre bir kök öğeyi gölgelediğinde (#122 kararı) ve
  blok `let`'i ya da `comb` içi döngü değişkeni generic parametreyi
  gölgelediğinde. Uyarıları hata sayan derlemeler (CI betikleri)
  düşebilir.
- **Davranış değişikliği.** Önceden kabul edilen bazı girdiler artık
  reddedilir (#130): generic parametreyle aynı adlı port ya da modül `let`'i
  E1003; desende modül düzeyi döngü değişkeni E1015; generic parametreyi
  gölgeleyen blok `let`'i desende E1015, tip genişliğinde (`uint<N>`)
  E2005; döngü gövdesinin `let`'i generic argümanda (`W<i>`) E2008, tip
  genişliğinde E2021; kök const'u gölgeleyen port ya da modül sinyali
  modül düzeyi `for` sınırında E2021. Bunların hepsinde 0.1.0'ın çıktısı
  gölgelenen değeri (generic'in ya da döngünün literalini, kök const'u)
  kullanıyordu.

  0.1.0'dan yükseltirken: generic parametreyle ya da modül düzeyi döngü
  değişkeniyle aynı adı içeride yeniden kullanan bir tasarımın SV'si
  değişebilir; yeni W1002 uyarıları bu yerleri gösterir.
- **Davranış değişikliği.** Bir ad, üretilen SystemVerilog'da da
  şartnamenin kapsam zinciriyle çözülür (#128, name-resolution.md §2, §6;
  ADR-0081 Karar 12.1). Satır içi açılan bir `fn`'in gövdesindeki const,
  çağrı aynı adlı bir döngü değişkeninin içindeyse artık o değişkenin
  değerini almaz: `fn pick(x: [u8; 4]) -> u8 { x[I] }` (`const I = 1`),
  `for I in 0..4 { ys[I] = pick(xs) }` içinde 0.1.0'da `ys[k] = xs[k]`
  üretiyordu, şimdi `ys[k] = xs[1]`. Aynı düzeltme şunları da değiştirir:
  gövdedeki const parça seçimi başlangıcında, aralık sınırında, iç içe
  açılımda ve `match` deseninde; gövdenin tip genişliği (`uint<W>`) ve
  dizi sabiti (`T[i]`) çağıranın aynı adlı adıyla artık E2005 vermez; bir
  const'un değeri (`const J = I + 1`) kullanıldığı döngünün `I`'sıyla
  değişmez; blok `let`'i ve döngü değişkeni dıştaki aynı adı hesaplanan
  indekste ve değer konumunda da gölgeler (`for i in 0..4 { zs[i] = i }`
  aynı adlı bir port varken portu değil `k`'yi yazar). Yükseltme: bir
  `fn` gövdesindeki ya da const değerindeki adla aynı adı taşıyan bir
  döngü değişkeni, blok `let`'i ya da port kullanan tasarımın SV'si
  değişebilir; derleyicinin verdiği W1002 uyarısı bu yerleri gösterir.
- **Davranış değişikliği.** Bir `match`'in sınananı olan enum tipli const
  zinciri (`const A0 : E = A1`, …) 63 halkadan uzunsa artık E0003 verir;
  önceden katlanıyordu. Üretici sabitleri 64 derinlik sınırıyla
  değerlendirir; u32 zinciri bu sınıra zaten takılıyordu, enum zinciri
  takılmıyordu ve döngüsel zincirde yığın taşıyordu (#128'in PR'ı;
  sınırın kendisi açık: #133). Yükseltme: bu kadar uzun bir zincir
  kısaltılmalı.
- **Davranış değişikliği.** Hiç örneklenmemiş generic modül (şablon) için
  SystemVerilog üretilmez; ana dosyadaki şablon yeni W1006 uyarısını alır
  (#143, ADR-0111): "module 'Fir' is generic and is never instantiated; no
  SystemVerilog is generated for it (parameterized output is planned:
  #171)". 0.1.0 şablonu SV modülü olarak yazıyordu ve gövdesindeki
  generic parametre aynı adlı bir kök const'a çözülüyordu (`const N : u32
  = 7` ile `module Fir<const N: u32> { out y : u8  y = N }` → `Fir.sv`'de
  `assign y = 32'd7;`, Verilator WIDTHTRUNC) ya da SV'de tanımsız ad
  olarak kalıyordu (`assign y = N;`). Örneklenen generic modülün monomorfu
  (`Fir_4.sv`) ve generic olmayan modüller değişmez; `use` ile yüklenen
  dosyanın şablonu uyarı almaz. Yükseltme: `build/rtl/`'de şablonun
  dosyasını bekleyen bir betik onu artık bulamaz; şablonu kullanıldığı
  yerde örnekleyin (`let u = Fir<8> { ... }` `Fir_8.sv`'yi üretir).
  Uyarıları hata sayan derlemeler (CI betikleri) düşebilir.
- **Davranış değişikliği.** Yeni uyarı W2015 (#173, #150'nin geçici
  uyarısı; ADR-0112): `/` ya da `%`'nin işleneni, doğal genişliği bölmenin
  yapıldığı genişlikten (esnek aralıkların kesişimi, type-inference.md
  §3.3) geniş bir aritmetik değerse, ör. `o : u9 = a * b / c + d` (dördü
  u8) içinde `a * b`: "this operand of '/' is cut to 8 bits before the
  division (its natural width is 16); the rule changes in v0.2.0 (#150)".
  Uyarı reddetmez, üretilen SV değişmez; bu bölmelerin değeri v0.2.0'da
  değişebilir. Genişliği iki işlenende de açıkça yazan ifade (`(a * b) as
  u16 / (c as u16)`) uyarı almaz. Literal, const ve aynı genişlikteki atom
  işlenen ile hedefe itilen bölme (`o : u9 = (a + b) / c`) uyarı almaz.
  Uyarıları hata sayan derlemeler (CI betikleri) düşebilir; depodaki
  örneklerin ve testlerin hiçbiri bu uyarıyı almıyor.
- **Davranış değişikliği.** `volt test --watch` koşu sürerken kaydedilen
  dosya için bir yeniden koşu daha yapar (#176); 0.1.0 o kaydı yok sayıp
  eski içeriğin sonucunda bekliyordu. Ayrıntı: aşağıda "Düzeltildi —
  `volt test --watch`".

### Düzeltildi — `volt test --watch` koşu sürerken gelen kaydı kaçırıyordu (#176, 2026-11-08)

- İzleyici değişiklik karşılaştırmasının tabanını koşudan *sonra*
  alıyordu: koşu (derleme, Verilator, simülasyon) sürerken kaydedilen
  dosya tabana karışıyor, yeniden koşu hiç başlamıyordu. Ekranda eski
  içeriğin sonucu kalıyordu ("tests passed" yazabilirdi) ve izleyici bir
  sonraki kayda dek bekliyordu. Taban artık koşudan önce alınır; koşu
  sürerken gelen kayıt koşu biter bitmez yeni bir koşu başlatır. Özetteki
  `waiting for changes in K file(s)` sayısı koşunun başladığı kümeyi
  sayar.
- Bilinen sınır (değişmedi, ADR-0095 §4): kaydın yazımı 250 ms'den uzun
  durursa (yavaş disk) izleyici yarım dosyayı kullanıcının kaydından
  ayıramaz ve onu da koşar; yazım bitince son içerik yeniden koşar, son
  söz son kaydındır.

### Düzeltildi — Üreticinin ad çözümü (#128, 2026-11-05)

- Üretici (volt-sv-emit) adı her yerde kendi sırasıyla metinle arıyordu;
  açılımın hijyen işaretine yalnız bazı yerler bakıyordu. Artık her tek
  parçalı ad `scope.rs`'teki tek çözücüden geçer: blok kapsamları (süreç
  yerelleri ve döngü değişkenleri, iç içe geçme sırasıyla), modül
  kapsamı, kök kapsam. Açılmış fn gövdesinin const'a bağlı yolları, fn
  bildiriminin tip ve desen ifadeleri ve const öğelerinin değerleri kök
  kapsamdadır.
- Enum tipli const zincirinin `match` değerlendirmesi derinlik sınırını
  denetlemiyordu: döngüsel zincirde (`const A : E = B`, `const B : E = A`)
  üretici yığın taşıyordu. `volt check`, `volt build` ve LSP bu girdiyi
  E2020 ile üreticiye varmadan reddettiğinden yalnız kitaplık API'sinden
  erişilebiliyordu.
- Farklı kök nedenli benzer yanlışlar (parser'ın generic ve modül düzeyi
  `for` ikamesi iç gölgelemeyi görmüyor) düzeltilmedi: #130. Fark
  testinin r biçiminin bulduğu, ad hijyeniyle ilgisiz hata (`comb`
  içindeki fn çağrısında tipsiz gövde `let`'i esnek genişliğini kaybediyor)
  düzeltilmedi: #132.

### Düzeltildi — Ayrıştırıcının ikamesi (#130, 2026-11-05)

- Monomorfizasyon ve modül düzeyi `for` açılımı adları metinle ikame
  ediyordu. Artık tek parçalı her ad `parser/mono/scope.rs`'teki kapsam
  zincirinde çözülür (blok, döngü, `match` kolu, modül, kök; bildirim
  sıralı); yalnız generic parametreye, açılan döngü değişkenine ya da
  açılan gövdenin `let`'ine bağlanan ad değişir. Kısaltılmış bağlama
  (`P { i }`), tip konumundaki çıplak parametre ve modül düzeyi `for`'un
  sınırı aynı çözümü kullanır.
- Çözücü monomorfun generic parametrelerini görür (yan tablo
  `mono_generics`): iç gölgeleme W1002, aynı kapsamdaki port E1003,
  parametrenin kök öğeyi gölgelemesi W1002 (#122).
- Ayrıştırıcının başka geçitlerinde bulunan, farklı kök nedenli yanlışlar
  düzeltilmedi: #136, #137, #138, #139, #140, #141 (karar), #143
  (örneklenmemiş generic şablon SV'ye yazılıyor, parametre aynı adlı kök
  const'a çözülüyor), #144 (yalnız literalli aritmetik her literali bağlamın
  genişliğine keserek yazılıyor: `2 / 2` u1'de 0; 0.1.0'da da var).

### Tests

- Fark testinin r biçiminde gövde `let`'i (c biçiminin alt ifadesi fn
  gövdesinin tipsiz `let`'inde) artık varsayılan olarak açık (ADR-0108,
  "Ek: gövde `let`'i varsayılan açık", #132); `VOLT_DIFFTEST_FN_LET=0`
  kapatır. Regresyon kümesine #132'nin iki örneği eklendi (`((p0 + p1) |
  p2) + p2`, biri tel, biri ikame kipinde, elle hesaplanmış değerlerle);
  regresyon örneği C biçiminin çıkaracağı alt ifadenin yolunu
  sabitleyebilir (`Regression::extract`), gövde `let`'i tohumdan bağımsız.
  `inline_flex_let_sim_tests`: aynı `fn` `comb` içinde ve modül düzeyinde
  çağrılır, iki çıkış da elle hesaplanan değeri vermeli (Verilator).
- DFG kapalı (ADR-0107 eki "Ek: DFG kapalı", #148): Volt'un Verilator
  seçenekleri tek yerde (`volt_tools::VERILATOR_BUILD_FLAGS`,
  `-fno-dfg`); `volt test`/`volt run`/`--waves` (yerel ve Docker), fark
  testinin koşucusu (`Tools::verilator_flags`) ve kanarya onu kullanır.
  Her yolun komut satırı kendi testinde denetlenir;
  `verilator_flags_tests` depoda Verilator'ı derleme için çağıran başka
  bir yer açılırsa düşer. İkinci kanarya (`issue148.sv`): #148'in
  tasarımı, elle hesaplanmış değerlerle; 5.052'de bayraksız düşer,
  bayrakla geçer.
- Hakem sürümü sabit (ADR-0107 eki, #145): CI'da simülasyon yapan her iş
  ("Verilator lint", kitabın örnekleri, fark testinin büyük koşusu,
  mutasyon testi) Verilator'ı OSS CAD Suite'in geliştirme derlemesinden
  (5.053 devel) değil, Docker arka ucunun özetle sabitlenmiş
  `verilator/verilator:v5.052` imajından alır; sürüm tek yerde
  (`scripts/ci/verilator.env`), `verilator --version` başka bir şey
  derse iş düşer, bir test CI'ın sürümüyle Docker arka ucununkini
  karşılaştırır. Kanarya testi (`verilator_canary_tests`) #145'in yanlış
  derlemesini yeniden üreten tasarımı elle hesaplanmış değerlerle koşar
  (5.053 devel'de düşer, 5.052'de geçer). 5.052'nin de aynı sınıftan bir
  yanlış derlemesi var (#148, açık).
- `verilator_pin_tests`: CI'ın sabitlediği Verilator ile Docker arka
  ucunun imajı aynı sürüm ve özet.
- Fark testinin r biçimi (ADR-0108 eki): çağıran taraf generic bir
  modüldür; parametreleri kök const'larla ve döngü değişkeniyle aynı adı
  taşır, çağrı ya `comb` içindeki blok `let`'inden ya da modül düzeyi
  `for`'un gövde `let`'inden geçer. Regresyon kümesine #130'un iki örneği
  eklendi (elle hesaplanmış değerlerle).
- Mutasyon kapsamına (ADR-0109) volt-syntax'ın `mono/scope.rs`,
  `mono/clone.rs`, `mono/pattern.rs` dosyaları ve üreticinin `const_array.rs`,
  `enums.rs`, `trit.rs` dosyaları girdi: 1240 mutant, hedefli koşudan
  sonra 7 eşdeğeri gerekçesiyle hariç (1233), tam koşu 20 parça. Hedefli
  koşunun yerine koyma dosyalarındaki 19 kör noktasına test yazıldı.
- Mutasyon testi (ADR-0109): cargo-mutants 27.1.0, kapsam
  `.cargo/mutants.toml`'da (SV ifade üretimi, genişlik ve tür çıkarımı;
  952 mutant, 12 eşdeğeri gerekçesiyle hariç), elle tetiklenen on beş
  parçalı `mutants.yml` iş akışı; parça sayısı ölçülen mutant süresinden
  hesaplanır.
- Hedefli mutasyon koşusu (ADR-0109, "Hedefli koşu"): `mutants.yml`'in
  `re` girdisi yalnız adı eşleşen mutantları dener (alan silme mutantları
  satır diff'iyle süzülür, son liste doğrulanır), `shards` girdisi parça
  sayısını verir; boşsa ADR-0109 §3'ün hesabı. Üreticinin ad çözücüsü
  (`scope.rs`) kapsama girdi.
- Fark testinin r biçimi (ADR-0108, #128): ifade bir `fn` gövdesinde,
  seçim literalleri kök const'larda; çağrı bu const'la aynı adlı döngü
  değişkeninin içinde, çağıranın `let`'i bir const'la aynı adda. Sonuç a
  biçimininkiyle aynı olmalı. Gövdenin `let`'i `VOLT_DIFFTEST_FN_LET=1`
  ile; açıkken ikame kipindeki tipsiz fn `let`'inin hatasını (#132) bulur.
- `uninstantiated_generic_tests` (#143): örneklenmemiş generic modülün
  dosyası yazılmıyor ve W1006 (metni #171'i gösterir) `volt build` ve
  `volt check`'te veriliyor; örneklenen generic modülün monomorfu, generic
  olmayan örneklenmemiş modüller ve kütüphane dosyasındaki şablon
  değişmedi; örneklenen şablonun değeri Verilator'da elle hesaplanan
  değer. `tests/ui/fail/244`, `tests/ui/pass/139`. Şablon kararı
  `crates/volt-sv-emit/src/template.rs`'te; dosya mutasyon kapsamına
  (ADR-0109) girdi.
- `division_cut_warning_tests` (#173): #150'nin durumlarında W2015 var
  (`a * b / c + d`, toplam, `%`, bölen tarafı, işaretli, fark testinin
  bulgusu `p * p / (p & p)`, tipsiz `let`); literal, const, aynı
  genişlikteki atom, itilen bölme ve açık genişlikte yok; `volt check` ve
  `volt build` aynı uyarıları veriyor; depodaki `.volt` dosyalarının
  hiçbirinde (W2015 bekleyen ui/fail 245 dışında) W2015 yok.
  `tests/ui/fail/245`, `tests/ui/pass/140`.
- Fark testi (ADR-0112): koşucu a biçimindeki W2015'i modelin kesilen
  bölme işleneniyle (`tag::DIV_CUT`) karşılaştırır, ayrışma bulgudur;
  özet satırı `difftest: division operand cut (W2015, variant a): model=…
  compiler=… mismatches=…`. `difftest.yml`'in `div_operands` girdisi
  bileşik bölme işlenenlerini açar (`VOLT_DIFFTEST_DIV_OPERANDS`).

## [0.1.0] - 2026-11-04

### Behavior changes

Karşılaştırılacak önceki sürüm yok. Aşağıdakiler, bu sürümden önce
`main`'den derlenmiş Volt'a göre aynı girdinin farklı sonuç verdiği
değişikliklerdir. Tarihli girdilerde davranış değişikliği diye işaretlenen
maddelerin hepsi buraya taşındı (ADR-0100 §3). İngilizce özetleri
`docs/release-notes/v0.1.0.md`'nin "Behavior changes" bölümündedir.

- **Davranış değişikliği.** Genişlik değiştiren `as` dönüşümünün
  SystemVerilog ifadesi hedef tipin işaretini taşır (#115, ADR-0108):
  `a as i16` artık `$signed({{8{a[7]}}, a})`, `(x + y) as u7` (x, y
  işaretli) `$unsigned(7'(...))`. Önceden işaretli hedefe genişletme ve
  daraltma işaretsiz bir birleştirme/dilim, işaretsiz hedefe dönüşüm
  işaretli bir boyut dönüşümüydü: `a as i11 > 880` (a = -1) doğru, `a as
  i50 >> 8` mantıksal kaydırma, `-(a as i4)` yanlış değer veriyordu.
- **Davranış değişikliği.** İşaretli bağlamdaki onaltılık, ikili ve
  sekizli literal işaretli basılır (`50'sh0`, #116); önceden `s > 0x0`
  (s : i50) işaretsiz karşılaştırılıyor, s = -1 için doğru veriyordu.
  Genişliğin en küçük negatif değeri örüntüsüyle yazılır (`8'sh80`,
  `1'sh1`): `-1'sd1` daha geniş bağlamda +1'e dönüyordu (`(a * (-1)) as
  u35`, a : i1 = -1, 1 yerine tüm bitler bir).
- **Davranış değişikliği.** Değeri genişliğe bağlı bir alt ifade daha
  geniş bir SystemVerilog bağlamına doğal genişliğindeki değeriyle girer
  (#117, #106 sınıfı, ADR-0108): işaretsiz çıkarma (`(a - b) + c9`,
  `(x - 4095) * y`), doğal genişlikleri farklı işlenenlerin işlemi
  (`((a + b) | c) + c`), bileşik `as` işleneni (`(a - b) as u16`), aynı
  genişlikte dönüşüm altındaki `~`, kaydırma içindeki `-x`, esnek toplamın
  kaydırması (`(a + b) >> n` taşmayı okur), kaydırma miktarı ve indeks
  (`p << m * k`, `q[i + j +: 16]` doğal genişlikte). Önceden satır içi
  biçim `let`'e çıkarılmış biçimden farklı değer veriyordu: `a`, `b : u8`,
  a = 0, b = 1 için `(a - b) + c9` 1023 + c9, `let s = a - b; s + c9`
  511 + c9. Şimdi ikisi de 511 + c9:
  `10'($unsigned(9'(a) - 9'(b))) + 10'(c9)`.
- **Davranış değişikliği.** `-(-x)` geçerli SystemVerilog üretir (#118,
  ADR-0108): `o = -(-s56)` (s56 : i56) artık `assign o = -(-(58'(s56)));`.
  Önceden `--(58'(s56))` yazılıyordu; `--` SV'de azaltma işlecidir,
  Verilator `ASSIGNIN` hatasıyla reddediyordu.
- **Davranış değişikliği.** Bileşik değerden seçimin seçimi geçerli
  SystemVerilog üretir (#119, ADR-0108): `(q as bits<34>)[28:0][27]`
  artık `1'((29'(q)) >> 27)`, `(v >> k)[69:0][69:0]` artık
  `70'(70'(v >> k))`. Önceden `29'(q)[27]` ve `70'(v >> k)[69:0]`
  yazılıyordu (boyut dönüşümünden seçim); Verilator ve Yosys sözdizimi
  hatası veriyordu.
- **Davranış değişikliği.** 1 bitlik değerden (`u1`, `i1`, `bits<1>`)
  `[0]`, `[0:0]` ve `[0 +: 1]` seçimi tabanın kendisidir (#120,
  ADR-0108): `one[0]` artık `one`, `bit1[0:0]` artık `bit1`; işaretli
  tabanda seçim işaretsizdir (`s[0:0]`, s : i1 → `$unsigned(s)`).
  Önceden skaler `logic`'ten seçim yazılıyordu, Verilator
  reddediyordu.
- **Davranış değişikliği.** Üretilen SystemVerilog Verilator WIDTH
  uyarısı vermez (#123, ADR-0108). Uyarı varsayılan olarak ölümcül
  olduğundan `volt test` geçerli bir tasarımda duruyordu. Değişen
  yazımlar: genişliği tabanın adres genişliğine uymayan değişken indeks
  ve parça seçimi başlangıcı kaydırmaya iner (`x[i]`, x : u15, i : u3 →
  `1'((x) >> i)`; `q[k +: 35]`, q : u51, k : u8 → `35'((q) >> k)`);
  bileşik değerin genişleten dönüşümü hedef genişlikte, atomları açık
  (`(a + b) as i32` → `32'((32'(a) + 32'(b)))`, önce `32'((a + b))`);
  daha geniş hedefteki aynı genişlikte dönüşüm yalıtılır; bağlamdan geniş
  literal kesilmiş örüntüsüyle yazılır (`1'd3` yerine `1'h1`). Değerler
  aynı; yalnız değişken parça seçiminin tabanın dışına taşan bitleri
  (dilde x, ADR-0035) artık 0 okunur.
- **Davranış değişikliği.** Bileşik bir değerden indexed part-select
  (`(a + b)[4 +: 4]`, `(a + b)[i +: 4]`, `-:` biçimleri) geçerli
  SystemVerilog üretir (#112, ADR-0106 §4'ün yöntemi): değer doğal
  genişliğinde hesaplanır ve kesilir, `4'((9'(a) + 9'(b)) >> i)`. Önceden
  `(a + b)[i +: 4]` yazılıyor, `volt build` geçiyor, Verilator ve Yosys
  sözdizimi hatası veriyordu; toplam 8 bitte basıldığı için taşma bitini
  (bit 8) okuyan seçim, bu yazımı kabul eden bir araçta yanlış değer
  okurdu.
- **Davranış değişikliği.** Doğal genişlikleri farklı iki değişkenin
  karşılaştırması yeni **E2031** hatasıdır (ADR-0106, #106): `a`, `b : u3`
  iken `a == b + 1` ve `let s = b + 1; a == s` aynı hatayı verir (önceden
  ilki 3 bitte sararak, ikincisi 4 bitte derleniyordu; b = 7, a = 0 için
  sonuçlar farklıydı). Kontratlarda da geçerli. Bir yan derleme anında
  bilinen ve karşı yana sığan bir sabitse (`r == LIMIT - 1`) hata yok.
  Yardım satırı ve iki öneri her yerde `as` ile: sarma `a == (b + 1)[2:0]
  as u3`, taşmayı tutma `(a as u4) == b + 1`. `examples/riscv_core.volt`
  (iki kontrat), `examples/i2c/i2c_master.volt` ve `volt new --template
  mmio` şablonu sarma biçimine geçti; üretilen donanımın anlamı aynı.
- **Davranış değişikliği.** Kabul edilen karşılaştırma iki yanın doğal
  genişliğinde yapılır (ADR-0106): `c + d == 5` ve `c + d == c + r`
  (`u8`) taşma bitini tutar; `c + d < 300` artık `8'd300` (= 44) değil
  `9'd300` ile karşılaştırılır.
- **Davranış değişikliği.** Bileşik bir değerden bit ya da aralık seçimi
  (`(a + 1)[3:0]`, E2001'in kendi önerisi) geçerli SystemVerilog üretir:
  `4'(9'(a) + 9'd1)`. Önceden `(a + 8'd1)[3:0]` yazılıyor, Verilator ve
  Yosys sözdizimi hatasıyla reddediyordu (ADR-0106 §4).
- **Davranış değişikliği.** Daha geniş bir aritmetik bağlamdaki kaydırma
  ve `~` kendi genişliğinde hesaplanır (ADR-0106 §6): `a : u8` iken
  `let w : u12 = (~a) + 0`, a = 0 için 255 verir (önceden uyarısız 4095;
  üst bitler de çevriliyordu). `let w : u12 = (a << n) + b` ve
  `y = a << n` (y: u12) `volt test`'te Verilator WIDTHEXPAND ile
  duruyordu; artık `12'($unsigned(a << n))` ile 8 bitte kayar. Seçim,
  dönüşüm ve birleştirme daha geniş bağlamda `W'(...)` ile açıkça
  genişletilir.
- **Davranış değişikliği.** Taşma biti bir karşılaştırmada okunan tipsiz
  `let` için yanlış `// carry bit of '...' unused` yorumu ve
  `UNUSEDSIGNAL` susturması üretilen SV'ye basılmaz.
- **Davranış değişikliği.** `volt check` (argümansız, proje kipi)
  `volt test`'in keşfettiği her test dosyasını da denetler — alt dizinler
  dahil, `build/` atlanır — ve her birini `Checking <dosya>` satırıyla
  yazar. Önceden geçen bir proje, test dosyasında hata varsa artık çıkış 1
  verir. (Argümansız check'in test dosyalarını okuması PR #72 ile geldi;
  2026-10-01'den eski ikililerde yoktur.)
- **Davranış değişikliği.** Kardeş `X.volt`'u olmayan `X_test.volt`
  dosyası `volt check`, `volt build` ve editörde `volt test` ile aynı tam
  denetimden geçer: bulunmayan DUT modülü E8501 (önceden yalnız
  `volt test`'te).
- **Davranış değişikliği.** `volt test`'in `Compiling` satırları öneksiz
  göreli yol yazar (`counter_test.volt`, `sim/deep_test.volt`; önceden
  `.\counter_test.volt`).
- **Davranış değişikliği.** Standart kütüphane adını taşıyan
  `extern module` (`EdgeDetect`, `SyncFifo`, `Counter`, ...) ve böyle adlı
  bir Volt modülünün başka bir modülde örneklenmesi yeni **E1016**
  hatasıdır (ADR-0102, #92). Önceden yerine sessizce yerleşik modül
  alınıyordu: `volt build` çıkış 0 ile extern'ün SystemVerilog'unu
  kullanmayan, tanımsız tel okuyan SV yazabiliyor ya da yerleşiğin generic
  argümanını isteyen E0003 ile düşüyordu. Bu adla üst modül (`volt new`
  şablonundaki `Counter`) geçerli kalır.
- **Davranış değişikliği.** Tipsiz literal `let` (`let k = 100`) artık
  derlenir: yalnız W2012 verir ve `i32` tel olur (#80). Önceden aynı satır
  W2012 ve E2005 verip çıkış 1 ile düşüyordu. `i32`'ye sığmayan literal
  (`let k = 5000000000`) açık tipli `let` gibi E2010'dur.
- **Davranış değişikliği.** `volt --version`, argümansız `volt`, üretilen
  SV başlığının `Version:` satırı ve SDC/XDC başlığı derlendiği commit'in
  kısaltmasını da yazar: `volt 0.1.0 (abcdefg)`,
  `// Version: 0.1.0 (abcdefg)` (ADR-0104). Git olmadan ya da sürüm kaynak
  arşivinden derlenen ikili yalnız sürümü yazar; derleme tarihi yazılmaz.
- **Davranış değişikliği.** `--color auto|always|never`, `--no-color` ve
  `VOLT_COLOR` her komutta geçerlidir ve hata/uyarı tanılarını
  renklendirir (cli-contract.md §3, #95). Önceden `volt check --color`
  "unexpected argument" ile çıkış 2 veriyordu ve tanılar hiç
  renklenmiyordu; terminalde tanılar artık varsayılan olarak renklidir
  (terminal değilse, `NO_COLOR` ya da `CI` ayarlıysa renksiz).
  `volt explain`'e özel `--color` genel bayrağa taşındı (yazımı aynı).
- **Davranış değişikliği.** Yeni **W3011** (ADR-0103, #93, 2026-10-06):
  ham reset portu (`in rst : reset(...)`) modülün register'larına bırakma
  senkronizörüyle giderken aynı port bir extern örneğine bağlanırsa uyarı.
  Çıktı değişmez; extern ham reset'i almaya devam eder. Senkronize
  kopyanın extern'e verilmesi v0.2'de ayrı karar;
  `book/src/limitations.md`'de.
- **Davranış değişikliği.** `on X`'te X saat portu değilse ve saat portu
  açıklamaları döngü kuruyorsa E3002 artık ön uçtan gelir (ADR-0099,
  2026-10-03): `volt check` ve editör gösterir. Saat portunun başka saat
  portuyla açıklaması port sırasından bağımsız çözülür.
- **Davranış değişikliği.** **E3016** (ADR-0098 eki 2, 2026-10-02) artık
  `clock = none` alanındaki bir saatin flop üreten her kullanımını kapsar,
  yalnız `on` bloğunu değil: `sync()` hedefi; kaynağı, alanının saat
  portuyla önce yakalandığında `sync()` kaynağı; yerleşik primitifin saat
  portu (`SyncFifo { clk: .. }` ve diğerleri); alanı kenarlı olan alt
  modül saat portu; kontratların örneklendiği saat (modülün ilk saat
  portu). Bunlar önceden derleniyor ve `posedge` flop üretiyordu; artık
  hata verir. Saat portu olmayan kenarsız alandan `sync()` (asenkron
  giriş) geçerli kalır.
- **Davranış değişikliği.** **E0020** (ADR-0098 eki 2, 2026-10-02) çıkış
  portlarını da kapsar: `out q` ve `on clk { q <= d }` reset dalı boş bir
  flop üretiyordu; artık hata verir. Modülün çıkışı olan bundle alanı
  (ters çevrilmiş `in` portunun `out` alanı dahil) da aynı kuralı alır.
  Değeri bir register'da tutun ve portu ondan sürün: `reg q_r : u8 = 0`,
  `on clk { q_r <= d }`, `q = q_r`.
- **Davranış değişikliği.** SV üretimi her flop'un saat kenarını ve reset
  dalını kaynaktan türetir, türetemediğinde varsaymaz (ADR-0098 eki 2,
  2026-10-02): üretimden önce bir flop denetimi yapılır, ihlalde hiçbir
  modül üretilmez. İki girdi bu yüzden artık hata verir: tetikleyicisi
  saat portu olmayan `on` bloğu (`on d`, `d : bool`; önceden ilk saatin
  reset'iyle `@(posedge d)` üretiliyordu) ve iki saat portunun birbirini
  açıklaması (`in c1 : clock @c2`, `in c2 : clock @c1`). İkisi de
  **E3002** alır.
- **Davranış değişikliği.** Başka bir saat portuyla açıklanan saat
  (`in c2 : clock @c1`) o saatin alanını alır (ADR-0098 eki 2,
  2026-10-02). `c1` kenarı `negedge` olan bir alandaysa `on c2` flop'u
  önceden `posedge` üretiliyordu.
- **Davranış değişikliği.** **E0020** (yeni, ADR-0098 eki, 2026-10-02):
  tel `on` bloğunda `<=` ile yazılamaz. `wire w : u8` ve
  `on clk { w <= d }` önceden derleniyordu ve reset dalı boş bir flop
  üretiyordu: reset sonrasında `w` önceki değerini koruyordu. Bu kod artık
  hata verir. Öneri bildirimi reset değerli bir register olarak yeniden
  yazar (`reg w : u8 = 0`, `bool` için `= false`, alan açıklaması
  korunur); dizi, struct ve enum tiplerinde reset değerini siz yazarsınız.
  Sinyal kombinasyonelse `comb` bloğunda ya da modül düzeyinde `=` ile
  atayın.
- **Davranış değişikliği.** **E3016** (yeni, ADR-0098 eki, 2026-10-02):
  `clock = none` ile bildirilen (saat kenarı olmayan) alandaki bir saatin
  `on` bloğu. Önceden derleniyor ve `always_ff @(posedge clk)` üretiyordu:
  alanın var olmadığını söylediği bir kenarla zamanlanan flop. Bu kod
  artık hata verir. Alana bir kenar verin (`clock = posedge`) ya da
  sinyali kombinasyonel yazın. Kenarsız alandaki kombinasyonel sinyaller
  geçerli kalır.
- **Davranış değişikliği.** Tipsiz `let` (PR #72, ADR-0025 eki,
  2026-10-01) artık type-inference.md §3.3'teki doğal genişlikte üretilir:
  `+`/`-` bir bit, `*` iki katı genişler, tekli `-` `iN`'i `i(N+1)` yapar.
  `a`, `b` `u8` iken `let s = a + b` artık 9 bittir (`wire [8:0] s`);
  önceden 8 bitti ve 255 + 1 0 veriyordu. Kaydırma, bit düzeyi işleçler,
  `/` ve `%` genişlemez.

### Eklendi — Aritmetik anlamın fark ve metamorfik testi (ADR-0108, 2026-11-04)

- Yeni `crates/volt-difftest`: Volt ifade anlamını spesifikasyondan
  doğrudan uygulayan, derleyiciden bağımsız (bağımlılıksız) bir referans
  model; tip yönlü rastgele ifade üreteci (`+ - * ~ & | ^ << >>`,
  karşılaştırma, bit/aralık/parça seçimi, `as`, işaretli/işaretsiz, 1–64
  bit tam sayı, 1–70 bit `bits<N>`, iç içelik 1–5) ve koşucu. Her ifade
  satır içi, `let`'te, alt ifadesi `let`'e çıkarılmış, ek parantezli,
  işlenenleri yer değiştirmiş, karşılaştırmada, daha geniş hedefte ve
  sözleşmede (`ensures`) sınanır; tek Verilator derlemesinde 250 ifade.
- Araçlı CI işi sabit tohumlu küçük bir koşu yapar (tohum 20261104, 2000
  ifade); tohum, sayı ve sonuç günlükte görünür. Büyük koşu elle
  tetiklenir (`Differential test (large run)`, `workflow_dispatch`).
- Bulunan kök nedenler: #115, #116, #117 (sessiz yanlış sonuç), #118,
  #119, #120 (geçersiz SystemVerilog), #123 (`volt test`'i durduran
  Verilator WIDTH uyarısı). Yedisi de bu sürümde düzeltildi; her
  birinin en küçük örneği fark testinin sabit regresyon kümesindedir.
  Spesifikasyonun açık bıraktığı okumalar (derleyicinin modelle aynı
  davrandığı yerler) karar için #122'de. Yedi düzeltmenin kullanıcıya
  görünen etkisi örnekleriyle yukarıda, Behavior changes bölümünde.
- Regresyon kümesinde her issue'nun en az bir örneğinin beklenen değeri
  spesifikasyondan elle hesaplanmıştır (gerekçesi testte yorum); koşucu
  bu değerleri Verilator çıktısıyla modelden bağımsız karşılaştırır.

### Değişti — Araç isteyen testler CI'da sessizce atlanamaz (ADR-0107, 2026-11-04)

- Araçlı CI işi ("Verilator lint") artık çalışma alanının bütün testlerini
  `VOLT_REQUIRE_TOOLS=all cargo test --workspace` ile koşturur; test
  ikililerinin elle tutulan listesi ve ad süzgeçleri kalktı. Listeye
  girmeyen bir test CI'da hiç koşmuyor, araçsız işte `ok` görünüyordu
  (#111'in iki testi #113'e kadar böyleydi). Formal işinin sby testleri de
  bu işe taşındı; formal işi `volt verify` komut adımlarını tutar.
- Testlerin her araç sorgusu araç defterine (`VOLT_TOOL_LEDGER`) yazılır.
  Test koşan her iş sonunda `Tool ledger [<iş>]: ... SKIP: N` satırını ve
  atlayan testleri adıyla basar; araçların kurulu olduğu işlerde N > 0 işi
  düşürür. Yeni "Tool coverage" işi, araçsız işte görülen her araçlı testin
  bir araçlı işte aracı zorunluyken koştuğunu denetler.
- `VOLT_DOCKER_E2E` ile açılan Docker uçtan uca testi de deftere girer;
  "Docker backend" işinde sıfır SKIP zorunlu.
- OpenSTA taramasının `NET-SKIP`/`SYNTH-SKIP` istisnaları gerekçesiz
  olamaz, günlüğe gerekçesiyle basılır ve sayısı CI'da sabittir (bugün 2:
  `tests/ui/pass/62_extern_domains.volt`, `69_opendrain_basic.volt`).
- Kullanıcıya dönük davranış değişmedi.

### Belgeler — README denetimi; sürüm günü metinleri RELEASING.md'de (2026-10-06)

- README baştan sona bugünkü `volt` ile denendi; yanlış ya da eskimiş
  olanlar düzeltildi. E3009 örneği artık olmayan "(ADR-0052)" ekini
  taşıyordu (ADR-0099). `01_cdc_violation` çıktısında `Compiling` satırı
  eksikti. `volt verify` örneği "1 property" diyordu, bugün 2. RISC-V
  derleme bayrağı `-march=rv32im_zicsr`. "Both CI jobs are required"
  yanlıştı: biçimsel doğrulama zorunlu kontrol, OpenSTA zamanlama işi
  değil. Verilator ve SymbiYosys için Docker köprüsü anılıyor. W3011
  sınırlamalara eklendi. Henüz sürüm olmadığı durum notunda ve kurulumda
  yazıyor; VS Code eklentisi kaynaktan paketleniyor. Kitabın yasakladığı
  iki sözcük README'den çıkarıldı.
- Komut blokları `$` istemi taşımaz; çıktı ayrı bloktadır.
- `docs/roadmap.md`: v0.1.0 maddesine ADR-0105 ve sürüm notu taslağı
  eklendi; yasaklı dört sözcük çıkarıldı.
- `RELEASING.md` 1. adım: README ve yol haritasında sürüm günü
  değişecek metinler (eski ve yeni metin, denetim komutu). 5. adım
  PowerShell'de: `Get-FileHash` ile `SHA256SUMS`, `gh attestation verify`
  ile derleme kaynağı kaydı.

### Değişti — Sürüm kuru koşusu hiçbir şey yayımlamaz; İngilizce sürüm notu (ADR-0105, 2026-10-06)

- `release.yml`'nin kuru koşusu (etiket push'u olmayan her koşu,
  `gh workflow run release.yml --ref <dal>`) artık derleme kaynağı kaydı
  da üretmez: önceden her kuru koşu Sigstore'un herkese açık günlüğüne ve
  deponun attestation deposuna kayıt yazıyordu. Kayıt ve taslak Release
  tek bir `publish` işindedir (`if: needs.version.outputs.dry_run ==
  'false'`), yazma izni olan tek iş odur.
- Kuru koşu ve etiket koşusu kurulum betiklerini dört platformda sürüm
  arşivleriyle sınar (`test-install.sh`, `test-install.ps1`; önceden yalnız
  `install.yml`'de debug derlemeyle, üç platformda), `SHA256SUMS`'ı
  `sha256sum -c` ile denetler ve duman testi satırını
  (`Smoke test <hedef>: volt X.Y.Z (<commit>)`) günlüğe yazar.
- Taslak Release'in notu `docs/release-notes/vX.Y.Z.md`'dir (İngilizce,
  `## Behavior changes` ile başlar); CHANGELOG bölümü değil. v0.1.0'ın
  bölümü 119 912 karakterlik Türkçe geliştirme günlüğü olurdu (GitHub
  sınırı 125 000). `scripts/release/notes.py` notu sürüm koşusunda ve her
  PR'da (`book.yml`) denetler: bölüm, kitabın yasaklı sözcükleri, boyut.
- `docs/release-notes/v0.1.0.md` (taslak) ve sürüm günü komutları için
  `RELEASING.md` eklendi.

### Tanılar — v0.1.0 öncesi düzeltmeler (2026-10-06)

- Bu girdinin maddesi (yeni W3011) sürüm başındaki Behavior changes
  bölümüne taşındı.

### Belgeler — README demosu ve mevcut projede Volt (2026-10-05)

- README'nin başında 30 saniyelik bir kayıt (`demo/cdc-demo.gif`):
  kitabın CDC bölümündeki `crossing.volt` üzerinde `volt check` E3001'i
  gösterir, help satırındaki `sync()` satırı nano'da eklenir, `volt check`
  temiz geçer. Altında aynı akış düz metin. Kayıt bir VHS betiğinden
  (`demo/cdc.tape`) Docker içinde üretilir: `bash demo/record.sh`
  (`book/CONTRIBUTING-BOOK.md`, "The README demo"). Kitaptaki iki
  `crossing.volt` bloğu `from=demo/crossing*.volt` ile bağlı; kayma
  `check_book.py`'de hata verir.
- README'ye "Existing SystemVerilog, in both directions" bölümü: üretilen
  SV'nin özellikleri ve `extern` ile mevcut bir SV modülünün kullanımı,
  sınırlarıyla; her iddia gerçek bir örnekle denendi.
- Kitapta yeni rehberli sayfa **Using Volt in an existing project**
  (Cookbook): mevcut bir SV modülü `extern` + `@source` ile kullanılır,
  `volt check`, `volt test` ve `volt build` edilir; `extern`'ün
  yapmadıkları listelenir.
- `check_book.py`: ```` ```systemverilog,file=rtl/x.sv ```` blokları
  bölümün çalışma alanına kaydedilir (bir sonraki `volt` bloğu `@source`
  ile bulur); yeni sayfa rehberli sayfa kurallarına tabi.

### Belgeler — kitap okurun elinden tutuyor (2026-10-05)

- Yeni **Setup** sayfası (Tur'dan önce): terminal açma, çalışma klasörü ve
  `cd`, düzenleyici, dosya oluşturma (pano komutu, VS Code, Notepad ve
  `.txt` tuzağı), Volt kurulumu, Docker Desktop'ın kurulu ve çalışır
  ("Engine running") olması, `volt --version` / `volt doctor`, çıktı
  kopyalama. Ayrıntılı "Install Volt" sayfası kitabın sonuna taşındı
  (adresi aynı: `tour/install.html`).
- Tur sayfaları "Before you start" kutusuyla açılır (pencere, `cd`
  komutuyla klasör, çalışması gereken program). CDC örneği ayrı `cdc`
  klasöründe; sonraki sayfa `blinky`'ye döner.
- Bloklar etiketli: "Type this" (komut, `$` öneki yok), "You should see"
  (çıktı, kopya düğmesi yok), "Create this file:" / "Replace this file:".
  Tüm kitapta `$` önekleri kaldırıldı, çıktılar ayrı bloklarda.
- `book/tools/check_book.py` bu kuralları Setup ve `tour/` sayfalarında
  denetler; kurallar AGENTS.md "Book writing rules" bölümünde.

### Düzeltildi — `volt check` ve `volt test` ortak keşif (ADR-0101, 2026-10-04)

- Test dosyası keşfi tek fonksiyonda (`discover_test_files`); argümansız
  `volt check` ve `volt test` aynı dosyaları aynı yollarla görür.
- Kardeşsiz test dosyası tam denetlenir (`TestTarget`, volt-hir; sürücü
  ve editör aynı).
- Kitap: `volt check`'in kapsamı (her `src` kaynağı, üst modül kullansın
  ya da kullanmasın, ve her test dosyası) ve `volt build`'in yalnız üst
  modülün dosyalarını okuduğu yazıldı; `volt test` çıktıları yeni yol
  biçimiyle.
- Bulgular issue'da: editör açık olmayan dosyaları tanılamıyor (#87);
  kitabın konsol çıktıları gerçek çıktıyla karşılaştırılmıyor (#88).

### Düzeltildi — Sürüm etiketi süzgeci, testlerin çalışma ağacını kirletmesi (ADR-0100, 2026-10-04)

- `release.yml` yalnız tam `vX.Y.Z` etiketiyle tetiklenir (önceden her
  `v*`); sürüm işi başka bir etiket adını ayrıca reddeder. Tutarlılık
  kontrolü 18, `release.yml` ve `book.yml` süzgecinin bu kalıp olduğunu
  denetler ve kalıbı `-rc`, aşama, önekli ve eksik/fazla haneli etiket
  adlarıyla sınar.
- `extern_source_tests`'in sahte Verilator'ı `--version` çağrısında
  argümanlarını crate dizinine yazıyordu; PR #77'de
  `crates/volt-driver/verilator_args.txt` olarak depoya girmişti. Dosya
  depodan çıktı, `.gitignore`'a eklendi; testler geçici dizinde koşar.
  CI testlerden sonra çalışma ağacının temiz olduğunu denetler.
- AGENTS.md: raporlar Türkçe; commit ve PR başlıkları İngilizce, gövdeler
  Türkçe olabilir.

### Eklendi — Proje kuralları, sürüm politikası, sürümle eşleşen kitap (ADR-0100, 2026-10-04)

- `AGENTS.md`: depoyu değiştiren herkes (katılımcılar ve yapay zekâ
  ajanları) için proje kuralları: dal ve PR akışı, CI'ı günlükten
  doğrulamak, ADR kuralları, salt okunur alanlar, yasaklı sözcükler,
  kaynak kısıtlı makineler, açık araç arka ucu, önce düşen test, rapor
  içeriği.
- 1.0 öncesi sürüm politikası (ADR-0100): sürüm tag'i `vX.Y.Z`; yalnız
  son sürüm desteklenir; her sürüm notunda "Behavior changes"; sürüm
  içeriğe göre çıkar; ilk sürüm v0.1.0.
- Kitap: https://volt-hdl.github.io/volt/ en son sürümün kitabını
  gösterir (sürüm yokken main'in kitabı, "Pre-release" bandıyla);
  https://volt-hdl.github.io/volt/dev/ her zaman main'in kitabıdır
  ("Development version" bandı). Kurulum betikleri kökte, main'den. Var
  olan adresler değişmedi.
- Tutarlılık denetimi: `/dev/` kitap adresleri `book/src`'ye eşlenir;
  `volt explain`'de `/dev/` bağlantısı ve `/dev/` altında kurulum betiği
  adresi ihlaldir.
- Yol haritası maddeleri açık GitHub issue'larına bağlanır.

### Değişti — Öneri, ileti ve açıklama kalitesi (ADR-0099, 2026-10-03)

- **Düzeltildi.** Derleyicinin önerdiği düzeltmeler artık uygulanınca
  yeni bir hata ya da uyarı doğurmaz; her öneri bir gidiş-dönüş testiyle
  sınanır (`tests/suggestions/`). E3001'in `on` bloğu içindeki önerisi
  bloğun üstüne `let x_sync = sync(x, clk)` ekler (önceden E0003);
  E2001 `(ifade)[3:0] as u4` önerir (önceden `as u4`, W2010); W1004'ün
  `_` öneki yazmaları da yeniden adlandırır. E2003 (`bits<N>` → `uN`),
  E3003/W3009/W3010 (ham reset portu), E0007, E1007, E1008, E3002,
  E2004, E2007, E2028, W3002 ve W1001/W3004 yapısal öneri taşır.
- JSON'da çok parçalı öneri `additional_edits` alanını taşır (tek
  düzenlemeli öneride alan yok); `explain_url` `null` (kitapta kod başına
  sayfa yok). LSP quick fix çok düzenlemeli olabilir.
- İletiler: "an 8-bit"; W3010 tek cümle; 64 bitten geniş `uN`/`iN`
  sınırı söyler ve `bits<N>` önerir. Tanı, `volt explain` ve `volt
  doctor` metinleri ADR numarası ve ölü bağlantı taşımaz; kitap
  bağlantıları https://volt-hdl.github.io/volt/ altındadır.
- E3002'nin ön uca taşınması sürüm başındaki Behavior changes bölümünde.
- **Yeni uyarı W0025:** Volt.toml'da Volt'un okumadığı anahtar ya da
  bölüm ("did you mean"); `[dependencies]` paket yönetiminin henüz
  olmadığını söyler.
- `volt doctor`: Docker kurulu ama kapalıysa "start Docker Desktop";
  imajda olmayan çözücü yalnız `volt verify --engine bitwuzla` Docker'da
  koşarken söylenir (çıkış 3, konteyner başlatılmaz).
- Verilator obj dizini damgalıdır (`.volt-build-stamp`): yarıda kalmış
  ya da başka araçla kurulmuş dizin elle silinmeden temizden kurulur.
- Testler araç arka ucunu açıkça ayarlar (`VOLT_TOOL_BACKEND`); araç
  yoksa Docker'a sessizce düşülmez.

### Değişti — Üretici varsayım yapmaz (ADR-0098 eki 2, 2026-10-02)

- Bu girdinin dört maddesi (E3016 ve E0020'nin genişlemesi, flop
  denetimi, açıklanan saatin alanı) sürüm başındaki Behavior changes
  bölümüne taşındı.
- Bilinen sınırlar: kontratta dizi literali (`r == [prev(a), prev(b)]`)
  çoğu kipte araç hatasıyla durur; eleman eleman karşılaştırın.

### Değişti — Son sessiz yanlışlar (ADR-0098 eki, 2026-10-02)

- Bu girdinin iki maddesi (yeni E0020 ve E3016) sürüm başındaki Behavior
  changes bölümüne taşındı.

### Düzeltildi — Kontratta parça seçimi ve dizi literali (ADR-0098 eki, 2026-10-02)

- `volt test`: kontratta dizi literali içindeki `prev()` (`r == [prev(a),
  prev(b)]`) yardımcı register zincirine bağlanmıyor, `$past`'e
  düşüyordu. Test içi `reset()` sonrasındaki ilk çevrimde, belgelenen
  anlam (`prev(x) == 0`) yerine reset öncesi değer denetleniyordu: aynı
  özelliğin skaler yazımı ihlal verirken dizi literalli yazımı geçiyordu.
  İki yazım artık aynı sonucu verir.
- `volt build --emit=sva` (ayrı `.sva` dosyası): kontratın yalnız parça
  seçimiyle (`r[0 +: 4]`) ya da dizi literali içinde okuduğu sinyal
  checker modülünün portlarına eklenmiyordu; üretilen dosya derlenmiyordu
  (Verilator: "Can't find definition of variable"). Artık port olur.
- Bilinen sınırlar: kombinasyonel döngü satırı, `volt test`/`volt run`'ın
  gösterdiği Verilator iletisini (`UNOPTFLAT`, "Circular combinational
  logic") ve `volt build`'in döngülü SV'yi uyarısız yazdığını açıkça
  söyler.

### Düzeltildi — Sessiz kabul, ikinci tur (ADR-0098, 2026-10-02)

- `on` bloğunda yalnız bir `for` döngüsünde yazılan register'ın reset
  değeri kayboluyordu: reset dalı boş üretiliyordu, `reg r : [u8; 2] =
  [7; 2]` reset sonrası 0 okunuyordu. Reset dalı artık `for` gövdesinde
  (iç içe `for`, `for` içinde `match`, `match` kolunda `for`) yazılan
  register'ları da kapsar.
- **E0019** (yeni): register'a `on` bloğu dışında `=` ile atama.
  Modül düzeyinde `r = r + 1` `assign r = r + 8'd1;` üretiyordu
  (kombinasyonel döngü, reset değeri kayıp, yalnız W3001 uyarısı);
  `comb` bloğunda ve modül düzeyi `for` gövdesinde de aynısı oluyordu.
  Öneri `on clk { r <= r + 1 }` biçimini gösterir; modül düzeyinde deyimi
  o bloğa çeviren bir düzenleme önerisi de taşır. Register'ı hem `on`
  bloğunda hem `on` dışında yazan kod önceden E4001 alıyordu; artık
  E0019 alır.
- **W0024** (yeni): etkisiz nitelik. Kontrat, `stage`/`stall`/`flush`,
  `use`, `package` önündeki, gövdenin kapanış `}`'inden ve dosya sonundan
  önceki nitelikler tanısız atılıyordu; okunmadığı bir yere bağlanan
  nitelikler de (`@strict_timing` bir portta, tek başına `@offset`,
  `@reg` sıradan bir `reg` bildiriminde) sessizce yok sayılıyordu.
  Ayrıştırılan her nitelik artık deftere yazılır ve okunduğu yerde
  olması denetlenir.
- `reset_cycles` ve `reset_sequence` alan anahtarları ayrıştırılıyor ama
  hiçbir geçit okumuyordu; artık **E0003** ("not supported yet"). Bilinen
  sınırlar sayfasında yazılı.
- `volt test` ve `volt run`, reset portu olmayan modülde C++ derlemesinde
  düşüyordu (testbench her modülde `dut->rst` sürüyordu): saat portu
  olmayan (tamamen kombinasyonel) modül, `reset = none` alanı ve
  `active_low` alanı (`rst_n`). Testbench artık yalnız modülün gerçek
  reset portlarını sürer; varsayılan alanda üretilen testbench ve test
  zamanlaması aynıdır, GTKWave oturumu değişmez.
- volt-hir, volt-sv-emit ve volt-lower'da `clippy::wildcard_enum_match_arm`
  açık: bir enum'u `_ =>` ile gezen kol yasak, yeni varyant ele alınmayan
  her yeri derleme sırasında gösterir. Mevcut 244 joker kol açık kollara,
  `if let`/`matches!` sorgularına çevrildi; üretilen SV aynı.
- Tarama sırasında bulundu: tekli `-` `bits<N>` üzerinde (E2004) ve
  `bool` üzerinde (E2003) tanısız geçiyor, SV'ye `assign y = -b;` olarak
  gidiyordu.
- Bilinen sınırlar ve yol haritası: kombinasyonel döngü denetimi genel
  değil (birbirini besleyen teller, `comb` bloğu, çıkış portu ve alt
  modül üzerinden döngü tanısız; `volt test` Verilator UNOPTFLAT ile
  durur).

### Düzeltildi — Alt örneğin `requires`'ı üst görevde denetlenir (ADR-0097, 2026-10-01)

- `volt verify` bir alt örneğin `requires`/`assume` kontratını üst
  modülün görevinde de `assume` olarak bırakıyordu: üst modül alt örneği
  kontratına aykırı sürse bile (`x = 12`, `requires: x < 10`) kanıt
  geçiyordu. Artık modül kendi görevinde kendi `requires`'ını varsayar,
  bir üst modülün örneğiyken o `requires` üst modülün yükümlülüğüdür
  (`assert`). Karşı örnek üst modülü ve bozan örneği gösterir:
  `Child.req_0  E5001 contract violated at cycle 2 (in Parent)`.
  Handshake tüketici tarafının otomatik `assume`'ları da aynı kuralla üst
  modülde denetlenir. Kendi kontratı olmayan üst modül de artık görevdir.
- Karşı örnek kontratın sahibi modüle eşlenir; alt örneğin kontratı üst
  görevde düştüğünde önce yanlış kontrat gösterilebiliyordu.
- Sayım dürüst: ilerleme satırı görevde denetlenen özellikleri sayar,
  varsayımları ayrı yazar (`(1 property, 1 assumed)`); denetlenmeyen ortam
  varsayımları özetten önce bir notta adlandırılır. JSON'a
  `modules[].assumed`, `properties[].status = "assumed"` ve `context`
  alanı eklendi.
- **E5005**: saat portu olmayan modüldeki kontrat `volt verify`'dan
  sessizce düşüyordu ("no contracts found", çıkış 0); artık hata (çıkış 1).
- **E5006**: hiçbir özellik denetlemeyen koşu (kontrat yok ya da yalnız
  varsayım var) artık başarı değildir (çıkış 1).
- `volt build --emit=sva` (ayrı `.sva` + `bind`, `--sva=inline`, ticari
  araçlar) aynı açığı taşıyordu: alt örneğin `requires`/`assume`'u üst
  modülün kanıtında da koşulsuz `assume property` idi. Artık aynı
  `VOLT_SUB_<Modül>` makrosuyla iki dallıdır: makro tanımsızken (modül
  formal tepe) `assume property`, tanımlıyken (modül bir üst modülün
  örneği) `assert property`. Üretilen dosyanın başı makronun adını ve
  ticari araçta iki doğrulama biçimini (`+define+VOLT_SUB_<Modül>`)
  yazar; altında yükümlülüklü örnek bulunan modülün `.sv`'si, o modül
  formal tepe iken tanımlanacak makroların tam listesini verir. Makro
  tanımlanmazsa davranış eskisi gibidir.
- Etkilenen örnek: `examples/hybrid_accel/` — `TernaryArray` görevi
  (`ternary_array.volt` ve `hybrid_top.volt` koşularında) `TernaryPe`'nin
  `assume: (weight as i2) != -2` ön koşulunu dizinin serbest `weight`
  girişinden bozar (E5001); dizi bu ön koşulu arayüzünde söylemiyor ve dil
  bugün `for` içinde kontrat kabul etmiyor. `HybridTop` görevinde aynı
  yükümlülük kanıtlanır. Örnek değiştirilmedi: tek başına düşmesi
  beklenen davranıştır (dosyanın başında ve `examples/README.md`'de
  yazılı); dizi kontratları yol haritasında, yeni ADR ister.
  `riscv_alu.volt` ve `riscv_imm.volt` kontrat taşımadığı için E5006 verir.
- Yol haritasına üç madde: isteğe bağlı `volt verify --vacuity` (CI'da
  haftalık), diziler üzerinde kontrat, alt modülün reset varsayımının üst
  görevde varsayım kalması (bu sonuncusu kitabın Known limitations
  bölümüne de eklendi).

### Değişti — Tipsiz `let` doğal genişliği alır (PR #72, ADR-0025 eki, 2026-10-01)

- Tipsiz `let`'in doğal genişliği sürüm başındaki Behavior changes
  bölümünde.
- 2^N sarmasına dayanan kod hedef tipi açıkça yazmalıdır: `let addr : u32
  = pc + 4`. Tipli `let` ve dar hedefe atama değişmedi (atama kesmeyi
  açık yazar: `wrap = s` → `8'(s)`). `examples/riscv_core.volt`'ta
  `addr`/`jump_tgt` bu yüzden `: u32` aldı; üretilen SV aynı kaldı.
- Aynı PR: modül düzeyinde `r <= r + 1` E0007, `y == a` ve tek başına
  ifade E0001 (önceden sessizce düşüyordu); `volt check` test dosyalarını
  kardeş tasarımla denetler; son kenardaki FSM geçişi cover'da sayılır.

### Eklendi — Yol haritası ve bilinen sınırlar (2026-10-01)

- `docs/roadmap.md` (İngilizce): v0.1 öncesi, v0.1 sonrası ("Next"),
  1.0 önkoşulları ve araştırma ("Exploring") başlıkları. Her madde bir
  cümlelik açıklama, gerekçe, kodda doğrulanmış durum (Partial / Not
  started) ve ilgili ADR bağlantısı taşır; tarih verilmez, biten madde
  sayfadan çıkar.
- Kitapta "Known limitations" sayfası (`book/src/limitations.md`): v0.1'in
  bugün yapmadıkları, geçici çözümleri ve yol haritasındaki karşılıkları.
  "Where to go next", README ve `docs/README.md` iki belgeye bağlanır.
- Tutarlılık denetimi kontrol 15: README ve yol haritasındaki göreli
  bağlantılar, README/yol haritası/kitaptaki GitHub ve kitap sayfası
  bağlantıları var olan dosyaya, `#çapa`ları var olan bir başlığa gider.

### Eklendi — Kurulum betikleri (ADR-0096, 2026-09-29)

- Tek komutla kurulum: Windows'ta `irm https://volt-hdl.github.io/volt/install.ps1 | iex`
  (PowerShell 5.1 ve 7), Linux/macOS'ta
  `curl -fsSL https://volt-hdl.github.io/volt/install.sh | sh` (POSIX sh,
  `curl` yoksa `wget`). En yeni sürümü indirir, `SHA256SUMS` ile doğrular
  (uyuşmazlıkta hiçbir şey kurmaz), `%LOCALAPPDATA%\Programs\Volt\bin` ya
  da `~/.volt/bin` altına kurar, kullanıcı PATH'ine bir kez ekler; yönetici
  yetkisi istemez. Yeniden çalıştırma günceller; `VOLT_UNINSTALL=1` dosyaları
  ve PATH girdisini kaldırır. `VOLT_VERSION`, `VOLT_INSTALL_DIR`,
  `VOLT_ARCHIVE` ayarları. Betikler Pages kökünde ve her sürümde (o sürüme
  sabitlenmiş kopya).
- Sürüm arşivlerinin adları sürümsüz oldu (`volt-<hedef>.zip`/`.tar.gz`):
  `releases/latest/download/<ad>` her zaman en yeni sürümü verir.
  Paketleme `scripts/release/package.sh`'te.
- `install.yml`: shellcheck, PSScriptAnalyzer ve üç platformda kur/yeni
  kabuk/güncelle/kaldır/bozuk sağlama toplamı testleri; haftalık gerçek
  tek satırlık komut (sürüm yoksa atlanır).
- Kitap "Install Volt" sayfası ve README kurulum bölümü tek komutlarla
  başlar; tutarlılık denetimi kontrol 13 kurulum adreslerini yayınlanan
  adlarla karşılaştırır.

### Eklendi — Volt kitabı, Aşama 1: iskelet, yayın ve Tur (2026-09-29)

- `book/` (mdBook, İngilizce): üç bölümlük iskelet (Part I Tour, Part II
  Tutorial, Part III Cookbook) + Glossary + "Where to go next"; her
  bölümde başlık ve "bu bölümde ne öğreneceksiniz" paragrafı. Tam içerik:
  Tur'un beş sayfası (kurulum → `volt new`/`check`/`build` → E3001 ve
  `sync()` → `volt test`, düşen test, GTKWave'de enum adları → özet) ve
  Tutorial'ın Counter bölümü. Komut çıktıları gerçek koşudan (Windows 11,
  Docker Desktop); yeniden üretilip birebir karşılaştırıldı.
- İki yan kutu türü ("New to hardware?", "Coming from SystemVerilog?"),
  renk ve kenarlık biçimiyle ayrılır; stil rehberi
  `book/CONTRIBUTING-BOOK.md` (ton, kutu kuralı, kod bloğu işaretleri,
  yasaklı sözcükler).
- `book/tools/check_book.py`: her ```` ```volt ```` bloğu `volt check`'ten
  geçer; `should_fail=EXXXX` bloğu tam o kodla düşmeli, `should_warn`
  uyarısı tam o kod olmalı, `from=` bloğu depodaki dosyayla (şablon)
  birebir aynı olmalı; `--run-tests` ile her `*_test.volt` bloğu
  `volt test` koşar (`test_fails` = düşmesi beklenir). Düzyazıda yasaklı
  sözcükler reddedilir. `--self-test` 8 fikstürle denetleyicinin bozuk
  blokları yakaladığını sınar.
- `.github/workflows/book.yml`: PR'da denetim + mdbook derlemesi (uyarı =
  hata); main'e her push'ta GitHub Pages'e yayın
  (https://volt-hdl.github.io/volt/).
- README kurulum bölümü: kitaba bağlantı; arşivin alt klasöre açıldığı ve
  PATH'e o klasörün eklendiği notu.

### Düzeltildi — LSP: çok dosyalı birimde inlay ipuçları (ADR-0091 eki, 2026-09-29)

- `use` içeren dosyalarda ipuçları tanılarla aynı birim analizinden gelir
  (`volt check` yolu, çıktısız emit hariç). Önce tek dosya analizi içe
  aktarılan adları çözemiyordu: `examples/vga/vga_top.volt`'ta 0 ipucu
  (şimdi 15 saat alanı), `examples/riscv_core.volt`'ta içe aktarılan fn
  çağrılı 12 `let` ipucusuzdu (66 → 78). İpucu yalnız açık dosyanın
  satırlarına konur; `use` hedefindeki hata dosyanın tamamını susturur.
- fn gövdesindeki tipsiz `let`'ler tip ipucu alır.
- inlayHint yanıtı birim yüklemeyi de koşar: soc/top.volt 1,3 → 8,8 ms,
  riscv_core 2,2 → 3,7 ms (release, medyan).

### Eklendi — Proje kipi, düşen testin dalga formu, `volt test --watch` (ADR-0095, 2026-09-28)

- Dosya argümansız `volt check`, `volt build`, `volt run`, `volt verify`
  Volt.toml'un projesinde çalışır. `check` her kaynağı bir kez denetler
  (`use` ile yüklenen dosya yükleyenin biriminde); `build` üst
  modül(ler)in dosyalarını, `run`/`verify` tek üst modülü alır. Üst modül
  `[package] top = "Soc"` (ya da liste) ya da çıkarım: projede hiç
  örneklenmemiş TEK modül. Birden fazla aday kullanım hatasıdır (2), adaylar
  listelenir — sessiz seçim yok. Volt.toml yoksa ileti dosya adını ya da
  `volt new`'i önerir. Dosya verilen çağrılar değişmedi.
- `volt test` düşen testleri izle yeniden koşar (yalnız düşen testler;
  geçen koşunun ek maliyeti yok) ve bloğun sonuna
  `Waveform gtkwave <vcd> <gtkw>` yazar; kayıt
  `build/sim/<test dosyası>/waves/<Modül>-<test>.vcd`, oturum DUT portlarını
  ve enum/Trit çevirilerini listeler, Docker'da da ana makine yolu.
  `--waves` her testi kaydeder, `--no-waves` kapatır.
- `volt test --watch`: proje dosyaları (`.volt`, test verisi, Volt.toml)
  değişince yeniden koşar; art arda kayıtlar tek koşu, `build/` ve gizli
  dizinler izlenmez; koşu başına ayırıcı + UTC saat, sonunda özet. Ctrl-C
  çıkış 130; Docker'da koşan konteyner kaldırılır (ADR-0094 sınırı bu
  yolda kapandı). Yeni bağımlılık: `ctrlc` (Ctrl-C'yi `unsafe`'siz yakalamak
  için).
- `volt new` şablonlarının Volt.toml'u `top` taşır; "Next:" satırları ve
  README'ler argümansız komutları gösterir (`volt check`, `volt test`).
- `volt explain waveforms` ve `simulation-setup` güncellendi (iki dil).

### Düzeltildi — `volt run`'da 64 bitten geniş port (ADR-0095 §5)

- Testbench 64 bitten geniş portu (Verilator `VlWide`) skaler sanıyordu:
  `examples/hybrid_accel` HybridTop ve `examples/crypto/key_store.volt`
  için C++ derlemesi düşüyordu. Geniş port artık sözcük sözcük sürülür ve
  tabloda `0x…` onaltılık basılır; dar portlu testbench'ler bayt bayt aynı.

### Eklendi — Docker köprüsü: test, run ve verify (ADR-0094, 2026-09-28)

- Verilator ya da sby yerelde bulunamazsa ve Docker daemon'u çalışıyorsa
  `volt test`, `volt run` ve `volt verify` aracı özetle sabitlenmiş imajda
  koşturur: `verilator/verilator:v5.052` (~250 MB), `hdlc/formal:all`
  (~404 MB; Yosys 0.66, SBY 0.69, boolector, yices, z3 — bitwuzla yok).
  Her seferinde tek satır bildirir (`note: Verilator not found locally;
  running it in Docker (...)`); ilk kullanımda indirme boyutunu önce,
  süresini sonra basar. Yerel araç kuruluysa davranış ve çıktı değişmez.
- `VOLT_TOOL_BACKEND=auto|local|docker` (varsayılan `auto`),
  `VOLT_DOCKER=<yol>` docker yürütülebiliri.
- Konteynerde yalnız araç koşar; derleme ve sonuç yorumu ana makinede.
  Yalnız aracın çalışma dizini bağlanır; tanılarda, günlük satırlarında,
  `Waveform` satırında ve karşı örnek yollarında her zaman ana makine yolu
  görünür (Windows `C:\...` ↔ `/volt/c/...` çevirisi). Linux'ta konteyner
  çıktı dizininin sahibiyle koşar: `build/` kök'e ait olmaz. `verify -j`
  tek konteynerde; `--fail-fast` konteyneri de durdurur.
- Net hatalar (çıkış 3): daemon kapalı, imaj indirilemedi, konteyner
  belleği yetmedi (137), konteyner başlamadı (125).
- `volt doctor`: `✓ test, run — via Docker (verilator/verilator:v5.052:
  ...)`, imaj yoksa ilk indirme boyutu; JSON'da `backend`, `image`,
  `image_present`.
- `volt explain simulation-setup` / `verify-setup`: yeni DOCKER bölümü (iki
  dil); Windows kurulum satırı Docker Desktop'ı önerir. README kurulumu ve
  `examples/README.md` elle Docker tarifleri sadeleşti.
- CI: araçsız Linux işi `docker-backend` gerçek imajlarla `volt new → test →
  verify` ve `run --vcd` koşar, dosya sahipliğini denetler.

### Eklendi — Hazır ikililer: sürüm iş akışı (ADR-0093, 2026-09-28)

- `.github/workflows/release.yml`: `v*` tag'i dört platform arşivi
  (Windows x86_64 `.zip`, Linux x86_64 musl statik, macOS arm64 ve x86_64
  `.tar.gz`), `volt-hdl-<sürüm>.vsix`, `SHA256SUMS` ve Sigstore imzalı
  derleme kaynağı kaydı (build provenance) üretir ve **taslak** Release
  açar. `workflow_dispatch` kuru koşudur: Release yok, dosyalar artifact.
  PR'larda koşmaz. Tag ile Cargo sürümü (ve eklenti sürümü) uyuşmazsa iş
  düşer.
- Her platform işinde arşivden çıkarılan ikiliyle, depo dışında boş bir
  klasörde ve PATH'te cargo yokken duman testi: `--version`, `new`,
  `check`, `build`, `doctor`. Windows'ta VC++ çalışma zamanı içe aktarımı
  yok (statik CRT, `dumpbin` denetimi); Linux ikilisi CentOS 7'de
  (glibc 2.17) aynı testi geçer.
- `[profile.release]`: `strip = true`; arşivler yeni `dist` profiliyle
  (fat LTO, `codegen-units = 1`): Windows'ta 10,14 → 9,67 MB.
- `volt --version` ile Cargo sürümünün aynı olduğunu `cli_tests` denetler.
- VS Code eklentisi paketlenebilir: `LICENSE`, `.vscodeignore`,
  `repository`, `vscode:prepublish`.
- README kurulum bölümü: önce Releases'tan indirme (imzasız ikili notları:
  SmartScreen, macOS karantina), `.vsix` kurulumu, sonra kaynaktan derleme.
  Sürüm yayımlama adımları `.github/workflows/README.md`'de.

### Eklendi — Dalga formunda enum ve Trit adları (ADR-0092, 2026-09-28)

- `volt run --vcd <ad>.vcd` ve `volt verify` karşı örneği (`_cex.vcd`,
  `_induct.vcd`), tasarımda enum ya da Trit sinyali varsa VCD'nin yanına
  bir GTKWave oturumu (`<ad>.gtkw`) ve enum başına çeviri tablosu
  (`<ad>.filters/<Enum>.txt`) yazar: durum register'ı `01` yerine
  `Start`, Trit `+1/0/-1` görünür. Üst modül ve altındaki her örnek;
  portlar, register'lar, wire'lar, let'ler, struct alanları ve örnek
  çıkış telleri. Geçersiz kod kırmızı `invalid <kod>` (8 bite kadar).
- Tek satır: `Waveform gtkwave <vcd> <gtkw>`; E5001 önerisi aynı komutu
  verir. Enum/Trit kullanmayan tasarımda yeni dosya yok; Volt'un
  yazmadığı aynı adlı `.gtkw`'ye dokunulmaz.
- Üretilen RTL, SVA, SDC ve `check` çıktısı değişmedi (golden 2436
  dosya). Seçenek B (FST + `typedef enum`) ölçüldü ve reddedildi: enum
  adı yalnız typedef'li değişkene bağlanıyor, port ve örnek teli düz
  kalıyor, formal iz VCD.
- `volt explain waveforms` (iki dil): dalga formu nasıl üretilir, nasıl
  açılır, enum adları nasıl görünür.

### Değişti — ADR durum satırları ve konu dizini (2026-09-28)

- Her ADR'nin başlık bloğunda sözlükten tek bir `Statü` satırı:
  Uygulandı / Kabul edildi / Rezerve / Kısmen yerini aldı: ADR-X /
  Yerini aldı: ADR-X / Reddedildi (+ isteğe bağlı açıklama). Bağlantılar
  tek satırlık `Önceki karar:` (yerini almanın ters yönü, iki yönlü) ve
  `İlgili:` (uygulama, genişletme, "Sınırlar" kapatma) alanlarında.
  Yerini alma bağlantıları: 0048 → 0054 → 0065, 0067 → 0068,
  0018 → 0075, 0033 → 0089, 0058 → 0080, 0066 → 0074 ve 0086. Karar
  metinleri değişmedi; farkın yalnız başlık bloklarında olduğu otomatik
  denetlendi.
- `docs/adr/README.md` konu dizini: 15 konu grubu, her ADR tam bir
  grupta (numara, başlık, tek cümlelik özet, durum); "Buradan başla"
  listesi (10 ADR); durum sözlüğü ve gerekçesi. Dizinde eksik olan
  ADR-0055, ADR-0056 ve ADR-0084 eklendi.
- `check-consistency` (ps1 ve sh) kontrol 9-12: Statü satırı sözlükte,
  bağlantı hedefleri var, yerini alma ↔ Önceki karar iki yönlü, her ADR
  dizinde tam bir kez ve durumu başlıkla aynı.

### Eklendi — LSP inlay ipuçları, quick fix ve protokol testleri (ADR-0091, 2026-09-27)

- Inlay ipuçları: tipsiz `let`/`reg`'in çıkarılan tipi (`: u9`), çok
  saatli modülde açıklamasız sinyalin saat alanı (`@Fast`),
  `@strict_timing` modülünde gecikme (`+2`). Bilgi `volt check`'in kendi
  analizinden (`def_types`, `signal_domains`, yeni `analyze_timing`);
  hatalı modülde, modül dışı hatada, güvenilmez tipte ve uyuşmayan
  açılmış kopyalarda ipucu yok. Tür başına ayar: `volt.inlayHints.types`,
  `.clockDomains`, `.latency` (VS Code) / `initializationOptions`.
- Quick fix: yalnız `machine-applicable` ve tanı başına tek öneri.
  Yeni kesin öneriler: E0004 (sonlandırıcı adı), W0010 (mevcut yorumu
  parantezle), W2012 (`: i32`), E4008 (`.read` → `.read()`); E0006/E0007
  vardı. Öneriler `volt check --format=json` `suggestions` alanında
  (cli-contract §5 değişmedi); insan çıktısı aynı.
- Hover, tamamlama, tanıma git, semboller ve ipuçları tanı yolunu
  (birim + çıktısız emit) artık koşmaz (`analyze_editor`); sonuçlar aynı.
- Düzeltildi: birim tanısı ana dosyaya taşınırken öneri span'i
  taşınmıyordu; protokol testleri sunucuyu `kill` ettiği için (tower-lsp
  `exit` sonrası EOF bekler) `lib.rs` kapsamı %0 görünüyordu. volt-lsp
  satır kapsamı %68,7 → %90,1.

### Değişti — kendiliğinden güncellenen rozetler; `.gitattributes` (2026-09-27)

- README'deki `tests` ve `diagnostic codes` rozetleri artık sabit sayı
  değil: shields.io `dynamic/json`, main dalındaki `.github/badges.json`
  dosyasını okur. Dosyayı `check-consistency -Update`/`--update` yazar
  (iki betik bayt bayt aynı çıktı); sayılar betiğin zaten hesapladığı
  test toplamı (`.test-baseline` ile aynı tanım) ve spec/ADR kod
  sayısıdır. Denetim kipinde dosya uyuşmazsa ihlal (kontrol 8).
  README gövdesindeki elle yazılmış sayılar (126 tanı kodu, 57 ADR,
  12 primitif) sayısız yazıldı.
- `.gitattributes`: golden/fixture dosya türleri (`.cpp`, `.vlt`, `.hex`,
  `.c`, `.S`, `.ld`, `.lib`, `.py`, `.ts`, `justfile`, `Makefile`)
  açıkça `text eol=lf`; `.ps1` CRLF'den LF'ye (PowerShell LF'yi okur);
  `.cmd` CRLF istisnası; `tests/fuzz_regressions/` bayt bayt korunur
  (`-text`) ve `linguist-generated` (makine üretimi girdi, dil
  istatistiğine girmez). Dosya başındaki UTF-8 BOM kaldırıldı: BOM
  ilk satırı (`* text=auto eol=lf`) checkout'ta etkisiz kılıyordu,
  `core.autocrlf=true` ile temiz Windows clone'unda golden dosyalar
  dahil 25 dosya CRLF geliyor, `sim_golden_tests` düşüyordu.
  Renormalize içerik değiştirmedi.

### Eklendi — Codecov kapsam rozeti (2026-09-27)

- CI'daki Coverage işi `target/llvm-cov/lcov.info` üretir ve Codecov'a
  yükler (`codecov/codecov-action` v7.1.1, SHA ile sabit). Yükleme
  hatası adımı kırmızıya boyar ama CI'ı kırmaz; HTML raporu artifact
  olarak kalır. `just coverage` testleri bir kez koşar, HTML, lcov ve
  özet aynı profilden çıkar.
- `codecov.yml`: proje ve yama durumları yalnız bilgi amaçlı, PR yorumu
  kapalı, hiçbir üretim dosyası hariç tutulmaz.
- README'de Codecov rozeti (sayı elle yazılmaz).
- Araçlı kapsam ölçüldü, eklenmedi: OSS CAD Suite + `VOLT_REQUIRE_TOOLS`
  ile satır kapsamı %90,56 → %91,30, ama kapsam adımı 1 dk 04 sn →
  4 dk 12 sn (+2 dk bütçesinin üstünde).

### Düzeltildi — üretilen ad çarpışmaları; `let x = sync(...)` (2026-09-27, ADR-0090)

- Volt'un kurduğu SV adı (örnek çıkışı `<örnek>_<port>`, yerleşik
  primitif sinyali `<örnek>_<ad>`, otomatik `rst`/`rst_n` portu, reset
  zinciri `rst_sync_<saat>_stage<i>`, `sync()` köprüsü
  `sync_<k>_src`/`_stage<i>`) bir kullanıcı adıyla ya da başka bir
  kurulan adla aynıysa artık E1003: "'timer_irq' is both port
  'timer_irq' and output 'irq' of instance 'timer'", iki konum. Önce
  `volt check` temizdi, Verilator "Duplicate declaration" veriyordu,
  Yosys ise iki bildirimi SESSİZCE tek tele birleştiriyordu. Adlar
  yeniden adlandırılmaz (port arayüzdür; senkronizör ve primitif
  register'ları SDC/XDC'de geçer).
- `volt verify`/`volt test` yardımcıları (`past_<x>_<n>`,
  `volt_hits_<id>`) kullanıcı adıyla çakışırsa `_2`, `_3`… alır.
- `let s = sync(x, clk)` / `sync3` desteklenir: `wire s` + atama ile
  bayt bayt aynı SV ve aynı SDC/XDC köprü kısıtı. ADR-0084 §5 bulgu 4
  kapandı. İfade içindeki `sync()` E0003 iletisi `let` biçimini önerir.
- `sync(x, clk)` x'in tipini taşır: `o : bool = sync(x8, clk)` önce
  sessizce 8→1 bit kesiliyordu, artık E2003.
- `volt explain E1003` üretilen adları anlatır (iki dil).

### Eklendi — sinyal bildirimlerinde `@Domain` (2026-09-27, ADR-0088)

- `wire s : bool @Slow`, `let x : u8 @Fast = e` (modül ve blok),
  `reg r : u4 @Slow = 0` — portta olduğu gibi alan açıklaması. Açıklama
  DENETLENİR: sürücü/değer başka alandaysa E3001, tanımsız alan adı
  E3002, `reg(clk)` ile birlikte E0001. Önce `@Slow` bir sonraki satırın
  bilinmeyen niteliği sayılıp W0020 ile atılıyordu — yazım hatalı alan
  adı dahil hiçbir şey denetlenmiyordu. SV değişmez.
- `cdc` şablonunun geçiş teli `wire toggle_s : bool @Slow`. ADR-0084 §5
  bulgu 3 kapandı.

### Değişti — `volt test` proje kökünden özyinelemeli (2026-09-27, ADR-0089)

- Argümansız `volt test` Volt.toml'u bulur ve proje kökünden bütün alt
  dizinlerdeki `*_test.volt`'u koşar; alt dizinden çalıştırmak da bütün
  projeyi koşar. `build/`, `target/`, gizli dizinler, iç içe projeler ve
  kökteki `.gitignore`'un düz dizin girdileri atlanır; `[test] paths =
  ["tests"]` taramayı daraltır. Proje yoksa eski düz tarama.
- Aynı adlı alt dizin testleri ayrı çıktı dizinine
  (`build/sim/<göreli yol>/`).
- Düzeltildi: proje alt dizininde çıplak dosya adıyla `volt check
  x_test.volt` `use` hedefini bulamıyordu (E1011) — manifest araması
  göreli yolun başında duruyordu.
- Şablonlar düz kalır (gerekçe ADR-0089); `Volt.toml` yorumu güncellendi.

### Eklendi — yerleşik primitiflerde struct öğe tipi (2026-09-27, ADR-0087)

- `SyncFifo<Packet, 8>`, `AsyncFifo`, `Ram`, `DualPortRam`,
  `AsyncDualPortRam`, `ShiftRegister`, `HandshakeSync` artık struct `T`
  alır (önce E0003 "a whole struct value in this position"): veri girişi
  bütün struct, veri çıkışı bütün struct. Bellekte ADR-0077 Karar 3
  düzeniyle TEK paketlenmiş sözcük (ilk alan MSB) — alan başına bellek
  değil; Yosys `synth_xilinx`/`synth_ice40` `Packet` ile `u12` için hücre
  hücre aynı (xc7 1×RAMB18E1, iCE40 3×SB_RAM40_4K), BRAM korunur.
- Veri register'ları `T`'nin **varsayılan kodlamasıyla** reset'lenir: enum
  yaprağı ilk varyantın kodu (önce hep 0 — ilk kodu 0 olmayan enum'da
  reset'te geçersiz değer). FIFO ailesinin çıkışı böylece hep geçerli bir
  `T`'dir; RAM ailesinde enum ya da `Trit` yapraklı `T` **E2009** (hiç
  yazılmamış adres ham bit döndürür — ADR-0077 `raw as P` yasağının
  gerekçesi; önce enum `T` sessizce kabul ediliyordu).
- `ShiftRegister<Struct, LEN>.taps` genişliği paketli (`LEN × W`; önce
  struct'ta yanlış 1 bit sayılıyordu).
- `fifo` şablonu elle paketlemeden kurtuldu (`SyncFifo<Packet, 8>`);
  üretilen SV `as u12`/`as Packet` sürümüyle bayt aynı. ADR-0084 §5
  bulgu 1 kapandı.

### Değişti — desendeki ad bir değerdir (2026-09-27, ADR-0085)

- `match` kolunda çıplak ad artık **sabittir**: `const LIMIT` ya da
  generic `const N` ile karşılaştırılır (`LIMIT => ...` ≡ `x == LIMIT`);
  SV etiketi katlanmış değer, sınananın genişliğinde. Volt'ta bağlama
  deseni yok (önceden bağlama sayılıp sv-emit'te E0003 alıyordu; ileride
  bağlama gelse yazım hatası her şeyi yakalayan kola dönüşecekti).
- **E1015** (yeni): desendeki ad port / register / wire / `let` / döngü
  değişkeni. Tanımsız ad E1001 — ad bir enum varyantıysa fix-it
  `State::Idle` (önce sv-emit E0003); kol gövdesindeki aynı ad ikinci
  E1001 üretmez.
- Desen `x == P` gibi tiplenir: `u8` üzerinde `300` artık **E2010**
  (önceden tanısız `8'd300` = 44 — sessiz yanlış donanım); `const`
  değeri sınanana sığmalı (E2010), enum tipli `const` sayıda E2003, aynı
  enum'da varyantını kapsar; `10 => .., LIMIT => ..` W2014.
- Test dilinde tasarım sabitini gölgeleyen `let`/`for` W1002 (tasarım
  diliyle aynı; önce sessiz). Otomatik FSM kontratları sabit adlı kolları
  tanır.
- Sınıf taraması ve golden: examples/templates/tests/ui çıktısı bayt
  aynı; ADR-0084 §5 bulgu 2 kapandı.

### Düzeltildi — cover kipinde otomatik cover yanlış E5001'i (2026-09-27, ADR-0086)

- `volt verify --mode cover` sby'nin bütün "Unreached cover" satırlarını
  okur. Otomatik cover (ADR-0066) yalnız yapısal olarak ölüyse (FSM durum
  grafiğinde resetten yol yok) E5001 + "structurally unreachable" notu;
  sayaç sarma cover'ının yapısal alt sınırı derinliği aşıyorsa "needs
  --depth N" notu (örn. VGA 802/527), diğer kanıtsız otomatik cover'lar
  "not reached within depth" notu — çıkış 0. Kullanıcı cover'ı her zaman
  E5001. JSON `properties[].status` `needs-depth` (+ `min_depth`) /
  `not-reached`.
- Ölçüm: doygun sayacın cover'ı erişilebilir; sorun derinlikti (sarmalı
  255 de düşüyordu). Koşum ofseti 3 (257'de ulaşılamaz, 258'de ulaşılır).
  Korpusta (derinlik 12) otomatik cover'dan E5001 veren dosya 10 → 0;
  kasıtlı ölü kol (ui/fail/71) E5001 kalır. ADR-0084 §5 bulgu 5 kapandı.

### Eklendi — `volt new` / `volt init` ve CI'da doğrulanan şablonlar (2026-09-27, ADR-0084 Bölüm 2)

- **`volt new <ad> [--template <t>]`** yeni dizinde, **`volt init
  [--template <t>] [--name <ad>]`** çalışma dizininde proje başlatır;
  `volt new --list` şablonları listeler. Sonrasında `Next:` satırları
  (`cd <ad>`, `volt check <ana>.volt`, `volt test`).
- **Şablonlar** (`templates/`, ikiliye `include_str!` ile gömülü):
  `minimal` (sayaç, `fn`, invariant + cover; varsayılan), `cdc` (iki saat
  alanı, ham reset, toggle + `sync()`), `fifo` (`SyncFifo` üstünde
  `struct Packet` tamponu, yapışkan taşma bayrağı), `mmio` (`@mmio` LED
  yanıp söndürücü, `match`, C/Rust sürücüleri, AXI4-Lite testi). Yapı
  düz (`Volt.toml` `src = "."`, `volt test` yalnız çalışma dizinini
  tarar), yorumlar İngilizce (ADR-0026), `.gitignore` + README.
- **Ad doğrulaması:** Volt tanımlayıcısı, Volt anahtar sözcüğü değil
  (lexer), ADR-0078 tablosunda (SV, Rust, C/C++) ayrılmış değil; tireye
  `_` önerisi. **Üzerine yazma ve `--force` yok:** dolu dizin ya da
  mevcut şablon dosyası çıkış 2 (çakışanlar listelenir).
- **Kalıcı doğrulama:** `template_tests.rs` her şablonu `volt new` ile
  üretir — gömülü kaynakla bayt aynı, `check`/`build` tanısız (uyarı da
  yok), mmio sürücüleri `check-regmap` ile eşleşir, `volt test` geçer
  (integration işi, `VOLT_REQUIRE_TOOLS=verilator`), `volt verify`
  bmc/prove/cover geçer (verify işi, `VOLT_REQUIRE_TOOLS=sby`).
  `templates/` çıktı doğrulama ağı korpusunda (Verilator `-Wall`, Yosys,
  cc/c++/rustc; işaretsiz). Mutasyon: şablona uyarı üreten satır ve
  yanlış test beklentisi ayrı ayrı testi düşürür.
- README: kısa "Getting started" (`volt doctor` → `volt new` →
  `volt test`).
- Şablonları yazarken bulunan dil sınırları ADR-0084 §5'te:
  `SyncFifo<struct>` E0003, `match` kolunda `const` adı gölgeler (W1002),
  `wire x : T @Domain` W0020, doygun sayacın otomatik wrap cover'ı
  erişilemez.

### Eklendi — `volt doctor`; araç keşfi tek kaynakta (2026-09-27, ADR-0084 Bölüm 1)

- **`volt doctor`**: hangi komutun bu makinede çalışacağını yetenek
  gruplarıyla raporlar — build/check/explain (Volt yeterli), test/run
  (Verilator ≥ 5.0, C++ derleyicisi, make), verify (sby, Yosys,
  boolector; yalnız bitwuzla/yices/z3 varsa `--engine` önerisi), isteğe
  bağlı timing (OpenSTA) ve sürücü denetimi (cc, rustc), Docker (daemon
  çalışıyor mu), proje (`Volt.toml` kökü, WSL `/mnt` uyarısı). Eksik
  yeteneğin altına `volt explain simulation-setup`/`verify-setup`
  konusunun bu işletim sistemine ait kurulum satırı basılır (metin
  kopyalanmaz: `topics::install_steps`). Sürüm sorguları paralel, araç
  başına 5 sn sınırlı (`--timeout`); takılan araç "unresponsive".
  `--format json` (`volt-doctor/1`), `--lang tr`.
- **Çıkış kodu:** 0 (eksik araç yalnız bildirilir); `--strict` ile
  zorunlu yetenek eksik/eski/yanıtsızsa 3 — `volt test`/`verify`'ın eksik
  araç kodu.
- **Araç keşfi tek kaynak — yeni `volt-tools` crate'i:** önceden üç
  bağımsız uygulama vardı (`sim/verilator.rs`, `verify.rs`,
  `tests/tools/mod.rs`) ve ayrışmıştı (sürücü `.bat`'ı tanıyor, ortam
  değişkenindeki çıplak adı tanımıyordu; testler tersi). Şimdi `volt
  test`/`run`/`verify`, `volt doctor` ve `VOLT_REQUIRE_TOOLS` testleri
  aynı fonksiyonu çağırır; arama iki kopyanın birleşimidir, mevcut komut
  çıktısı değişmedi. `VOLT_REQUIRE_TOOLS` 13 aracın adını tanır.
- Testler: `doctor_tests.rs` (sahte PATH: araçsız, tam, eski Verilator,
  yalnız z3, çözücüsüz, takılan araç, `VOLT_VERILATOR` önceliği,
  manifest, Türkçe), `volt-tools` birim testleri, `install_steps`.
  Mutasyon: Verilator aday adı bozulunca 3 doctor testi düşer.


### Değişti — riscv_core ALU ve dallanma fn + match ile; const'ta if katlanır (2026-09-27, ADR-0083 Aşama 3)

- **`examples/riscv_alu.volt`** (yeni kütüphane dosyası): `alu_of` (RV32I
  OP/OP-IMM sonucu) ve `branch_taken` (dallanma koşulu), ikisi de `funct3`
  üzerinde `match` ifadesi. `riscv_core` ALU'yu ve dallanmayı bunlarla
  hesaplar (ADR-0081'de ertelenen taşıma); aynı biçimdeki `sh_ok`,
  `csr_rdata`, `csr_wdata` ve `load_val` de `match` oldu. `riscv_pipeline`'da
  `alu_op` `match`; ortak fn'ler orada kullanılmadı (pipeline ALU'su alt
  küme, dallanması yalnız BEQ/BNE — donanım değişirdi).
- **Kanıt:** üretilen `RiscvCore.sv` bayt-aynı değil (altı blok üçlü
  zincirden `always_comb` + `case`'e iner). Eşdeğerlik iki yoldan: blok
  başına Yosys `equiv` (6/6 blok, blok dışı 244 satır birebir, 6/6 kasıtlı
  hata yakalandı) ve tam çekirdek ABC `dprove` ("Networks are equivalent",
  3012 latch, 32 sn; kasıtlı hata `bmc3` ile 2. çerçevede). ADR-0081'in
  `equiv_simple` akışı tam çekirdekte ALU bitinde ~24 dk ilerlemedi (ölçüm
  ADR'de). `riscv_pipeline` Yosys `equiv` 2103/2103. `volt test` 59/59
  (riscv_core) ve diğer 8 örnek, `volt verify` önce ↔ sonra aynı, Verilator
  `-Wall` temiz. Yosys `stat`: FF/CARRY/DSP aynı, LUT'lar az farklı (iCE40
  `SB_LUT4` 7408 → 7370, xc7 LUT1-6 3169 → 3096; `case` → `$pmux` ile
  üçlü → `$mux` zinciri farklı eşleniyor).
- **Düzeltildi — `const` başlangıcında `if`:** `const N : u32 = if … { 20 }
  else { 3 }` SV'de tanımsız `N` bırakıyordu (ADR-0083 Gelecek iş 6). SV
  üreticisinin sabit katlayıcısı artık `if`, karşılaştırmalar,
  `&&`/`||`/`->`/`!`, `%`, bit işlemleri ve kaydırmaları hesaplar;
  yine de katlanamayan skaler `const` (ör. cast) tanımsız ad yerine
  **E0003** alır (`check` de görür). Aynı düzeltmeyle `enum S : u4 { …,
  B = 1 << 3 }` portlarının tanısız 1 bit inmesi de kapandı.
  `tests/ui/pass/127_const_if_match.volt` çıktı ağında (Verilator + Yosys).
  Bu yapıları kullanmayan 1994 dosyanın çıktısı bayt-aynı.
- README: özellik listesinde `match` ifadesi; "Limitations"ta fn (`match`
  artık fn'de iner, kütüphane dosyası SV yazmaz) ve `match`/`const`
  sınırları güncellendi. `volt explain E0003` (iki dil) katlanamayan
  sabiti anlatır.

### Eklendi — `match` ifadesi ve blok içi `let` (2026-09-27, ADR-0083 Aşama 2)

- **`match` ifadesi donanıma iner** — modül `let`'i/ataması, `on`/`comb`
  içinde, `if` koşulunda, port bağlamasında, fn gövdesinde, kontratta ve
  `const` bağlamında. Yere göre biçim: atamanın ya da `let`'in tüm sağ
  tarafıysa `always_comb`/süreç içinde `case` (hedef her kolda; 4096 kol
  Verilator 0,3 sn), başka konumda `if` ifadesi gibi üçlü zincir.
  Desenler deyimle aynı (literal, `A | B`, `_`, enum varyantı).
- **Tip ve kapsayıcılık deyimle aynı:** sayısal sınananda `_` zorunlu
  (E0014 — önceden ifade match'inde denetlenmiyordu), enum'da her varyant
  ya da `_` (son kol geçersiz kodları da alır), beklenen tip her kola
  itilir (`let r : u9 = match … { 0 => a + b, … }` 9 bitte toplar), tipsiz
  `let`'te farklı tipli kollar E2003 "match arms have different types".
  İç konumda 256'dan fazla kol E0018 ("match'i bir `let`'e verin"),
  sınanan kopyası bütçeyi aşarsa E2027.
- **Blok içi `let`:** `on`/`comb` içinde ara ad — register değil, süreç
  yereli (`always_ff … begin : on_0` / `always_comb begin : comb_0`,
  ayrı bildirim, bildirim noktasında blocking atama). `on`'da register
  okuyan `let` eski değeri görür; `comb`'da bildirim noktasındaki değeri
  tutar. Gölgeleyen ad SV'de yeniden adlandırılır (`a_2`); `let`'e atama
  E4001, SV anahtar sözcüğü adı E1013, struct tipli `let` yapraklara iner.
- **Güvenlik/CDC açığı kapandı:** `comb { if fs { y = sa } else { y = 0 } }`
  koşulun saat alanını denetlemiyordu (aynı donanım `y = if fs { sa } else { 0 }`
  E3001 alıyordu). `comb`'da `if` koşulu, deyim `match`'inin sınananı ve
  kol muhafızı artık atamaya katılır (E3001); muhafız güven seviyesine de
  katılır (E3009). Mevcut 1966 kaynakta (örnekler, testler, gömülü test
  kaynakları) yeni tanı çıkmadı.
- Kontrattaki match'in adları bağlanan SVA modülüne port olur (önce
  eksik kalıyordu); `volt explain` E0014/E2003/E0018/E4001/E0003 iki dilde
  güncellendi. Muhafız (`0 if c =>`) hâlâ E0003.
- Kanıt: çıktı ağı (Verilator + Yosys) 13/13, `volt test` ve `volt verify`
  (boolector, kasıtlı hata yakalandı), Yosys `equiv` deyim ↔ kök ↔ iç
  biçim 97/97 hücre, 16/16 mutasyon; yeni yapıları kullanmayan
  tasarımların çıktısı bayt-aynı.

### Değişti — varsayılan formal motoru boolector (2026-09-26, ADR-0082)

- **`volt verify` varsayılan çözücüsü z3 → boolector.** 62 kontratlı
  tasarım × bmc/prove/cover × 4 çözücü (OSS CAD Suite 2026-09-21, 120 sn
  sınır) ölçüldü: toplam süre bmc 1026 → 435 s, prove 1028 → 529 s, cover
  550 → 133 s; zaman aşımı z3'te 15, boolector'de 4. Kararlar
  (PASS/FAIL/UNKNOWN), karşı örnek döngüleri ve cover adımları dört
  çözücüde aynı (tek istisna ADR-0082'de: prove UNKNOWN'da adlandırılan
  kontrat çözücüye bağlı).
- **`--engine bitwuzla`** eklendi: büyük tasarımlarda en hızlısı
  (`riscv_pipeline` bmc d20: z3 zaman aşımı, boolector 99 s, bitwuzla 6 s)
  ama apt'de ve hdlc/formal'da yok — bu yüzden varsayılan değil.
- Seçilen çözücü kurulu değilse (ör. eski belgeye göre yalnız z3 kurulu)
  araç hatası artık çözücüyü adlandırır ve `--engine` önerir.
- `volt explain verify-setup`: çözücüler bölümü, kurulum `apt install yosys
  boolector`. Zaman aşımı yardımı bitwuzla'yı önerir.
- Değerlendirilip reddedilen: sby çok motorlu portföyü (`-j` < görev×motor
  iken askıda kalıyor, `-j 1` dahil — ölçüldü) ve tasarıma göre otomatik
  seçim (öngörücü yok; kazanan tasarım büyüklüğüyle değişiyor).

### Düzeltildi — fn kütüphane dosyaları ve çıktı kümesi (2026-09-26, ADR-0042 Ek)

- **Yalnız fn/const/tip içeren dosya artık SV yazmıyor.** Önce modülsüz,
  boş bir `<dosya>.sv` üretiliyordu ve Verilator/Yosys `--top-module`
  ile reddediyordu. Şimdi çıkış 0, `0 SV file(s)` ve "bu bir kütüphane
  dosyası" notu (`use <dosya>::<ad>` önerisiyle).
- **`build` ve `verify` yalnız ana dosyadan erişilebilen modülleri
  üretir** (ana dosyanın modülleri + örnekleme kapanışı). `use a::f`
  artık `a.volt`'taki örneklenmeyen modülleri çıktıya eklemiyor; RTL,
  `.sva`, SDC/XDC (ve W0022), `@mmio` sürücüleri ve `verify` görevleri
  aynı kümeye bağlı. Tanılar değişmedi — kütüphane dosyası yine tamamen
  denetlenir. Kalkan fazla çıktılar: `soc/axi.volt`, `soc/timer.volt`,
  `soc/uart.volt` → `Axi4LiteSlave`; `vga/frame_buffer.volt` →
  `VgaTiming`; `tests/ui/multifile/basic` → `Hidden` (ADR-0042 Ek tablosu).
- `examples/riscv_imm.volt`: RISC-V immediate fn'leri tek ortak dosyada;
  `riscv_core` ve `riscv_pipeline` ikisi de oradan alır. Üretilen
  `RiscvCore.sv`, `UartTx.sv`, `RiscvPipeline.sv` tamamen byte-aynı.
- Çıktı ağına (ADR-0079) modülsüz kütüphane fixture'ı:
  `tests/fixtures/fn_library/`.

### Değişti — riscv_core immediate çözmesi fn'lerle (2026-09-26, ADR-0081 Aşama 3)

- `examples/riscv_core.volt`: beş immediate biçimi (I/S/B/U/J) birer saf
  `fn` (`imm_i_of` … `imm_j_of`); modül gövdesi `let imm_i = imm_i_of(instr)`
  satırlarına indi. Üretilen `RiscvCore.sv` `// Source:` satırı dışında
  byte-aynı; Yosys `equiv_make`/`equiv_induct` eski ↔ yeni **2753/2753
  `$equiv` hücresini kanıtladı**, fn gövdesine sokulan kasıtlı hata 1
  kanıtlanamayan hücreyle yakalandı. iCE40 ve xc7 `stat` birebir aynı.
  `volt test` 59/59 (ve diğer 8 örnek), `volt verify` sonuçları değişmedi,
  Verilator `-Wall` temiz. ALU ve dallanma koşulu `match` gerektirdiği için
  taşınmadı.
- `volt explain E0003` (iki dil) fn sınırlarını ve çözümünü anlatır:
  `comb`/blok içi `for`/kontratta bit seçilen parametreye sinyal adı olmayan
  argüman → fn'i modül düzeyi `let`'ten çağır.
- README: özellik listesinde `fn`, "Limitations"ta fn sınırları.
- Bulgu (düzeltilmedi): yalnız fn içeren bir dosya tek başına derlenince
  modülsüz boş bir `.sv` yazılır; Verilator `--top-module` ile reddeder.
  Bu yüzden `riscv_pipeline`'ın aynı immediate'leri ortak dosyadan
  alınmadı (ADR-0081 "Aşama 3 ölçümü").

### Eklendi — fonksiyonlar donanıma iner (2026-09-26, ADR-0081 Aşama 2)

- **`fn` artık donanımda kullanılabilir**: modül `let`'i, atama, örnek
  bağlantısı, `on` ve `comb` blokları, blok içi `for`, iç içe fn çağrısı
  ve kontratlar (`invariant`/`cover`, her SVA kipi ve `volt test`
  izleyicisi). Önce her çağrı `check`'te ve `build`'de E0003 veriyordu,
  fn gövdeleri hiç tip denetiminden geçmiyordu.
- **Anlam: saf kombinasyonel** — gövde `let`'ler + son ifade; dönüş tipi
  ve son ifade zorunlu, `return` yok. Gövde imzaya karşı **bir kez,
  tanımda** denetlenir; çağrı imzayla tiplenir (arity E2003, argüman
  parametre tipine check, çağrının tipi dönüş tipi). Domain, trust ve L1
  gecikmesi çağrı yerinde argümanların birleşimidir (farklı saat alanı
  E3001, farklı gecikme E5010 çağrı yerinde).
- **SV: çağrı yerinde açılım** — `function` üretilmez. Tel kipinde her
  çağrı `<fn>_<k>`, fn'in `let`'leri `<fn>_<k>_<let>`, doğrudan
  yazılamayan argüman `<fn>_<k>_<param>` telleri, başlarında
  `// <fn>(<argümanlar>) — <dosya>:<satır>` yorumu; ara değerler dalga
  formunda ve netlistte öngörülebilir adlarla görünür. `comb`, blok içi
  `for` ve kontratlarda ikame kipi (tel yok, genişlik SV boyut
  dönüşümüyle korunur). Hijyen çözüm tabanlı: gövdedeki const, çağıranın
  aynı adlı sinyaline bağlanmaz; iki kip aynı değeri üretir. fn çağrılmayan tasarımların çıktısı
  byte-aynı (golden, 473 dosya).
- YENİ **E2015** fn'in sonucu yok (dönüş tipi ya da son ifade eksik),
  **E2016** fn kombinasyonel değil (gövdede `reg`/`on`/`comb`/atama/
  örnek/`sync()`, imzada `clock`/`reset`), **E3015** fn gövdesinde
  `declassify` (düşürme çağıranda, sonuca yazılır), **E4013** özyineli fn
  (doğrudan/karşılıklı; döngüdeki her fn, döngü yolu notuyla). Hepsi iki
  dilde + `volt explain`; E2027 açılım bütçesi fn açılımını da kapsar
  (çağrı yerinde, üstel çağrı ağacı `check`'te milisaniyede reddedilir).
- Bu turda E0003: generic fn, fn kontratı (`requires`/`ensures`), fn
  gövdesinde `for` ve `match` ifadesi (tanımda, çağrı sayısından bağımsız
  bir kez), dizi dönüş tipi, imzada `Delayed`/`struct port`. Const
  bağlamında çağrı E2021, test dilinde çağrı E8505 kalır.
- LSP: hover ve tamamlamada fn imzası (`fn imm(instr: u32, f: Fmt) ->
  u32`), tanıma git protokol testiyle.
- İç: ADR-0069'un Tarjan algoritması ortak `volt_ast::graph`'a taşındı
  (tip çizgesi çıktısı bayt-aynı); `MAX_DEPTH` ve `MAX_EXPANSION_NODES`
  tek tanım `volt-ast`'te.
- Testler: ui/pass 112-118, ui/fail 143-164, `tests/ui/multifile/fn`,
  parite sondaları `fn01`-`fn10`, `fn_tests.rs`, `fn_semantic_tests.rs`,
  `inline_emit_tests.rs`; Verilator `-Wall` + Yosys (çıktı ağı), `volt
  test` ve `volt verify` Docker'da.

### Düzeltildi — derin girdide yığın taşması (abort) (2026-09-25, ADR-0080)

- **Derleyici derin girdide artık çökmüyor.** 30 000 terimlik `a + a + …`
  zinciri (ADR-0068 §6 bulgusu) generic şablonda klonlayıcıda, düz
  modülde denetimde yığını taşırıyordu; Rust'ta bu panik değil süreç
  sonudur (abort) ve dil sunucusunu da öldürür. Kalıcı regresyon
  girdilerinden 11'i eski ikiliyi abort ettiriyor (debug, Windows; eşikler
  137–1 718 kat: sol zincir, `as`/alan zinciri, parantez, `if` ifadesi, iç
  içe `match`, desen, dizi tipi, `else if` zinciri, tip takma adı zinciri,
  generic şablon). Şimdi hepsi **tek bir E0018** ile < 0,15 s içinde
  sonuçlanır.
- **Yeni tanı E0018** (iki dilde, `volt explain E0018`): iç içelik ya da
  zincir 256 katı aşıyor. Parser bu derinlikten fazla ağaç kurmaz; sol-
  birleşimli operatör, `.`/`[]`/`as` ve `else if` zincirlerinde her halka
  bir kat sayılır (eski sınır yalnız parser özyinelemesini sayıyordu).
  Tip takma adı / struct / enum zinciri açıldığında sınırı aşan bildirim
  de E0018 alır. Gerçek tasarımların en derini 18 kat.
- **Sınırda kaskad yok:** eski sınır tek token atlayıp yüzlerce E0001
  üretiyordu (iç içe `if` blokları 40 000 katta zaman aşımına giriyordu);
  şimdi derin grup bütünüyle atlanır, dosya başına tek tanı.
- **Derleyici her platformda 64 MB'lık yığında koşar** (`volt` komutları,
  dil sunucusunun işçileri, `parse`): sınırdaki ağacı debug derlemede
  yürümek ~1,8 MB ister, Windows ana iş parçacığı 1 MB'tır.
- Geçerli tasarımların `check`/`build` çıktısı değişmedi (457 dosya, sıfır
  fark). Test dili ifadelerinin derinlik sınırı 200'den 256'ya çıktı
  (aynı sayaç).
- Kalıcı regresyon: `tests/fuzz_regressions/stack_*` (14 girdi); sürücü
  testleri `volt`'u ayrı süreçte koşturur, abort çıkış kodu olarak yakalanır.

### Düzeltildi — açılım bütçesindeki delik, fuzz bulgusu 3 (2026-09-25, ADR-0068 §6, #40)

- **Açılım düğüm bütçesi artık açılımın yazdığı HER şeyi sayar.** Önce
  yalnız deyim + ifade sayılıyordu; `for` açılımı desen, tip ve blok
  arenalarını da her yinelemede kopyalıyordu. Gecelik fuzz girdisi (hata
  kurtarmanın bıraktığı desen ağacı, üç iç içe `for`) 1,47 GB'a çıkıyordu;
  şimdi 4 MB, 0,01 s. Sayaç bir arena listesi değil yazma kapısıdır
  (`AstWriter`): klonlayıcı AST'ye yalnız sayılan kapıdan yazabilir,
  yeni bir arena bütçenin dışında kalamaz.
- **Generic monomorfizasyon aynı bütçeye bağlandı.** Monomorf klonları hiç
  sayılmıyordu (`B<4096>` × 400 terimlik gövde: 429 MB). Bütçe
  (`MAX_EXPANSION_NODES`, 262 144 düğüm) artık derleme birimi başına ve
  `for` açılımıyla ortak; aşımda tek E2027, sonradan atlanan döngü ya da
  örnekleme de tanısız kalmaz.
- **Kopyalanan dizge baytı da bütçeden düşer** (64 bayt = bir düğüm):
  3 900 karakterlik tek bir ad, düğüm bütçesine takılmadan 459 MB
  kuruyordu; şimdi 10 MB, E2027.
- **Hata kurtarma düğümü taşıyan `for` gövdesi bir kez açılır.** Parse
  hatası anlamsal aşamaları durdurduğundan kopyaların bilgi değeri yoktu;
  aynı tanılar zaten tek tanıya katlanıyordu.
- Geçerli tasarımların `check`/`build` çıktısı değişmedi (457 dosya, 271
  üretilmiş SV/SVA/SDC — 454'ünde sıfır fark; değişen üçü fuzz girdisi).
- Kalıcı regresyon: `tests/fuzz_regressions/oom_for_pattern_clone_budget_*`.

### Eklendi — çıktı doğrulama ağı (2026-09-25, ADR-0079 Bölüm 1)

- **Üretilen her çıktı CI'da gerçek tüketicisine verilir** (`volt-driver`
  `output_net_tests`, `scripts/sta/sweep.py`): korpus `tests/ui/pass`,
  `examples/`, `tests/fixtures` (122 tasarım). SV ve SVA (`.sva` + bind,
  satır içi) → Verilator `-Wall`; SV → Yosys (`hierarchy -check`, `proc`,
  `check -assert`); XDC → Tcl kapısı; SDC (iki stil) → OpenSTA `read_sdc`,
  her `get_cells` bir hücre bulmalı; C başlığı → `cc`/`c++ -Werror
  -pedantic`; Rust → `rustc -D warnings`; regmap JSON → `volt-regmap/1`
  şeması + `volt check-regmap`. Hata her zaman, `-Wall`/Yosys uyarısı
  gerekçeli işaret yoksa düşürür (`//~ LINT-ALLOW`, `YOSYS-ALLOW`,
  `SYNTH-SKIP`, `NET-SKIP`; bayat işaret de düşürür).
- **Ağın ilk koşuda bulduğu derleyici hataları düzeltildi:** tekli işleç
  + boyut dönüşümü (`-9'(a)`) Yosys'te hataydı → `-(9'(a))`; alt modül
  portundan başlayan senkronizör kısıtı `-from [get_pins …]` OpenSTA'da
  geçersiz başlangıç noktasıydı ve yok sayılıyordu → `-through`; `.sva`
  kontrol modülü ve okunmayan yerleşik primitif çıkışı Verilator `-Wall`
  kirliydi → susturma (ADR-0072 kuralı primitiflere).
- **CI:** Verilator lint işi runner imajıyla kayan apt Verilator (5.020)
  yerine formal/timing işleriyle aynı sabitlenmiş OSS CAD Suite'i kullanır
  (5.020, geçerli SV olan 64'ten uzun dizi sıfırlama döngüsünü derleyemiyor).

### Düzeltildi — hedef dilin ayrılmış sözcüğü olan adlar (2026-09-25, ADR-0078)

- **SystemVerilog anahtar sözcüğü artık SV adı olamaz: YENİ E1013.**
  Önce `out packed : u32` ya da `reg table` için `volt check` ve
  `volt build` temizdi, üretilen SV her araçta sözdizimi hatasıydı. Denetim
  IEEE 1800-2017 Annex B'nin 248 sözcüğüyle (Verilog-2005'i kapsar), adın
  SV'de aynen geçtiği her bildirimde (modül, extern modül ve portu, port,
  `reg`, `wire`, `let`, modül örneği, `const`) ve Volt'un `_` ile kurduğu
  bileşik adlarda (struct yaprağı, bundle alanı, enum localparam'ı, örnek
  çıkış teli — `pulsestyle` + `ondetect` → `pulsestyle_ondetect`; ileti
  birleşimi adlandırır). Ad yeniden adlandırılmaz ya da kaçırılmaz: dış
  port adı yazdığınız ad kalır. SV'ye adsız inen adlar reddedilmez
  (`p_packed`, `release_force`, `edge_0`, yerleşik primitifin `buf_mem`'i);
  büyük/küçük harf duyarlı (`Packed` geçerli). Emitter'da bir güvenlik ağı
  üretilen metinde ad olarak yazılmış anahtar sözcüğü de yakalar.
  `check` = `build` = LSP (ADR-0070).
- **`@mmio` register/alan/modül adı Rust ya da C/C++ anahtar sözcüğü
  olamaz (E1013):** `mod`, `loop`, `yield`, `default`, `class`, ...
  üretilen sürücüde metot/parametre adıdır ve derlenmezdi.
- **Verilator C++ sözcüğü olan portlar** (`interrupt`, `char`, `stack`):
  SV geçerli, reddedilmez. Verilator bunları üst modülde `__SYM__<ad>` yapıp
  SYMRSVDWORD ile (varsayılan ölümcül) duruyordu ve `volt test` düşüyordu.
  Artık port bildirimi `verilator lint_off SYMRSVDWORD` ile sarılır (yorumla)
  ve Volt'un testbench'i `__SYM__<ad>` üyesini kullanır.
- **YENİ E8513:** üst modül portu Verilator'ın ürettiği model sınıfının bir
  üyesiyle aynı adı taşıyorsa (`eval`, `name`, `trace`, `rootp`, ...)
  model C++'ı derlenmez; `volt test` (test dosyasında `volt check` de) ve
  `volt run` Verilator'dan önce bildirir.
- İki dilde ileti + `volt explain E1013`/`E8513`.
- Mevcut kod taraması: `tests/ui/pass/10_explicit_cast` (`small`/`large`
  portları), `tests/ui/fail/54_inout_unsynchronized` (`out bit`) ve bir
  struct testi (`out bit`) geçersiz SV üretiyordu; adları değiştirildi
  (eski 10 → `ui/fail/122`). Örneklerin hiçbiri etkilenmedi.
- Kanıt: golden (PR #36 sonrası `main`, `--emit=sva,rust,c,regmap,sdc`)
  önceden var olan bütün geçerli tasarımlarda byte-aynı; Verilator 5.050
  (Docker) lint `-Wall` temiz ve `volt test` C++ sözcüklü portlarla geçti;
  mutasyon 14/14; Rust/C sürücüleri `rustc`/`gcc`/`g++` ile derlendi.
- Yan bulgu (düzeltilmedi): `@mmio` alanı `raw`, Rust sürücüsünde
  `{reg}_raw` erişimcisiyle çakışıyor (`ctrl_raw` iki kez).

### Düzeltildi — `@mmio` sürücü ad çarpışmaları, araçsız CI atlaması (2026-09-25, ADR-0079 Bölüm 2–3)

- **İki `@mmio` adı sürücüde aynı tanımlayıcıya inerse YENİ E1014.**
  `ctrl.raw` ↔ `ctrl_raw()`, `irq.status_rx` ↔ `irq_status.rx`, `ctrl` ↔
  `Ctrl` sabitleri, `new`/`read`/`write` register'ı ↔ Rust sürücüsünün
  kendi adları, `h`/`base` ↔ C `<MOD>_H`/`<MOD>_BASE`, C setter parametresi
  ↔ makro ya da `uint32_t`, snake_case adı aynı iki modül (birbirinin
  `build/sw/` dosyasının üzerine yazıyordu). Ad sessizce değiştirilmez
  (ADR-0078); kural `volt_ast::mmio_names`'te tek kaynak, üreticiler de
  oradan adlandırır.
- **`word` adlı alanın setter'ı artık doğru:** Rust'ta gövde yereli
  `let word` parametreyi gölgeleyip ESKİ sözcüğü yazıyordu (derleniyordu),
  C'de yeniden bildirim hatasıydı. Yerel bu durumda `current` olur; başka
  hiçbir çıktı değişmez.
- **`VOLT_REQUIRE_TOOLS`:** araçlı CI işlerinde zorunlu araç yoksa test
  atlanmaz, düşer (yazım hatası da düşürür). Tarama, CI'da hiç koşmayan
  testleri buldu: `sim_bounds_tests` ve `struct_tests`'in Verilator yolları
  ile `cli_tests`'in gerçek sby testleri yalnız araçsız işte çalışıyordu.

### Belgelendi — ADR-0077 Aşama 3 ölçümü (2026-09-25)

- ADR-0077'ye riscv_core sentez tablosu, Yosys'in satır/ad duyarlılığı
  bulgusu, 2721/2721 `$equiv` eşdeğerlik kanıtı ve kasıtlı mutantın
  yakalanması eklendi.

### Değişti — riscv_core komut alanları struct'lı (2026-09-25, ADR-0077 Aşama 3)

- `examples/riscv_core.volt`: elle dilimlenen alanların (`opcode`,
  `rd_i`, `f3`, `rs1_i`, `rs2_i`, `f7`) yerine RISC-V R-tipi şemasını
  birebir okuyan `struct RType` ve `let ins : RType = instr as RType`
  (ilk alan MSB: `funct7[31:25] … opcode[6:0]`); `is_m` artık
  `ins.funct7 == 1`. Anlık değerler biçime göre dağınık bitlerdir, açık
  kaydırma olarak kaldı. `riscv_pipeline` taşınmadı: aşama değerleri
  alan alan iletilir, struct kullanılmayan alanları da boru hattı
  register'ına taşırdı (donanım değişirdi); AXI/Handshake payload'larına
  dokunulmadı (ADR-0077 Karar 1).
- Kanıt: `volt test` riscv_core 59/59 (C programı dahil) ve diğer 8
  örnek; `volt verify` prove 3 / bmc 10 (44 property) ve cover 12 (aynı
  14 cover erişildi, aynı 2'si derinlik dışı) önce ve sonra aynı;
  Verilator `-Wall` temiz (RiscvCore, HelloSoc). Yosys eşdeğerlik
  denetimi (`equiv_make` + `equiv_induct`) eski ve yeni RiscvCore'un
  2721/2721 `$equiv` hücresini kanıtladı; kasıtlı bir mutant yakalandı.
- Sentez sayıları birebir değil (iCE40 7418 → 7408 SB_LUT4; xc7 6123 →
  6112 hücre; FF, CARRY, DSP aynı). Struct'lı SV, aynı adlarla yazılmış
  struct'sız sürümle yalnız yorum satırlarında ayrışır: iCE40 sayıları
  ikisinde aynı; xc7'de kalan fark tek düzen yorumu satırının kaydırdığı
  kaynak satır numaralarından gelir (yorum silinince sayılar aynı).
  Yani fark struct'tan değil ad/satır değişiminden: Yosys'in LUT
  eşlemesi bunlara duyarlı.
- README Limitations: struct satırı güncellendi; struct dizisinin BRAM
  ölçümüyle ertelendiği eklendi.

### Eklendi — struct sinyal tipi (2026-09-24, ADR-0077 Aşama 2)

- **Düz `struct` artık bir sinyal tipidir**: port (modüller arası dahil),
  `reg`, `wire`, `let` (tipli ve tipsiz), `const`, `struct port` bundle
  alanı, kontrat, `prev()`, `sync()`. Alan tipleri `uN`/`iN`/`bits<N>`/
  `bool`/`Trit`/enum/dizi/iç içe struct. Önce `volt check` "not supported
  yet", `volt build` E0003 veriyordu.
- **SV eşlemesi B — alan başına bir sinyal** (bundle kuralı): `p : P` →
  `p_a`, `p_s`, `p_i_x`, …; grubun başında düzen yorumu
  `// struct P p : a[11:8] s[7:6] …`. Bütün atama yaprak başına, `p == q`
  → `{p_a, …} == {q_a, …}`, `p as uN` → birleştirme, `raw as P` → dilimler,
  örnek bağlantısı yaprak başına, `sync(p)` yaprak başına senkronizör ve
  hedefli SDC satırı. Modülün okumadığı yaprak alan başına Verilator
  `UNUSEDSIGNAL` susturmasıyla sarılır. Struct kullanmayan tasarımların SV
  ve tanıları byte-aynı (golden, 381 dosya).
- **Bit düzeni: ilk alan MSB** (SV `packed struct` ile aynı) — `as`, test
  raporu ve LSP hover'ının tek tanımı (`volt_ast::struct_layout`).
- **Tip kuralları:** literalde her alan tam bir kez; `==`/`!=` aynı
  struct; sıralama, aritmetik, bit düzeyi, `~`/`-` E2003; `p as uN`
  yalnız `N ≥ W`; `raw as P` yalnız `N == W` ve enum/`Trit` alanı yoksa
  (E2009, öneri: alan alan kur); struct register'ının reset değeri sabit
  (E2021). Tanılarda struct'ın adı (`'P' and 'Q'`, `'struct'` değil).
- YENİ **E2013** geçersiz struct bildirimi (alansız struct, alanda
  `@Domain`, `struct port` tipli alan), **E2014** literalde eksik/yinelenen
  alan, **E4012** parça parça sürülen sinyalin sürülmeyen alanı — sayısal
  vektörlerin sürülmeyen bitleri de (`y[3:0] = a` → "bits 4..=7 of 'y' are
  never driven"; Verilator'ın UNDRIVEN dediği ama Volt'un sessiz kaldığı
  durum). Hepsi iki dilde + `volt explain`.
- Genişleyen tanılar: bilinmeyen alan erişimi E1008 (önce sessiz),
  yinelenen alan adı E1003, iç içelik bütçesi E4010, E4001 alan yolunu
  adlandırır (`'p.a' is already driven`), W3003 çok bitli struct
  `sync()`'ine de. Parantezsiz struct literali `if`/kontrat koşulunda E0001
  + `(P { … })` önerisi. Bütün Handshake payload'ı değer olarak
  (`p <= req.data`) E0003 — önce yanıltıcı "undefined name: 'req'".
  Struct dizisi, generic struct sinyali, bütün struct üzerinde `match`
  E0003 (ertelendi). Düz struct alanında `@Domain`'den sonra gelen `in`
  yön ihlali artık E0001 (önce sessizdi).
- **Test dili:** `dut.q.a` okuma, `dut.p.a = 3` yazma, `dut.p = P { … }`
  bütün yazma, `assert_eq(dut.q, P { … })` bütün karşılaştırma (≤ 64 bit);
  düşen iddianın raporu alan adlarıyla: `left:  P { a: 3, b: true }` …
  `differs: a`.
- **LSP:** struct sinyalinde hover düzeni (`a: u4 [11:8]`, …), alan
  erişiminde `p.i.x : u3 — bits [4:2] of p`; iç içe `p.i.` tamamlaması.
- Modül seviyesi `let p = P { … }` (P düz struct) artık struct literali
  (önce örnekleme sanılıyor, tipsiz kalıyordu).

### Eklendi — extern modül kaynakları (2026-09-24, ADR-0076)

- **`@source("rtl/foo.sv")` extern modülün SystemVerilog gövdesini
  adlandırır**; `volt run`, `volt test` ve `volt verify` dosyayı
  Verilator'a / SymbiYosys'e üretilen SV'den önce verir. Önce extern
  kullanan tasarım simüle ya da doğrulanamıyordu (verify: Yosys "module
  not part of the design" → "tool error", çıkış 3). Yol `.volt` dosyasına
  göre göreli, proje kökünde kalmalı (`read_hex` kuralı, ADR-0061 tavanı).
  Uçtan uca (gerçek Verilator + sby): `tests/fixtures/extern_source`.
- YENİ **E1012**: `@source` dosyası yok ya da projenin dışında (`check`,
  `build`, editör); örneklenen extern'ün `@source`'u yok (yalnız `run`,
  `test`, `verify` — `build`/`check` kaynak istemez, çıktıları değişmedi).
  Biçim hatası (`@source` extern dışında, string olmayan argüman) E0009.
- **Flop'suz modülün reset portu**: alanında reset olan ama register'ı
  olmayan modül `rst` portunu arayüzde tutar (arayüz gövdeden değil saat
  alanlarından türer); yalnız o port satırı Verilator `UNUSEDSIGNAL`
  susturmasıyla sarılır — `-Wall` temiz. 12 test tasarımında yalnız bu
  yorum satırları değişti; `examples/` aynı.
- Extern içi CDC için SDC kısıtı ÜRETİLMEZ (iç hücre adları bilinmez;
  tahmini kısıt gerçek ihlali gizleyebilirdi): hedefli stilde yol
  zamanlama aracında raporlanır, gizlenmez (ADR-0076 §2).

### Düzeltildi — yanıltıcı raporlar ve tanı kalitesi (2026-09-24, ADR-0075)

- **`volt verify` sby'nin beş durumunu ayırır.** prove kipinde tümevarım
  tamamlanamayınca (sby `UNKNOWN`) rapor "tool error (exit code Some(4))"
  ve çıkış 3 idi. Artık: `PASS` 0, `FAIL` 6 (E5001), `UNKNOWN` **7**
  (YENİ **E5002** "contract not proven: the induction step failed",
  kanıtlanamayan kontrata işaret eder; yardım "try a larger --depth, or
  add an invariant that makes the property inductive"; tümevarım izi
  `<görev>_induct.vcd`), `TIMEOUT` **8**, `ERROR` 3 ("sby status ERROR" +
  "this says nothing about the contracts"). Birden çok durumda öncelik
  6 > 3 > 8 > 7. Yeni `--timeout <sn>` (görev başına; varsayılan yok,
  `.sby` bayraksız aynı). JSON `status` alanları `unknown`/`timeout` alır.
  `cli-contract.md` §2/§8a güncellendi.
- **Enum `default` yorumu**: `2^n` varyantlı (yoğun) enum'da SV yorumu
  artık "(and invalid codes)" demez — geçersiz kod yoktur. Yalnız yorum
  değişti (UartTx, ui/fail/89).
- **İki kod, tek bulgu**: yazılıp okunmayan register W1004 **ve** W4002
  ile aynı iletiyi iki kez alıyordu (payload'a özgü değil — her register);
  sürülüp okunmayan `wire` W1001 + W4001. W1001/W1004 kalır; W4001/W4002
  kodları "ayrılmış, üretilmez" olarak belgelendi. Tarama: kaynak metni +
  373 dosyada aynı konumda farklı kod — başka çift yok (W1004 + W3001 iki
  ayrı bulgu).
- **Çözümleme hatalı birimde enum E0014**: E1xxx tip denetimini
  kapatınca yol desenli enum `match`'inin kapsayıcılık hatası kayboluyordu
  (sayısalınki görünüyordu). Kesin durumlar artık kapı arkasında da
  bildirilir; emin olunamayan desen sessiz kalır (parite sondaları
  e26-e29). `fn` gövdesi tip denetiminden geçmediği için orada düzeltilmedi
  (ADR-0075 §4).
- **Sayısal `match`'te yinelenen kol W2014 alır** (`1 => a, 0x1 => b`),
  enum'daki gibi; kol SV `case`'ine de yazılmaz. Kural `volt_ast::match_cover`.
- **Aşama adları kullanıcı metninden kalktı**: sayısal E0014 notu ("...
  arrives with F3"), E5014 açıklaması ("F0's rule"), `volt --help`
  (`F4b`, `F5a`) — 5 ileti, 8 dizge.
- **Bundle alanı kaynak adıyla**: W1001/E4001/E4002 `hs_data` yerine
  `hs.data` der; W1001 önerisi `_hs` (bundle portu); E4011 literal anahtarını
  (`hs_ready`) korur ve `(bundle field 'hs.ready')` ekler.
- `docs/spec/` E2005 atıfları ADR-0072'ye göre güncellendi (6 yer).

### Değişti — örnek FSM'ler enum'lu (2026-09-24, ADR-0074 Aşama 3)

- `examples/uart_tx.volt` (`enum TxState`, 4 durum) ve
  `examples/i2c/i2c_master.volt` (`pub enum I2cState`, 7 durum) durum
  register'ını enum'a taşıdı; `match`'ler kapsayıcı, `_` kolu yok (son kol
  SV `default`). i2c'nin `out state` portu ve test tezgâhının `m_state`'i
  `I2cState` tipli (modüller arası enum portu); testler
  `assert_eq(dut.m_state, I2cState::Stop)` yazıyor.
- **Donanım aynı** (Yosys `stat`, bütün hücre türleri birebir):
  UartTx `synth_ice40` LUT 50 / FF 28, `synth_xilinx` LUT 34 / FF 28;
  I2cMaster `synth_ice40` LUT 88 / FF 60, `synth_xilinx` LUT 58 / FF 60 —
  sayılı ve enum'lu sürümde aynı. Simülasyon cover sayaçları da aynı
  (uart 4/4, i2c 12/12 test).
- i2c'nin elle yazılmış `state_r < 7` değişmezi kaldırıldı; aynı bilgi
  otomatik F1 "durum geçerli" değişmezi olarak üretiliyor (property sayısı
  24 → 24). uart 4 durumla 2 biti doldurduğu için F1 üretilmez. Formal
  süreleri (3 tekrar) gürültü aralığında; en küçük `prove` derinliği iki
  sürümde de 2.
- `riscv_core` taşınmadı: opcode'lar komut bitlerinden `u7` dilim olarak
  gelir, karşılaştırmalar `match` değil `==`; enum ile her kullanımda
  `(Op::Lui as u7)` dökümü gerekirdi (`opcode == Op::Lui` E2003).
- README: enum özelliği ve Limitations'ta struct/payload'lı enum ayrımı.

### Eklendi — enum'lar donanıma iner (2026-09-24, ADR-0074 Aşama 2)

- **Birim varyantlı enum sinyal tipi**: `enum State { Idle, Run, Done }`
  port (modüller arası dahil), `reg`, `wire`, `let` ve `const` tipi olur;
  önce `volt check`/`build` E0003 veriyordu. Kodlama ikili, bildirim
  sırasıyla, genişlik `max(1, clog2(n))`. Açık değer + taban tipi
  (`enum Op : u7 { Load = 0b0000011, ... }`) desteklenir.
- **SV eşlemesi**: sinyal düz `logic [W-1:0]`, varyant modül yerel
  `localparam <Enum>_<Varyant>` (yalnız modülde adı geçenler — Verilator
  `-Wall` UNUSEDPARAM; enum başına kodlama tablosu yorumu), bildirimlerde
  `// State` yorumu, `e as uN` → `N'(e)`. Ayrı `.sva` dosyası kendi
  `localparam`'larını taşır. Enum kullanmayan tasarımların SV'si değişmez.
- **Kapsayıcı `match`**: enum sınananında bütün varyantlar adlıysa `_`
  isteğe bağlıdır; son adlı kol SV `default:` olur (geçersiz kodlar da
  oraya gider — bilgi notu yerine SV yorumu ve `volt explain E0014`).
  Eksik varyant E0014 ("missing State::Stop"); sayısal `match` kuralı
  değişmez.
- **Tip kuralları**: aynı enum ile `==`/`!=`; sıralama, aritmetik, bit
  işlemleri, bit seçimi E2003; `enum as uN/bits<N>` (`N ≥ W`) serbest, dar
  hedef ve `uN as Enum` E2009 (öneri: çözme `match`'i). Tanılar `'enum'`
  yerine enum adını gösterir.
- **YENİ E2030** (geçersiz enum kodlaması: karışık açık/örtük değer,
  yinelenen değer, varyantsız enum, işaretli/dar taban tipi) ve **YENİ
  W2014** (erişilemez `match` kolu); E1003 yinelenen varyant adı ve SV ad
  çakışması, E2010 taban tipine sığmayan/negatif değer.
- **E0003 kalanlar**: payload'lı, generic enum ve enum dizisi sinyal tipi
  olarak; enum tipli `@mmio` alanı (önce E0015); çıplak varyant deseni
  (`Idle =>`, öneri `State::Idle`).
- **Otomatik kontratlar (ADR-0066)**: enum FSM'lerde F1 "durum geçerli"
  değişmezi (`n < 2^W` ise), geçiş cover'ları varyant adlarıyla, joker
  kaynağı adı geçmeyen varyantlar. Çok bitli enum `sync()` W3003 alır.
- **Test dili ve rapor**: `State::Idle` test değeri; `assert_eq`
  başarısızlığı `left: 1 (Phase::Go)`, geçersiz kodda `(State: invalid
  code)`; başka enum'un varyantıyla karşılaştırma E8511.
- **LSP**: varyant hover'ı `State::Run = 2'd1` + `enum State (2 bit)`,
  `State::` sonrası varyant tamamlaması.

### Düzeltildi — erişilemez `_` kolu için yanlış E5001 (2026-09-24, ADR-0074 yan bulgu 2)

- ADR-0066 F3, sayısal FSM'de adı geçen literaller yazılan her değeri ve
  reset değerini kapsıyorsa `_` kolundan geçiş cover'ı üretmez; önce doğru
  tasarım `volt verify --mode cover`'da E5001 alıyordu.
- İngilizce E2003 iletisinde tamsayı literali artık "integer literal"
  (önce Türkçe "tamsayı literali").

### Düzeltildi — sessiz çift sürücüler E4001 verir (2026-09-24, ADR-0073)

- **`let` başlangıç değeri bir sürücüdür**: `let v = a` sonrası `v = b`
  (modül seviyesi, `comb`, `on`, `for` gövdesi, boru hattı aşama `let`i)
  artık E4001; önce SV `wire v = a; assign v = b;` sessizce üretiliyordu.
- **Kısmi hedefler bit aralığıyla karşılaştırılır**: dizi elemanı, bit,
  aralık ve parça seçimi (`+:`/`-:`) atamaları farklı bloklardan aynı
  bitleri sürerse E4001 (`arr[0]` iki kez, `arr = a` + `arr[1]`, `y = a` +
  `y[0]`, `y[7:4]` + `y[5:0]`, `comb { for … arr[i] }` + `arr[1]`); ayrık
  bitler geçerlidir. Tanı çakışan bitleri not olarak verir.
- **Giriş portuna atama** E4001 (ikincil etiket port bildirimi: "üst
  modül sürüyor"); önce `assign a = b` üretiliyordu.
- **inout/opendrain hattına push-pull atama** E4001: alt modülün çift
  yönlü portuna bağlı wire ayrıca atanırsa; iki çift yönlü port aynı
  hatta geçerli (üç durumlu veri yolu).
- E4001 iletisi iki sürücünün konumunu, sürücü türüne göre öneriyi ve
  `for` açılımında kaynak adını (`t_0` değil `t`) gösterir. Denetim tek
  yerde (`volt_hir::drivers`); `check`, LSP ve `build` aynı tanıyı verir.
  `examples/` ve `tests/ui/pass/` içinde gerçek çift sürücü çıkmadı.

### Düzeltildi — küçük tanı hataları ve HybridTb Verilator uyarıları (2026-09-24, ADR-0072)

- **Açılmış `for` gövdesinde kaynak adı**: W1001, E1003, W1002/W1003 ve
  örnek bağlantı tanıları üretilmiş adı (`unused_0`, `pe_1`) değil
  kullanıcının yazdığı adı gösterir; kopyalar tek tanıya katlanır ve
  `_` önerisi kaynağa yazılabilir (önce `_unused_0`).
- **YENİ E4011 — örnek portu bağlantı hatası**: bağlanmamış giriş/saat,
  literalde bağlanan çıkış, ifadeye bağlanan inout, üst modülde eksik
  reset, `inst.port = ...` artık E4011 (önce "Literal width cannot be
  determined" başlıklı E2005). Sabit olmayan `for` sınırı ve sabit dizi
  elemanı E2021, blok `for` sınır aşımı E2027, sabit dizi eleman sayısı
  E2003. E2005 yalnız genişlik/uzunluk belirlenemeyen durumlar; başlığı ve
  `volt explain` metni buna göre.
- **Blok içi `for` ters aralık** (`for i in 5..2`) E2028 verir; önce
  sessizce sıfır yineleme üretiyordu.
- **`sync()`/`sync3()` argüman sayısı** E2003 ("'sync3()' takes 2
  arguments (source, destination clock), 3 given"); önce E0003 "not
  supported yet" ve `sync3` için de "sync()" diyordu.
- **Ölü reset zinciri üretilmez**: ham reset'i yalnız çocuğa geçiren
  flop'suz ara seviye (examples/hybrid_accel HybridTb) artık bırakma
  zinciri üretmez ve SDC/XDC var olmayan hücreleri kısıtlamaz.
- **Okunmayan örnek çıkışları** SV'de `verilator lint_off UNUSEDSIGNAL`
  bloğunda bildirilir. HybridTb `verilator -Wall` temiz (önce 5 uyarı).

### Düzeltildi — `extern module` örnekleri SV'ye inmiyordu (2026-09-24, ADR-0071)

- **Extern örneği derlenir**: `let f = Ext { ... }` artık adlandırılmış
  port bağlantılı SV örneklemesi üretir (bildirilen portlar, bildirim
  sırasıyla; Volt modüllerinden farklı olarak örtük `rst` portu eklenmez).
  Önce her extern örneği E0003 veriyordu; ADR-0047'nin domain denetimi
  çalışıyordu ama denetlenen tasarım SV'ye inemiyordu. Generic extern
  E0003 kalır, mesajı artık nedeni söyler.
- **ui/pass fixture'ları build'den de geçer**: yeni harness her
  `tests/ui/pass` dosyasını `volt build` ile derler; istisna yalnız
  gerekçeli `//~ CHECK-ONLY: <neden>` işaretiyle. 81 dosyadan yalnız
  62_extern_domains derlenemiyordu (gerçek derleyici eksiği).

### Düzeltildi — `check`, LSP ve `build` farklı tanılar veriyordu (2026-09-24, ADR-0070)

- **İlke**: analizde bilinebilen her hata `volt check`'te ve editörde
  görünür; yalnız `build`'de çıkabilenler belirli bir çıktı kipine özgü
  olanlardır (A sınıfı: `--emit=sva` kontrat ifadeleri, `volt test` W5001,
  `--emit=sdc` W0022, yazılım çıktısı/regmap). Kural
  `crates/volt-driver/tests/parity_tests.rs` ile sabitlendi.
- **`volt check` emit doğrulamasını koşar, çıktıyı atar**: SV eşlemesi
  henüz olmayan yapılar (E0003) ve emitter'ın diğer denetimleri artık
  `check`'te de. Ölçüm: sv-emit'in 45 tanı noktasının 23'ü analizde
  bilinebilir olduğu hâlde yalnız `build`'de görünüyordu; 301 dosyalık
  külliyatta "check temiz, build hatalı" dosya 59 → 0. Geçerli tasarımların
  build çıktısı değişmedi (golden 216 dosya birebir).
- **LSP = check**: editör tanıları `volt check` ile aynı yoldan (birim
  yükleyicisi `volt_hir::unit_load` volt-driver'dan taşındı, ortak kapılı
  boru hattı `volt_hir::run_semantic_stages`, çıktısız emit, katlama).
  Önce LSP'de güven seviyesi, zamanlama, Handshake, test ve import
  denetimleri yoktu; `use`'lu dosyada sahte E2005 veriyordu.
- **LSP tanı katlama (ADR-0068 açığı)**: 283 yinelemeli iki hatalı
  tasarım editörde 566 → 2 tanı (168 KB → 1,3 KB); katlama notu mesajda.
  Editör sınırı 200 tanı + W0023 ("`volt check` lists them all").
- **Takma adlar SV'ye iner** (hata düzeltmesi): `type W = u8`, saat,
  dizi ve zincir takma adlar port/reg/wire/let'te çalışır (önce hep
  E0003). Struct/enum port tipi hâlâ desteklenmiyor — artık `check` de
  söyler: "not supported yet: struct type 'P' as a signal type".
- **E0003 metinleri** neyin desteklenmediğini söyler; eskimiş "F0 SV
  generation / F1+" ifadeleri kalktı. Yanıltıcı mesajlar düzeldi: extern
  modül örneği, struct literali, `let` kaskad E2005'i, çift wire E0003'ü,
  eksik zorunlu primitif bağlaması (artık E2005, E0003 değil).
- `Handshake<Handshake<u8>>` / `Handshake<BirStructPort>`: yanıltıcı E1001
  yerine E0003 "a Handshake payload cannot be a port bundle".
- LSP hover: `p : P` (struct/enum adı; önce `p : struct`); bundle portu
  `hs : Handshake<u8>` + açılan portlar.
- W2012 çözümünde üretilmiş ad (`t_0`) görünmüyor.
- `tests/fixtures/parity/` (72 sonda), `tests/ui/pass/92`,
  `tests/ui/fail/83`, `lsp_protocol_tests.rs` (gerçek `volt lsp` stdio).

### Düzeltildi — Özyineli tipler ve generic struct port sessizce kabul ediliyordu (2026-09-24, ADR-0069)

- Issue #21'in iki açığı (ADR-0067 kapsam dışı bırakmıştı): `struct P { d : u8, f : P }`
  ve generic `struct port G<T>` portu (`g.d` erişimiyle) `volt check`'ten ve
  LSP'den tanısız geçiyor, `volt build` ilgisiz bir E0003 ("user-defined
  types") ile düşüyordu. Sınıf taraması: 31 örneğin 27'si sessizdi —
  karşılıklı, dizi/demet üzerinden, enum payload'ı ve temel tipi, tip takma
  adı, generic (`W<W<T>>`, `Box<P>`), dizi alanlı Handshake payload'ı ve
  `struct port`, `struct port` ⇄ sade struct. Hiçbiri patlamıyordu (tanı
  eksikliği, kaynak sorunu değil).
- **E4009 artık "özyineli tip"**: her `struct`, `struct port`, `enum` ve
  `type` tek bir tip çizgesinde denetlenir (`parser/type_graph.rs`,
  yinelemeli Tarjan, doğrusal). Döngüdeki her tip bir tanı alır: birincil
  etiket tip adında, ikincil etiket döngüyü kapatan üyede, not olarak döngü
  yolu (`cycle: A.b → B.c → C.a → A`). Generic argüman yalnız parametre
  gerçekten saklanıyorsa kenardır (`Tag<P>` sonlu kalır). ADR-0067'nin
  bundle ve Handshake'teki iki ayrı döngü araması kalktı; açılımlar bu
  denetimin sonucunu kullanır.
- **Generic `struct port` → E0003** ("generic struct ports are not supported
  yet"): bildirimde, kullanılmasa da; düzleştirme tip parametresi ikame
  etmez (ADR-0041 yalnız modüllerde const generic).
- Geçerli tasarımlar değişmedi: 187 dosyalık golden (`check` insan + JSON,
  `build --emit=sva` çıktıları) PR #23 ile birebir. `tests/ui/fail/74-82`,
  `tests/ui/pass/91`, `type_graph_tests.rs` (28 test).

### Düzeltildi — Tanı seli: `for` açılımı aynı hatayı her yinelemede yeniden tanılıyordu (2026-09-23, ADR-0068)

- Fuzz'ın bulduğu ikinci hata (gecelik iş, run 35891532644): hata
  kurtarmanın iç içe geçirdiği iki `for i in 0..283` ve sabit olmayan bir
  iç sınır, her yineleme çiftinde aynı E2005'i üretiyordu — 65 365 tanı
  (65 303 × E2005), 347 MB, 67 MB çıktı; CI'da ASan ile 2 GB aşımı. Aynı
  sınıf generic monomorfizasyonda (hatalı `W<K>` × N argüman) ve bundle
  dizilerinde (`[Bus; 256]` × aynı E1001) da ölçüldü; pipeline, `@mmio`
  ve test dili `for`u patlamıyor.
- **Katlama**: `Span.ctx` dışında özdeş tanılar (kod + mesaj + etiketli
  span'ler + notlar) bir kez raporlanır; kopyalar tek notta:
  `reported once; occurs in 283 unrolled 'for' iterations (i = 0..282)`,
  `… in 8 generic instantiations`, `… 257 identical occurrences`. Farklı
  tanılar (yineleme değerini taşıyan mesaj) ayrı kalır. Mekanizma tek
  (`volt_diagnostics::fold_duplicates`), toplayıcı tek
  (`volt_hir::annotate_generate`); `for` açılımı bellek için her
  yinelemeden sonra kendi kuyruğunu katlar. `summary.errors` artık kopya
  değil hata sayar.
- **W0023 + `--max-diagnostics N`** (yeni, varsayılan 1000, 0 = sınırsız):
  katlama sonrası da sınır aşılırsa hatalar önce, ilk N gösterilir,
  kapanış uyarısı gizlenen sayıyı söyler. ADR-0067 §4'ün "sınır yok"
  kararı bu girdi karşısında eksik kaldı; düzeltildi.
- **E2027 düğüm bütçesi**: açılım modül başına 262 144 AST düğümünü aşınca
  durur (gövde × yineleme çarpımını hiçbir sınır yakalamıyordu; girdi
  katlama sonrası da 274 MB AST kuruyordu → 73 MB).
- Sonuç: artifact 6,3 s / 347 MB / 65 365 tanı → 0,27 s / 73 MB / 63 tanı.
  `tests/fuzz_regressions/oom_nested_for_diag_flood_1157b.volt` 1 s
  sınırıyla; 187 fixture'lık golden'da sıfır fark; 5 mutasyon 5/5.

### Düzeltildi — Parser bellek taşması: özyineli bundle sonsuz açılım (2026-09-23, ADR-0067)

- Fuzz'ın bulduğu ilk hata (PR #19 gecelik/PR fuzz'ı, tohum `tests/ui/`):
  kendini içeren bir `struct port` (`struct port Req { in req : Req }`)
  sessizce 8 seviye açılıyor, k kendine dönen alan k⁹ port üretiyordu —
  2087 baytlık girdi 60 s'de bitmiyor, 10,5 GB bellek; CI'da libFuzzer
  OOM. Aynı sınıf `Handshake<T>` sade struct payload'ında da vardı (k⁸).
- **E4009** (yeni): kendini içeren `struct port` ya da Handshake payload'ı;
  döngüdeki her struct için bir tanı (birincil: struct adı, ikincil:
  döngüyü kapatan alan), döngüye ulaşan tanımlar düzleştirilmez. Eskiden
  bu girdi HATASIZ derleniyor ve `req_req_req_addr` gibi portlar üretiyordu.
- **E4010** (yeni): düzleştirme bütçesi — modül başına en çok 4096 düz
  port (`[Bundle; 256]` × 16 alan) ve en çok 8 seviye iç içelik; aşım
  açılım SIRASINDA durdurulur (sonradan saymak patlamayı önlemez).
  `MAX_NESTING` aşımı eskiden sessiz kesmeydi.
- `tests/fuzz_regressions/` (YENİ): her fuzz bulgusu ham haliyle; her
  dosya 5 s süre sınırıyla ayrıştırılır (`fuzz_regression_tests`). Dizin
  PR ve gecelik fuzz işlerinde salt okunur tohumdur.
- `volt explain E4009/E4010` iki dilde; `tests/ui/fail/72-73`.

### Eklendi — RDC denetimi, ham reset portu senkronizörü ve hedefli SDC (2026-09-22, ADR-0065)

- **E3003** artık üretilir: aynı `rst`/`rst_n` portunu paylaşan iki
  `reset = async` alanı, aynı ham reset'in bir saatte iki kez
  senkronlanması (yakınsama) ve beslediği alanla uyuşmayan ham port.
  **W3009**: kökteki otomatik asenkron reset portunun bırakılışı birimin
  dışında senkronlanmış sayılır (sözleşme görünür kılınır). **W3010**:
  senkron reset'in birden çok saat alanınca paylaşılması (uyarı; örnekler
  taşınınca hataya yükseltme yeniden değerlendirilecek). `volt explain`
  iki dilde; parser `reset = <ifade>` yazımını E0001 ile reddeder (eskiden
  sessizce yok sayılıyordu).
- Ham reset portu `in rst_n : reset(async, active_low)`: derleyici
  portun beslediği her saat için iki aşamalı bırakma senkronizörü
  (`rst_sync_<saat>_stage0/1`, asenkron assert / senkron bırakma) üretir
  ve alanı kendi zincirinden sıfırlar. Testbench ve `volt verify`
  zincir çıkışını kullanır; ham portsuz tasarımların çıktısı bayt bayt
  aynıdır.
- `--emit=sdc,xdc` varsayılan stili **`--sdc-style=targeted`**:
  `set_clock_groups -asynchronous` YAZILMAZ. Yalnız tanınan
  senkronizörlerin ilk aşamasına giden yol kısıtlanır (`sync()`,
  HandshakeSync, PulseSync, bellek verisi: `set_false_path`; AsyncFifo
  gray işaretçileri: `.sdc` `set_max_delay -ignore_clock_latency T_src`,
  `.xdc` `set_max_delay -datapath_only` + `set_bus_skew` + `ASYNC_REG`);
  ham reset'in yalnız assert yolu `set_false_path -from [get_ports …]`
  alır, zincir çıkışı → temizleme pinleri recovery/removal olarak
  zamanlanır. Derleyicinin kaçırdığı alanlar arası yol zamanlama aracında
  ihlal olarak görünür. `--sdc-style=clock-groups` ADR-0054 çıktısını
  korur. Üretilen her `get_cells` deseni aynı derlemenin SV'sindeki bir
  register'a eşleşir (test).
- CI'da kalıcı **`timing`** işi (`scripts/sta/run.py`, Yosys + OpenSTA
  3.1.0, özet sabitli imaj, önbellekli): `tests/ui/pass/87`'nin
  `build/` kopyasına elle eklenen senkronizörsüz geçiş ve yanlış saatin
  reset'i eski stilde `No paths found.`, hedefli stilde `VIOLATED` /
  zamanlanmış recovery ucu; temiz tasarımda tns 0,00; 22/22 desen Yosys
  netlistinde bir hücreye eşleşir. `examples/hybrid_accel` (AsyncFifo,
  400/200 MHz) hedefli stille alanlar arası ihlal vermez.
- README "No RDC checking" sınırı gerçek kapsama göre yeniden yazıldı.

### Eklendi — Kontratlar simülasyonda izleyici olarak koşar (2026-09-21, ADR-0064; PR #11, merge bekliyor)

- `volt test` kontratları (`invariant`, `assume`, `cover`, otomatik
  primitif kontratları) VARSAYILAN AÇIK izler: `volt verify`'ın immediate
  kalıbı + DPI geri çağrısı (`SvaMode::Simulation`); ihlal Volt kaynağına
  eşlenmiş konumla raporlanır, süreç `$stop` ile ölmez, `assume` ihlali
  testi düşürür. `--no-contracts` kapatır (SV ve testbench eski çıktının
  aynısı). `volt run` varsayılan kapalı, `--contracts` açar; kontrat
  ihlali çıkış kodu 5.
- Reset ve `prev()` anlamı formal ile aynı (yardımcı register zinciri;
  `$past`'in reset içi örneklemesi kullanılmaz).
- **W5001**: SV'ye inemeyen kontrat simülasyonda atlanır (formal'de E0003
  kalır). `volt explain W5001` iki dilde.
- Kalıcı test: formal derinliğinin ötesinde (binlerce çevrim) yakalanan
  ihlal. `volt verify` ve `volt build` çıktıları bayt bayt aynı.

### Eklendi — Register haritası tutarlılık denetimi (2026-09-21, ADR-0063)

- `volt check-regmap <tasarım> --against <dosya>...`: üretilmiş `.h`
  (`--emit=c`), `.rs` (`--emit=rust`) ve `.json` (`--emit=regmap`)
  dosyaları RTL'deki `@mmio` haritasıyla karşılaştırılır (taban adres;
  register başına offset, erişim, bit maskesi, reset değeri; alan başına
  lsb, maske, `W1C`/self-clearing davranışı — yorum ve sıra farkı ayrışma
  değildir). Ayrışma **E9003** (`= note:`
  satırlarında dosya/RTL değerleri, `= help: regenerate with volt build
  --emit=c gpio.volt`); Volt'un üretmediği ya da imzasız dosya **E9004**.
- `volt build --check-regmap`: her `@mmio` modülü için sürücü çıktıları
  bellekte yeniden üretilip SV ile karşılaştırılır (derleyici iç
  tutarlılığı).
- Üretilen sürücü dosyaları imza taşır (`regmap-hash`); hash eşleşince
  hızlı yol, `--format json` zarfına `regmap_check` nesnesi eklenir.

### Düzeltildi — Test bloğunda porta maskesiz yazım: SESSİZ YANLIŞ SİMÜLASYON (2026-09-20, ADR-0059)

- Verilator giriş portlarını maskelemez: `addr : u3` portuna 8 yazınca
  model donanımda imkânsız bir durumu yürütüyordu (`out echo : u3` 8
  okuyor, `tbl[addr]` yanlış eleman veriyor, `addr > 5` doğru çıkıyordu)
  ve hiçbir uyarı yoktu.
- Sabit değer artık derlenmez: **E8512** `value does not fit in port
  width` (değer + port tipi + geçerli aralık). Sabit ifadeler katlanır
  (`4 + 4`, `1 << 3`).
- Hesaplanmış değer (`for i in 0..16 { dut.addr = i }`) testbench'te
  denetlenir; sığmayan değer porta ULAŞMAZ, test düşer:
  `port 'addr' (u3) cannot hold value 8 at t_test.volt:14` +
  `range: 0..7` + `loop:  i = 8`. Maskeleme bilerek yapılmaz.
- İşaretli port bit desenini (`i8`: 0..255) ve `0 - n` ile yazılmış
  negatif sayıyı (−128'e kadar) kabul eder; negatif sayı porta kayıpsız
  deseniyle yazılır (eskiden `sint<12>` porta `0 - 1` kirli bit bırakırdı).
- `assert_eq`/`assert_ne(dut.out, <sabit>)`: sabit portun okuyabileceği
  aralığı aşıyorsa E8512 — `assert_ne` sessizce hep geçiyordu.
- Genişlik AST port tipinden çözülür (`load` ile ortak yol); çözülemeyen
  (takma ad, generic) portta denetim C++ depolama tipine düşer.
- Mevcut 143 simülasyon testi (59 RISC-V dahil) değişmeden geçti.

### Eklendi — Test dili: yerel değişken, dizi, `for`, `read_hex`, `load` (2026-09-20, ADR-0058)

- `let n = 4;`, `let expected = [0x63, 0x7c];`, `expected[i]`, `len(x)` ve
  tam ifade kümesi (`* / % + - << >> & ^ |`, karşılaştırma, `&& || !`);
  öncelik donanım ifadeleriyle aynı. Değerler 64 bit sayı ya da sayı dizisi.
- `for i in 0..16 { ... }` — üretilen C++'ta ÇALIŞMA ZAMANI döngüsü
  (açılım değil): gövde bir kez üretilir, sınır port/`len` olabilir,
  düşen assert sayaçları raporlar (`loop:  i = 2, j = 1`).
- `read_hex("dosya.hex")` — `$readmemh` metni derleme zamanında okunur;
  yol test dosyasına göre görelidir ve projeden çıkamaz (E8507), biçim
  hatası satır numarasıyla E8508.
- `load(dut.mem, veri)` / `load(dut.cpu.mem, veri)` — tasarımın dizi
  yazmacına doğrudan yazar. Üretilen SV değişmez: hedefler bir `.vlt`
  dosyasıyla tek tek `public_flat_rw` yapılır. Yüklenen bellek
  `reset()`'ten sağ çıkar. E8509 (hedef bellek değil), E8510 (sığmıyor).
- İndeks taşması, sıfıra bölme ve sığmayan `load` testi çökertmez,
  konumuyla düşürür. Yeni kodlar E8507–E8511, `volt explain` iki dilde.
- ADR-0058 özelliği kullanmayan testlerin testbench'i bayt bayt aynıdır.
- `examples/riscv_sw/`: `hex2volt.py` ve `hello_rom.volt` silindi;
  `HelloSoc` programı `read_hex` + `load` ile alır, `hello.hex` 32 bit
  kelime dökümü oldu. 59/59 test, 913 çevrim / 847 komut aynı.

### Düzeltildi — SV üretiminde operatör önceliği: SESSİZ YANLIŞ DERLEME (2026-09-20, ADR-0057)

- **Belirti**: `(a & b) == 0` → `a & b == 8'd0` üretiliyordu; SV bunu
  `a & (b == 0)` okur. Parantez kararı Volt öncelik tablosuyla
  veriliyordu, oysa `&` `^` `|` Volt'ta karşılaştırmadan SIKI (ADR-0013
  §2.2), SystemVerilog'da GEVŞEK bağlanır. Tanı ya da lint uyarısı yoktu.
- **Kapsam**: 3 bit düzeyi × 6 karşılaştırma = 18 operatör çifti, bit
  düzeyi işlem karşılaştırmanın operandı olduğunda (sol ya da sağ). RTL,
  `if` koşulları ve **SVA kontratları** aynı üreticiyi kullandığından hepsi
  etkileniyordu; kontrat içinde bu kalıp boş-doğru kanıta yol açabilir.
- **Çözüm**: `sv_prec` IEEE 1800-2017 Tablo 11-2'ye geçti; ayrışan
  düzeyde parantez iki yönde basılır (`a & (b == 0)` de parantezli kalır).
  Diğer çıktılar değişmez.
- **Depo etkisi**: 156 üretilmiş SV dosyası ve 476 property metni
  karşılaştırıldı — yalnız `tests/ui/pass/04_operator_precedence.volt`
  çıktısı değişti; `examples/` ve `counter.expected.sv` aynı, boş-doğru
  property bulunmadı.
- **YAPMANIZ GEREKEN**: kendi tasarımınızda `&` `|` `^` ile `==` `!=` `<`
  `>` `<=` `>=` operatörlerini aynı ifadede kullandıysanız yeniden
  derleyin ve `volt verify` sonuçlarını yeniden üretin.
- Yeni: `crates/volt-sv-emit/tests/precedence_tests.rs` (24 test) —
  19 × 19 operatör çifti × 2 ağaç biçimi, bağımsız bir IEEE öncelik
  ayrıştırıcısıyla gidiş-dönüş sınanır.

### Eklendi — SDC/XDC üretimi: `@timing` uygulanıyor, zamanlama kısıtları domain bilgisinden (2026-09-16, ADR-0054)

- **`volt build --emit=sdc,xdc`**: saat portu olan her modül için
  `build/constraints/<Modül>.sdc` (Synopsys/Quartus/OpenSTA) ve `.xdc`
  (Vivado). Hiçbir nitelik gerekmeden: domain `frequency`'den
  `create_clock` (100 MHz → `-period 10.000`, 25_175.khz → `39.722`),
  farklı alanlar arasında `set_clock_groups -asynchronous`, üretilen her
  CDC köprüsü (`sync()`/`sync3()`, `AsyncFifo`, `HandshakeSync`,
  `PulseSync`, `AsyncDualPortRam`) için `set_false_path`; XDC'de ek
  olarak senkronizatör zincirlerine `ASYNC_REG`. Alt modül örnekleri
  `örnek/` önekiyle üst dosyaya düzleştirilir.
- **Durum tespiti**: `DomainKey::Frequency` gramerde ve ayrışıyordu ama
  hiçbir geçit okumuyordu; `@timing` argümanları (`clk >= 100.mhz`,
  `max_delay(a, b) <= 5.ns`, `from = a, to = b`, `cycles = 3`) bugünkü
  ifade ayrıştırıcısıyla zaten hatasız ayrışıyor — yeni sözdizimi yok.
- **`@timing` / `@false_path` / `@multicycle` UYGULANIYOR**: yeni
  `volt-hir/src/constraints/` (model + biçimler) ve `volt-sdc-emit`
  crate'i (metin). Desteklenen biçimler: `@timing(clk = F)`, `@timing(clk
  >= F)` (alan frekansıyla tutarlılık denetimi), `max_delay(a, b) <= T`,
  `min_delay(a, b) >= T`, `@false_path(from, to)` (modül/port/`reg`),
  `@multicycle(from, to, cycles = N)` ve `reg` üstünde `@multicycle(N)`.
  Frekans `Hz`/`.khz`/`.mhz`/`.ghz`, süre `.ps`/`.ns`/`.us` (birim
  zorunlu). Ondalık literal yok: 25.175 MHz `25_175.khz` yazılır.
- **E0017** (yeni): desteklenmeyen ya da tutarsız kısıt — bilinmeyen
  sinyal, birimsiz süre, `let` uç noktası, `clk <= F`, alan frekansıyla
  çelişen `@timing`; `volt check`, LSP ve `analyze`'de her zaman.
- **W0022** (yeni): alanın `frequency`'si yok, `create_clock` üretilmedi —
  alan başına bir kez ve YALNIZ `--emit=sdc,xdc` istendiğinde.
- **W0021 güncellendi**: `@timing`, `@false_path`, `@multicycle` listeden
  çıktı; uyarı artık hâlâ uygulanmayanları (`@domain`, `@budget`,
  `@version`, `@abi_version`, `@dft`, `@debug_visible`, `@debug_trace`,
  `@synthesis_target`) ikinci bir notta listeler. `tests/ui/pass/63-64`
  örneği `@budget`'a geçti; `volt explain W0021` yenilendi.
- `examples/vga`: `SysDomain frequency = 100.mhz`, `PixDomain frequency =
  25_175.khz`, `VgaTiming` `@timing(pix_clk >= 25_175.khz)`; `volt check`
  artık `0 error(s), 1 warning(s)` (yalnız W3006). Üretilen `VgaTop.sdc`
  iki `create_clock` + `set_clock_groups` + dört CDC `set_false_path`.
- Doğrulama: `volt_sdc_emit::syntax_check` (araçsız sözdizimi kapısı,
  CI); OpenSTA 3.1 (Docker `openroad/opensta`) `read_sdc` ile yerel
  doğrulama — Yosys sentezi + `rename -wire -suffix _reg` ile hücre
  adları eşleşir (ayrıntı ADR-0054 §7).
- `docs/spec/cli-contract.md` §4/§5 `--emit=sdc,xdc` (ADR kaynaklı);
  `tests/ui/pass/73-74`, `fail/57`; `constraints_tests.rs` (39),
  `render_tests.rs` (15), `sdc_emit_tests.rs` (10); 120 kod.

### Eklendi — HW-SW köprüsü: `@mmio`'dan sürücü, başlık, regmap.json ve belge (2026-09-15, ADR-0053)

- **`volt build --emit=rust,c,regmap,regmap-md`**: birimdeki her `@mmio`
  modülü için `build/sw/<modül>.rs` (`no_std` Rust sürücüsü),
  `build/sw/<modül>.h` (C başlığı), `build/sw/<modül>.json`
  (`volt-regmap/1`) ve `build/docs/<modül>.md` (register haritası
  tabloları). Register haritası artık tek yerde yaşar: RTL, sürücü ve
  belge aynı `RegInfo` listesinden üretilir.
- **Durum tespiti**: `@mmio` bilgisi HIR'da DURMUYORDU — ADR-0044 silme
  ilkesiyle parser'da tüketiliyordu. Yeni `volt_ast::mmio::RegMap`
  (saf veri: base, bus, register offset/access/volatile, alan lsb/
  genişlik/tip/`@reserved`/`@self_clearing`/`@w1c`, üç seviyede doc)
  parser'da RTL ile aynı anda kurulur, `ParseResult.regmaps` ile
  sürücüye döner. Alan doc yorumu (`/// açıklama` bir alanın üstünde)
  eklendi (`MmioFieldDecl.doc`).
- **Erişim hakkı derleme zamanında**: ReadOnly register'a setter,
  WriteOnly register'a getter üretilmez (Rust'ta "method not found",
  C'de tanımsız fonksiyon). `@reserved` bitler `*_MASK` ile maskelenir;
  `@self_clearing` → `trigger_*`, `@w1c` → `clear_*`; okuma-değiştirme-
  yazma darbe bitlerini korumaz (yeniden tetikleme yok).
- **Tutarlılık testi**: `regmap.json`'daki her adres üretilen SV'nin
  `mmio_whit`/`mmio_rhit` kümesi, `case (ar_addr)`/`case (aw_addr)`
  kolları ve okuma maskeleriyle karşılaştırılır; denetimin kendisi de
  kaydırılmış bir adresle sınanır. Üretilen Rust `cargo check`
  (`#![no_std]`, `-D warnings`, clippy pedantic temiz), C başlığı `gcc
  -std=c99 -Wall -Wextra -Werror -pedantic -fsyntax-only` + C11 + `g++
  -std=c++17` ile doğrulandı.
- Yeni crate `volt-sw-emit` (rust/c/json/markdown üreticileri, saf
  `RegMap → String`); `cli-contract.md` §4/§5 (ADR kaynaklı);
  `tests/ui/pass/72_mmio_driver_generation.volt`; testler +50.

### Eklendi — güven seviyeleri: `trust_level`, E3009, `declassify` (2026-09-15, ADR-0052)

- **Domain'in dördüncü boyutu uygulandı**: `domain D { trust_level =
  secret | confidential | public }` ayrıştırılır (önce W0020 + E0003
  veriyordu); üç kelime ayrılmış listeden çıkıp bağlamsal oldu
  (ADR-0023 kalıbı). Kafes `public < confidential < secret`; bilgi yalnız
  eşit ya da yüksek seviyeye akar, yüksekten düşüğe akış **E3009**
  (ilk kez üretiliyor — kod 2024'ten beri tabloda "[V1]" olarak
  bekliyordu).
- **Akış analizi saat çıkarımının üstünde** (`volt-hir/trust.rs`):
  sinyalin seviyesi alanının seviyesi (K1/K2/K4), ifade en yükseği taşır
  (K5), atama + `if`/`match` koşulu örtük akış (K6/K7), örnekleme (K8),
  `sync()` etiketi korur (K9). Alanı trust_level'sız sinyaller
  sınıflandırılmamıştır ve yazılan en yüksek seviyeyi alır (sabit nokta):
  anotasyonsuz register / alt modül sır aklayamaz. trust_level yoksa geçit
  hiç koşmaz — mevcut tasarımlar değişmedi.
- **K11 — trust'lı anotasyon saat alanı açmaz**: `@Debug` gibi bir
  anotasyon, modülde clock portu taşımıyorsa sinyali modülün saatinde
  bırakır, yalnız sınıflandırır (tek saat + iki güven bölgesi artık
  E3001 değil). Çoklu saatte E3010; clock portu taşıyorsa eski davranış.
- **`declassify(expr, "gerekçe")`**: tek meşru düşürme, sonuç public;
  gerekçe zorunlu (**E0016**, yeni), her çağrı **W3008** (yeni) iz
  kaydı — güvenlik incelemesi derleyici çıktısını okumaya iner. Parser'da
  soyulur (`delay<K>` gibi), SV üretimi değişmez. Otomatik "sızıntı yok"
  kontratı ÜRETİLMEZ (iki-izli özellik, ADR-0052 §5).
- **E3009 beş parça**: iki trust_level satırı, hedef `@Debug (public)`,
  kaynak tanığı `@SecureCore (secret)`, neden, `declassify` önerisi.
  `volt explain` E0016/E3009/W3008 iki dilde; 118 kod.
- `examples/crypto/key_store.volt` (YENİ): AES anahtar kaydı + yükleme
  FSM'i, iki domain tek saat, üç `declassify`; kasıtlı `debug_out =
  key_r[7:0]` E3009. 65 satır SV, Verilator `-Wall` temiz, `bmc 12` /
  `prove 3` / `cover 12` 6/6.
- `tests/ui/pass/70_trust_levels`, `71_declassify`, `fail/55_trust_leak`
  (E3009), `fail/56_declassify_no_reason` (E0016); +57 test.

### Eklendi — çift yönlü portlar: `inout` yazma + `opendrain` tipi (2026-09-15, ADR-0051)

- **`inout` artık yazılabiliyor, `opendrain` yeni port yönü**: sürücü
  niyeti modülün kendi register'larıdır — `p.drive(value)` (inout),
  `p.drive_low()` (opendrain), `p.release()` yalnız `on` bloğunda;
  `p.read()` hattın seviyesi; `p.released` / `p.driving` kontrat ve
  ifadelerde. Parser `<p>_oe`/`<p>_out` (`<p>_drive_low`) register'larını
  sentezler; aşağı akış aşamaları yalnız sıradan port + register görür
  (Seçenek B+: yöntem çağrıları — koşullu `released` literaline (C) ve
  elle `oe` sinyaline (A) tercih edildi, ADR'de karşılaştırma tablosu).
- **SV**: `inout wire` port (IEEE 1800 23.2.2.3), tek üç durumlu tampon
  `assign p = enable ? value : 'z` — sv-mapping §11 "z üretilmez" kuralına
  tek istisna (§17). Örnek bağlaması adla; üst `wire` `inout` için `wire`,
  `opendrain` için `tri1` (pull-up + kablolu-VE). Formal çıktıda dış aygıt
  `(* anyseq *)` ile modellenir (Yosys serbest `'z`yi 0 okur).
- **E4008**: çift yönlü porta doğrudan atama, `on` dışında sürme,
  bilinmeyen üye, tip kuralı. **W3007**: `inout`/`opendrain` okuması
  harici sayılır — `sync()` kaynağı ya da kontrat değilse uyarı
  (clock stretching için gerekli). `volt explain` iki dilde.
- `examples/i2c/`: 69 satırlık elle yazılmış `i2c_top.sv` sarmalayıcı
  KALKTI; master `opendrain sda/scl` + `sync()`, köle modeli aynı,
  tezgâh iki `wire` (`tri1`). 12/12 sim (Docker Verilator), 13 özellik
  `bmc 12` / `prove 3` / `cover 190` (7/7), Verilator `-Wall` temiz.
  Sistem saati 3.2 MHz (32/8 clk-bit): senkronizatör gecikmesi hızlı
  modda bit başına +1 çevrim.
- `tests/ui/pass/68_inout_bidirectional`, `69_opendrain_basic`,
  `fail/53_opendrain_direct_assign` (E4008), `fail/54_inout_unsynchronized`
  (W3007); +53 test. Yan düzeltme: `0 as bits<8>` literal cast'i emitter'da
  E2005 vermiyor artık (hedef genişliğinde literal).

### Eklendi — `Handshake<T>` yerleşik el sıkışma bundle'ı (2026-09-14, ADR-0050)

- **Tek saatli valid/ready artık bir port tipi**: `out tx : Handshake<u8>`
  (üretici) / `in rx : Handshake<u8>` (tüketici, yönler terslenir);
  ADR-0039 düzleştirmesiyle `tx_data`/`tx_valid`/`tx_ready` düz
  portları, sade struct payload alan alan (`aw_data_addr`). Sanal
  alanlar `tx.fired` (`valid && ready`) ve `tx.stalled`
  (`valid && !ready`) ifadeye yazılır — Seçenek B (bundle üzerinde alan),
  yerleşik fonksiyona (Seçenek A) tercih edildi: sıfır yeni kavram.
- **Protokol kontratları otomatik**: her Handshake portu için "valid,
  ready gelene dek düşmez" ve "veri el sıkışma tamamlanana dek sabit"
  (düz veri alanı başına) — üreticide `invariant`, tüketicide `assume`.
  `@no_protocol_check` (port ya da modül) kapatır.
- **E4007**: üretici tarafta `valid`, `ready`'ye kombinasyonel bağımlı
  olamaz (kilitlenme); sürekli atama/`let`/`comb` yolu izlenir, `on`
  bloğu keser. `volt explain E4007` iki dilde.
- `examples/axi4lite_slave.volt` 163 → 131 satır: beş `struct port` (34
  satır) → dört payload struct (4 satır), beş elle yazılmış tutma
  kuralı → 14 otomatik kural; 25 özellik `prove 3 --engine boolector` /
  `bmc 12` / `cover 12` ile kanıtlı, 5/5 sim testi, Verilator `-Wall`
  temiz.
- SoC: AXI kanalları Handshake'e geçti; `SocTop`'ın otomatik `b`/`r`
  kontratları `BusDecoder`'da gerçek bir hata buldu (yanıt teslim
  edilirken başka periferiğe istek kabul edilip yanıt muxu sahibini
  değiştiriyordu) — `wr_pending`/`rd_pending` kapısıyla düzeltildi.
  `AxiToReg`'in 7 protokol satırı 3'e indi. Gpio (`@mmio`) düz AXI
  adlarını korur (ayrı ADR).
- `tests/ui/pass/66_handshake_basic`, `67_handshake_contracts`,
  `fail/52_handshake_protocol_violation` (E4007); docs/stdlib.md
  "Handshake" bölümü + "Handshake mı, HandshakeSync mı?" tablosu.

### Eklendi — domain-aware bellek: `AsyncDualPortRam<T, DEPTH>` (2026-09-14, ADR-0049)

- **"Bir alanda yaz, ötekinde oku" belleği artık tek primitif**: yazma
  portu `wr_clk`/`wr_addr`/`wr_data`/`wr_en` (@Src), okuma portu
  `rd_clk`/`rd_addr`/`rd_data` (@Dst). ADR-0047 sembolik alanları K8
  yerleşik yolundan geçer: yanlış alandan bağlanan port **E3001**,
  `rd_data` okuma saatinin alanını taşır. Mevcut `DualPortRam`
  değişmedi.
- **Senkronizatör yok, bellek dizisi CDC sınırı**: üretilen SV resetsiz
  yazma `always_ff` + okuma register'ı; Yosys `synth_xilinx` tek
  RAMB18E1 (FDRE yok). Adresler kendi alanlarında kalır — gray kod/FIFO
  kararı kullanıcıdan alındı.
- **W3006 çift saatli biçim**: diğer saatten yazılmakta olan adresin
  okunması TANIMSIZ; her örneklemede uyarılır, başlık ve `volt explain
  W3006` iki biçimi anlatır. **W3003** artık dört alternatif önerir
  (`AsyncDualPortRam<T, N> — random-access data`).
- Kontratlar: `wr_addr < DEPTH` (`wr_clk`), `rd_addr < DEPTH` (`rd_clk`),
  `cover: wr_en`.
- `examples/vga/frame_buffer.volt` 99 → 52 satır (elle yazılan
  AsyncFifo + pop + çözme yolu kalktı), üretilen SV 135 → 49 satır,
  `bmc 24` 212 s → 6 s, 7/7 simülasyon testi, Verilator `-Wall` temiz.
- `tests/ui/pass/65_async_dual_port_ram`, `fail/51_async_ram_domain_violation`
  (E3001); docs/stdlib.md "DualPortRam mı, AsyncDualPortRam mı?" tablosu;
  +33 test.

### Eklendi — uygulanmayan nitelikler artık uyarıyor: W0021 (2026-09-14, ADR-0048)

- **"Sessizce yok sayma" ihlali kapandı**: `@timing`, `@budget`,
  `@false_path`, `@multicycle`, `@version`, `@abi_version`, `@dft`,
  `@debug_visible`, `@debug_trace`, `@synthesis_target` ve `@domain`
  gramerde olduğu için W0020 üretmiyor ama hiçbir geçit okumuyordu
  (SDC yok, bütçe denetimi yok). Kullanıcı kısıt yazdığını sanıyordu.
  Artık her kullanım **W0021** üretir: `= reason:` nitelik ailesine
  göre neyin eksik olduğunu, `= help:` bu arada ne yapılacağını söyler.
- **Susturma**: aynı öğede `@allow(unenforced)` (öğenin portları ve
  gövdesi dâhil) ya da Volt.toml `[lint] unenforced_attributes =
  "allow"` (paket geneli). Hatalı `@allow` argümanı **E0009** — yanlış
  yazılmış susturma sessiz kalmaz.
- W0021 kodu daha önce hiç üretilmeyen "kullanılmayan doc yorumu"
  rezervasyonuydu; ADR-0048 ile yeniden tanımlandı (spec §18 satırı
  ADR tarafından geçersiz kılınır). `volt explain W0021` iki dilde.
- Yeni geçit `volt-hir/src/attrs.rs`; sürücü (Volt.toml politikası),
  `volt_hir::analyze` ve LSP aynı denetimi koşar.
- `examples/vga/vga_timing.volt` `@timing`i korur ve bilerek W0021
  üretir (şeffaflık); `tests/ui/pass/63_unenforced_attribute_warns`,
  `64_allow_unenforced_silences`; +35 test.
- Uzun vade (yalnız belge): ADR-0048 `@timing → create_clock /
  set_max_delay`, `@false_path → set_false_path`, `@multicycle →
  set_multicycle_path` eşlemelerini ve `build/constraints/<Top>.sdc`
  üretimini V1 planı olarak yazar.

### Eklendi — extern modül sınırında domain anotasyonu (2026-09-14, ADR-0047)

- **CDC güvenlik açığı kapandı**: `extern module` portları isim
  çözümlemede bildirilmiyor, tiplenmiyordu; K8 haritası boş kalıyor,
  yanlış alandan bağlanan port SESSİZ geçiyordu. Artık extern portları
  tanım/tip alır, K8 sınırda uygulanır → yanlış bağlama **E3001**.
- **Sembolik saat alanı** (örtük, seçenek A): extern içinde tanımsız
  `@Src`/`@Dst` extern'e özel parametredir (`DefKind::DomainParam`);
  örneklemede saat bağlantısı gerçek alana bağlar, çıkış okumaları
  (`f.rd_data`) bağlanan alanı taşır. Gramer değişmedi.
- Yeni kod **E3014**: aynı sembolik/açık alana iki farklı alandan saat
  (sıradan modüller için de geçerli); `volt explain E3014` iki dilde.
  Extern biçimli **E3002** (sembolik alanın clock portu yok) ve
  **E3010** (çok saatli extern'de anotasyonsuz port).
- Extern portları W1001 üretmez; LSP hover "symbolic clock domain".
- `tests/ui/pass/62_extern_domains.volt`, `fail/49_extern_domain_violation`
  (E3001), `fail/50_extern_clock_conflict` (E3014); +36 test.
- Bilinen sınır (dokunulmadı): volt-sv-emit extern örneğini
  üretemiyor (E0003 "target module is not in this file").

### Eklendi — F5: çoklu dosya derleme ve import sistemi (2026-09-13, ADR-0042)

- **Dosya keşfi**: `volt build <dosya>` bağımlılıkları `use`
  bildirimlerinden bulur — `./a/b.volt`, sonra `<Volt.toml kökü>/<src>/a/b.volt`,
  `std::` yerleşik. `Volt.toml [package] name/src`.
- **`package a::b;`** dosya başına bir kez; `pub` olmayan öğe dışarıya
  kapalı (E1004 ilk kez üretiliyor). `use a::b::X`, `use a::{b::X, c::Y}`,
  `use a::b::*`, `use a::b::X as Z` çözülür. Yeni kod **E1011** (modül
  bulunamadı, aranan yollar listelenir); döngüsel import E1006; belirsiz
  import E1010. `volt explain E1011` iki dilde.
- **Derleme birimi**: tüm dosyalar tek arena'da (`parse_unit`), iki
  geçiş; bundle düzleştirme ve monomorfizasyon birim üzerinde bir kez.
- **ADR-0024 uygulandı**: modül başına `build/rtl/<Modül>.sv`
  (`// Module:` başlığı, modülün kendi kaynak adı); `--single-file` eski
  düzen. Verilator DECLFILENAME kalktı.
- **`examples/soc/`** altı dosyaya bölündü (`top/bus/axi/gpio/timer/uart`);
  `soc.volt` ve `flatten.sh` silindi, `UartTx`/`Axi4LiteSlave` referansla
  yeniden kullanılıyor. 8 kaynak → 8 SV, 0,02 s; Verilator `-Wall` temiz;
  5/5 simülasyon testi; 74 property `bmc 12`.
- `tests/ui/multifile/{basic,pubpriv,notfound,cyclic}`; UI harness
  çoklu dosya birimi analiz eder.

### Eklendi — F4b: SymbiYosys entegrasyonu ve `volt verify` (2026-09-07)

- **`volt verify` komutu** (`volt-driver/src/verify.rs`): derle →
  `build/formal/<modul>.sv` + `.sby` üret → `sby -f` koştur → sonucu
  yorumla. Bayraklar: `--depth N` (varsayılan 20), `--engine
  z3|boolector|yices`, `--mode bmc|prove|cover`, `--target-dir`,
  `--format`. Çıkış kodları (cli-contract.md §2): 0 doğrulandı,
  1 derleme hatası, 3 sby yok/araç hatası, 6 karşı örnek.
- **Yosys-uyumlu üretim** (`SvaMode::Immediate`): Yosys'in Verilog ön
  ucu adlandırılmış `property/endproperty` bloklarını ayrıştıramıyor
  (TOK_PROPERTY — hdlc/formal imajıyla doğrulandı); verify akışı bu
  yüzden `always @(edge) if (!rst) assert (ifade); // volt:<ad>`
  immediate kalıbını gömer. `--emit=sva` çıktısı (property blokları)
  ticari araçlar için değişmedi. BMC'nin kısıtsız başlangıç durumuna
  karşı `initial assume (rst);` varsayımı eklendi.
- **E5001 karşı örnek tanısı**: sby FAIL logundaki `dosya.sv:satır`
  konumu `// volt:<ad>` işaretiyle Volt kontratına geri eşlenir; tanı
  ihlal döngüsünü (`violated at cycle N`), kopyalanan
  `<modul>_cex.vcd` yolunu (`= counterexample:`) ve `gtkwave`/`surfer`
  önerisini taşır. Yeni `NoteKind::Counterexample` satırı iki dilde.
- **Kurulum yardımı**: sby bulunamayınca UX Anayasası biçiminde
  Linux/Docker/Windows kurulum seçenekleri basılır (çıkış 3);
  `VOLT_SBY` ortam değişkeni özel sby konumunu gösterebilir.
- **`volt explain verify-setup`**: konu bazlı açıklama altyapısı
  (`explain/topics.rs`) — kod olmayan girdiler önce konu tablosunda
  aranır; `verify-setup` iki dilde kurulum sayfası döndürür.
- **Fixture'lar**: `tests/ui/pass/23_provable_invariant.volt`
  (BoundedCounter, gerçek sby'de PASS) ve
  `tests/ui/fail/24_violated_invariant.volt` (LeakyCounter, gerçek
  sby'de 7. döngüde FAIL). Docker'da (hdlc/formal) uçtan uca
  doğrulandı: çıkış 0 / çıkış 6.
- **CI**: opsiyonel `verify` job'u (`continue-on-error: true`,
  YosysHQ/setup-oss-cad-suite) iki fixture'ı gerçek sby ile koşar;
  lokal testlerde sby yoksa gerçek-araç testleri SKIP eder, sahte sby
  betiğiyle FAIL/PASS yolları sby'siz de test edilir.
- Test: +36 (829 baseline) — 15+ sby'siz verify/explain CLI testi,
  sby log yorumlama birim testleri, `.sby` üretimi ve
  `SvaMode::Immediate` testleri.

### Eklendi — F2c-CLI: CDC kontrolü komut satırında (2026-09-03)

- **Aşamalı boru hattı** (`volt-driver/src/main.rs`): `check` ve `build`
  artık tam anlamsal analiz koşuyor — parse (E0xxx) → resolve (E1xxx) →
  const+typeck (E2xxx/E4xxx) → domain (E3xxx) → emit. Bir aşamada hata
  varsa sonrakine geçilmez (kaskad tanı önlemi). CDC ihlali komut
  satırında E3001 + `= çözüm: sync(...)` satırıyla görünüyor.
- **Hatalı tasarım SV üretmez**: `build` herhangi bir aşama hata
  verdiğinde `build/rtl/` altına dosya yazmaz, çıkış kodu 1.
- **`--format=human|json|short`** (cli-contract.md §3/§5): JSON zarfı
  (`version/command/success/diagnostics/summary/artifacts/duration_ms`)
  stdout'a; human/short tanıları stderr'e. JSON'da hatalar önce
  sıralanır — CI `diagnostics[0]`'da engelleyiciyi görür.
- **`check` emit koşmaz** (§6): sv-emit'in F0 sınırları (örn. `sync()`
  çağrısı E0003) anlamsal doğrulamayı engellemiyor —
  `13_cdc_correct_bridge` `check` ile temiz geçiyor.
- **Fixture düzeltmesi**: `04_undriven_output.volt` `//~^` anotasyonu
  kapanış parantezinden port bildirimine (satır 7) taşındı — tanının
  gösterdiği doğru konum.
- **Demo yenilendi** (`scripts/demo.ps1|.sh`): sayaç derlemesi → CDC
  ihlali E3001 ile reddediliyor → sync() köprüsü temiz geçiyor.
- Test: +10 CLI testi (15 toplam, 697 baseline); `volt check
  tests/ui/fail/01_cdc_violation.volt` terminalde E3001 gösteriyor.

### Eklendi — F2c: Domain çıkarımı ve CDC kontrolü (2026-09-03)

- **Domain gösterimi** (`volt-hir/src/domain.rs`, domain-inference.md §1):
  `DomainId` (Explicit/Timeless/Unresolved/Error), `DomainInfo`
  (isim + ClockSpec + ResetSpec + tanım span'i); açık `domain`
  bildirimleri ve anotasyonsuz clock portlarının örtük alanları tek
  tabloda. `Timeless` sabitler ve saf kombinasyonel için her alanla
  birleşir.
- **Tek saat kuralı** (K2, UX Anayasası): tek clock'lu modülde
  anotasyonsuz her sinyal o alana atanır — kullanıcı 'domain' kelimesini
  hiç görmez; sıfır clock → Timeless; çoklu clock → anotasyon zorunlu.
- **Çıkarım kuralları**: K1 açık anotasyon kazanır; K3 çoklu saatte
  anotasyonsuz sinyal E3010 (aday saatlere ikincil span'ler); K4
  register domain'i 'on' yazıcılarından (0 yazıcı → W3001+Timeless,
  çok alan → E3011); K5 ifade ağacında aşağıdan yukarı `join_domains`
  — kombinasyonel karışım E3001 (glitch); K6 atama uyumu E3001
  (Timeless muaf); K7 'on' bloğunda yabancı okuma E3012; K8 örnekleme
  saat bağlantısı haritasıyla port denetimi; K9 `sync()/sync3()`
  çıkışı hedef alanda — aynı alan W3002, çok bitli W3003.
- **E3002 iyileştirmesi** (`resolve.rs`): domain konumunda çözülemeyen
  isim artık E1001 değil "tanımsız saat alanı" E3002 üretir
  (Levenshtein önerili); clock tipinde olmayan anotasyon hedefi de
  E3002.
- **E3001/E3010/E3011 mesajları** 5 parçalı: iki span (kaynak + hedef)
  ve domain tanım satırlarına ikincil etiketler, `= neden:`
  (glitch/metastabilite), `= çözüm:` (sync() örneği).
- **Determinizm düzeltmesi** (`consteval.rs`): const değerlendirme
  sırası DefId'ye göre sabitlendi — E2020 döngü tanısının konumu
  koşudan koşuya değişmiyor.
- **UI harness sıkılaştırması** (`ui_semantic_tests.rs`,
  error-recovery.md §8.1): fixture'ların yalnız hata kodu değil
  `//~^ ERROR` satır numarası da doğrulanıyor.
- Test: +78 (687 baseline; domain testleri 71 + 7 ui); ui/fail 01→E3001,
  07→E3002, 13→E3010, 14→E3001, 15→E3011 doğru kod VE satırda; ui/pass
  13 sync() köprüsüyle, 14 domain sözcüğü geçmeden temiz; 21/21 korunuyor;
  kapsam %84,8 (domain %85,1).

### Eklendi — F2b: İkili operatörler ve genişleme kuralları (2026-09-03)

- **Aritmetik taşma genişlemesi** (`volt-hir/src/typeck.rs`,
  type-inference.md §3.3): `+`/`-` bir bit, `*` genişlik kadar genişler;
  `/`/`%` genişlemez; sonuç `MAX_WIDTH` ile sınırlı. Operand genişliği
  uyuşmazsa E2001, işaret karışırsa E2002, `bits<N>` aritmetiğinde E2004.
  Literal operand somut tarafa uyarlanır (taşmada E2010); literal+literal
  literal kalır; `Ty::Error` sessiz yayılır.
- **Esnek genişlik aralığı** (ADR-0025, `Ty::UIntFlex`/`SIntFlex`):
  aritmetik sonuç `[işlem, doğal]` genişlik aralığı taşır — `u8 + u8`
  kullanıcıya `u9` görünür ama sayaç deseni (`count <= count + 1`) taşma
  bitini atarak operand genişliğine uyar; aralık dışı hedef E2001.
  Operand uyumu aralık kesişimiyle kurulur; `as` ve `reg` çıkarımı doğal
  genişliğe sabitler.
- **Trit kuralları**: `Trit * Trit → Trit` (kapalı küme),
  `Trit ± Trit → i3` (taşma), `Trit * iN → iN` (ternary MAC, iki yönde);
  kalan kombinasyonlar E2003.
- **Bit düzeyi** (`&`, `|`, `^`): genişlemez; `bool&bool → bool`, aynı
  genişlik `uN/iN/bits<N>` korunur; genişlik farkı E2001, işaret karışımı
  E2002, uyumsuz tipler E2003.
- **Kaydırma** (`<<`, `>>`): sonuç sol operandın tipi; sağ operand
  sayısal değilse E2003; sabit miktar sol genişliği aşarsa yeni W2013
  uyarısı (kod ADR-0025 ile tanımlı, tutarlılık taraması artık
  `docs/adr/` da okuyor).
- **Karşılaştırma**: her zaman `bool`; operandlar `unify_for_comparison`
  ile aynı tipe birleştirilir, uyumsuzluk iki tipi de gösteren E2003.
- **Mantıksal** (`&&`, `||`): iki operand da `bool`, sonuç `bool`.
- **Koşullu ifade** (§3.7): sentez konumunda dallar birleştirilir;
  uyumsuz dallar iki tipi de gösteren E2003; esnek aralıklar kesişimle
  birleşir; literal dal somut dala uyarlanır.
- Test: +93 (566 toplam; ikili operatör testleri 85); ui/fail 02→E2001,
  08→E2002, 09→E2004 artık doğru kodu üretiyor; ui/pass 21/21 temiz.

### Eklendi — F2a: Tip sistemi temeli (2026-09-03)

- **Tip gösterimi** (`volt-hir/src/ty.rs`): `Ty` enum'u (Bool, UInt,
  SInt, Bits, Trit, Clock, Reset, Array, Tuple, Struct, Enum, Instance,
  IntLit, Error) + interning'li `TypeArena` (aynı tip → aynı `TypeId`).
- **Çift yönlü tip kontrolü** (`volt-hir/src/typeck.rs`,
  type-inference.md §2-§6): `synth`/`check` akışı; literal çözümleme
  (soneksiz → bağlamdan, taşmada E2010, Trit dışı E2011); tekli
  operatörler (`!` → bool, `~` genişliği korur, `-` → i(w+1), işaretsiz
  negasyon E2002); bit seçimi (E2006 sınır denetimi), aralık seçimi
  (E2007 ters aralık, E2008 değişken sınır); cast tablosu (daraltmada
  W2010, sayısal→Trit E2009); atanabilirlik (örtük daraltma VE genişleme
  E2001, işaret uyumsuzluğu E2002); `reg` tip belirsizliği E2012, `let`
  varsayılanı W2012.
- **Sürücü analizi** (`volt-hir/src/drivers.rs`, §11): `DriverTable`;
  E4001 çift sürücü (aynı on/comb bloğu içi koşullu atamalar muaf),
  E4002 sürücüsüz çıkış portu, W4001/W4002 sürülen-ama-okunmayan sinyal.
- **İsim çözümleme köprüleri** (`resolve.rs`): bildirim/kullanım span →
  DefId haritaları, tip konumu Path çözümleri, okuma kümesi dışa açıldı.
- F2a kapsam sınırı: ikili operatörler (aritmetik/bit/karşılaştırma/
  mantıksal) F2b'de — şimdilik hatasız `Ty::Error` döner.
- Test: +81 (516 toplam); ui/fail 03, 04, 10, 11, 12, 17, 20 artık
  doğru kodu üretiyor; kapsam %83,9 (typeck %82,9).

## F0 aşaması - 2026-09-03 — sürüm değil

### Eklendi

- **Lexer** (`volt-syntax`): logos tabanlı; 53 aktif anahtar kelime,
  36 ayrılmış kelime (E0003), tüm operatörler, radix'li/sonekli sayısal
  literaller, iç içe blok yorum desteği, mutlak span'ler.
- **Parser** (`volt-syntax`): LL(2) iniş + Pratt ifade parser'ı
  (operator-precedence.md §3 binding power tablosu birebir); hata
  kurtarma (senkronizasyon kümeleri, ilerleme garantisi, 2-token kaskad
  bastırma); E0002/E0004/E0006/E0007/E0008/E0010 özel tanıları;
  libFuzzer hedefi (525k koşu, 0 panik).
- **AST** (`volt-ast`): arena tabanlı (`Arena<T>`/`Idx<T>`), her düğümde
  span, her enum'da hata kurtarma için `Error` varyantı.
- **Diagnostics** (`volt-diagnostics`): 86 hata/uyarı kodu (Display'li,
  `volt explain` temeli); 5 parça kuralı (`kod + konum + açıklama +
  çözüm + spec referansı`) yapısal olarak zorunlu; codespan-reporting
  ile insan çıktısı, cli-contract.md §5 şemasıyla birebir JSON çıktısı.
- **Span** (`volt-span`): `SourceMap`, bayt ve UTF-8 karakter sütunu
  (`line_col` / `line_col_utf8`).
- **SV emisyonu** (`volt-sv-emit`): sv-mapping.md uyumlu string template;
  otomatik reset portu ve reset bloğu (§7'nin 4 varyantı + none),
  always_ff/assign/wire üretimi, literal boyutlandırma (belirsizlikte
  E2005), `counter.volt → counter.expected.sv` birebir eşleşme.
- **CLI** (`volt-driver`): `volt build` / `volt check`; çıkış kodları
  0/1/2/3 (cli-contract.md §2); tanılar stderr'de, insan formatında.
- **Test altyapısı**: 215 test (63 lexer, 80 parser, 38 emisyon,
  21 tanı, 8 span, 5 CLI); cargo-fuzz hedefi + yerleşik fuzzer.

### Bilinen Sınırlar

- F0 kapsamı gramerin ~%30'u: `fn`, `struct`, `enum`, `match`, `for`,
  `comb`, `wire`, generics, kontratlar ve modül örnekleme F1+ (E0003).
- Tip çıkarımı kaba (ifade genişliği = en geniş operand); gerçek
  çıkarım ve taşma genişlemesi F2'de HIR ile gelecek.
- **CDC kontrolü henüz YOK** — domain anotasyonları ayrıştırılıyor ama
  doğrulanmıyor (F2).
- `sync()` CDC çağrısı `sync` anahtar kelimesiyle çakışıyor; bağlamsal
  anahtar kelime çözümü ADR-0023'te kararlaştırıldı, F1'de uygulanacak.
- `u9`/`u17` gibi ara genişlikler tip sözdiziminde yok (bits<N>
  kullanılmalı); `tests/ui/pass` altındaki bazı F1+ fixture'ları bu
  nedenle F0'da tanıyla reddediliyor.
