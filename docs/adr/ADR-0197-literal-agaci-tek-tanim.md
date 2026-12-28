# ADR-0197: Literal Ağacı Tek Tanımdır — Sığmayan Değer Görüldüğü Yerde E2010 (#793)

> Statü: Uygulandı — 2026-12-27
> Önceki karar: yok
> İlgili: ADR-0025 (esnek genişlik), ADR-0041 (hedefin genişliğini itme), ADR-0100 (yama sürümü politikası), ADR-0115 (literalin `as`'ı), ADR-0160 (hataya kapalı ilkesi), ADR-0171 (sabit değer tablosu), ADR-0188 (K1, K2), ADR-0196 (bölmenin kesilen işleneni)
> Issue: #793; ilgili: #789, #790, #794, #798

## Sorun

Tip denetimi yalnız `+ - * / %` ve tekli `-` taşıyan literal ağacının
değerini hesaplar. İçinde `&`, `|`, `^`, `~`, `if` ya da `match` olan ağacın
değeri denetlenmez, üretici her literali yazıldığı genişliğe keser:
`a == (300 | 1)`, a = 45 için doğrudur (Verilator 5.054). Üretici aynı ağacı
literal saymadığı için #789'u, tablo yazmadığı için #790'ı da doğurur.

## Karar

1. **Tanım.** Literal ağacının yaprakları soneksiz tam sayı literali ve blok
   içi `for` değişkenidir; düğümleri tekli `-` ve `~`, `+ - * / %`, `& | ^`,
   `<< >>` ve bütün kolları literal ağacı olan `if`/`match`'tir. Tanım
   `const` adında, sonekli literalde, Trit tutan ağaçta, `as`'ta, seçimde,
   çağrıda ve karşılaştırmada durur. Tanım bir yazımı kabul ettirmez: bugün
   E2005 alan biçim (`y : u8` için `1 << 8`) E2005 almaya devam eder.
2. **Bağlam.** Ağacın bağlamı, yazıldığı yerin tipidir (N bit). Karşılaştırmada
   ve `& | ^`'de öteki işlenenin tipidir; hedefin genişliği bu işleçlerin
   içine itilmez (ADR-0041). `+ - * / %`'de hedefin genişliği itiliyorsa
   hedefin tipi, itilmiyorsa öteki işlenenin tipidir. Örnekler (a : u8):
   `y : u16 = a | ~1` ve `(a + ~1) as u16` için u8 (`~1` 254'tür),
   `y : u16 = a + ~1` için u16 (`~1` 65534'tür). Bu, literalin sığma
   denetiminin bugünkü bağlamıdır: `(a + 300) as u16` E2010 alır,
   `y : u16 = a + 300` almaz.
3. **Değer.** Ağacın değeri i128'de kesin hesaplanır; `if`/`match`'te her
   kolunki ayrı, `for` değişkeninde her yinelemeninki ayrı. `const` öğesinin
   değerlendirmesi değişmez (const-eval.md).
4. **`~`.** `~x` bağlamın genişliğinde hesaplanır: işaretsiz bağlamda
   2^N − 1 − x, işaretli bağlamda −1 − x. `~1` u8'de 254, i8'de −2'dir.
   `~`'nin işleneni bağlama sığmıyorsa Karar 5 uygulanır: `~300` (u8) ve
   `~200` (i8) E2010'dur.
5. **E2010.** Ağacın ya da içindeki bir düğümün değeri bağlama sığmıyorsa ve
   kesilen bitler sonuçta görülüyorsa ifadenin yerinde E2010. Görülür:
   - ağaç değerin kendisiyse (hedef, kol, register başlangıcı, port,
     argüman) ve değeri sığmıyorsa;
   - ağaç karşılaştırmanın bir yanıysa ve değeri sığmıyorsa;
   - `/`, `%`, `>>` ya da karşılaştırma, ağacı taşıyan işlemin kesilen
     bitini okuyorsa. Ağacın içindeki işlem de buna girer: `(300 | 1) / 256`
     1'dir ve sığar, ama 301 ve 256 bölmeden önce kesilir.

   Kesilme, işlemin hesaplandığı genişliğe göredir (ADR-0196'nın bölgesi),
   ağacın bağlamına göre değil: `y : u16 = a | ((600 | 1) % 256)` 16 bitte
   hesaplanır, 601 orada kesilmez ve ifade kabul edilir.
   İşlemin alabileceği bütün değerler hesaplandığı genişliğe sığıyorsa
   kesilen bit yoktur: `let v = (300 | 1) - a` (a : u8) 46..301'dir, 9 bite
   sığar ve kabul edilir. Aralık hesaplanamıyorsa Karar 7 uygulanır.
   `~` işaretsiz bağlamda bunun dışındadır: `~x` ağacın bağlamında
   tanımlıdır; x bağlama sığmıyorsa ve sonucun bağlamın üstündeki bitleri
   okunuyorsa E2010 (a : u8 için `y : u16 = a | ~300`). İşaretli bağlamda `~x`
   her genişlikte −1 − x'tir, yukarıdaki kural geçerlidir: s : i8 için
   `y : i16 = s | ~200` kabul edilir.

   Trit bağlamında kod E2011'dir.
6. **Tanı yok.** Kesilen bitler sonuca ulaşmıyorsa (`a & (300 | 1)`,
   `a & ~300`, u8 hedefe `a + (300 | 1)`, `(300 | 1) * 0`) ifade kabul
   edilmeye devam eder: 0.1.26'nın sonucu doğruydu (ADR-0100).
7. **Bilinmeyen bağlam.** Kural her bağlam için "görülür" ya da "görülmez"
   der. Sınıflandırılmamış bir bağlam "görülür" sayılır (ADR-0160): yanlış
   ret bir ileti, yanlış kabul sessiz yanlış donanımdır.

## Sonuçlar

- Yeni tanı kodu yok. Bu denetim yalnız reddeder; yazılan SV değişmez.
- **ADR-0100'e dar istisna.** 0.1.26'da kabul edilip sığmayan 1918 biçimin
  826'sı reddedilir; bunların 6'sının sonucu sayıların denk gelmesiyle
  doğruydu (`a * b == (1 | 2) - 5`). Ek bağlamlarda (`match` sınananı,
  kaydırma miktarı, karşılaştırma, `>>`'nin sol yanı, bölen) sonucu denk
  gelerek doğru çıkan 119 biçim de reddedilir: `b >> (a | (300 | 1))`.
  Bunları kabul etmek her ifadede denk gelmeyi kanıtlamayı isterdi ve
  `b >> (a | 301)` zaten E2010 alır. CHANGELOG ve sürüm notu bunu örnekle
  yazar.
- `~`'li ağaç da değeriyle okunur: `~0 + 1` (u8) 256'dır ve `255 + 1` gibi
  E2010 alır (0.1.26 0 veriyordu); `-(~1)` ve `~(1 - 2)` de öyledir. Bunlar
  yukarıdaki 6'nın dışındadır, CHANGELOG'da ayrıca sayılır.
- `a + 301` (u8) E2010 alırken `a + (300 | 1)` kabul edilir. Bu fark 0.1'e
  özgüdür: yama sürümü doğru sonuç veren tasarımı reddetmez. 0.2'de tek düz
  kuralın (sığmayan literal ağacı her yerde E2010) gelip gelmeyeceği ayrı
  bir karardır.
- `~`'nin Karar 2 ve 4'teki değerini SV'ye taşıyan düzeltme #798'dir
  (üretici). 0.1.26 `(a + ~1) as u16`'da `~1`'i 9 bitte hesaplıyor ve
  a = 0 için 254 yerine 510 veriyordu.
- #789 üreticide (SV'nin genişliği), #790 sabit tablosunda, #794 ADR-0196'nın
  bölge genişliğinde düzeltilir; bu ADR onların kararını vermez.

## Doğrulama

- Karar 5'in her maddesi, Karar 4'ün işaretli ve işaretsiz hâli ve Karar
  6'nın her örneği için test (`tests/real_bugs`, `tests/ui`).
- 1918 biçimlik tarama yeni ikiliyle yeniden koşar; reddedilen ve bugün
  doğru olan biçimlerin sayısı bu ADR'deki sayıyla karşılaştırılır.
