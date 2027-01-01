# ADR-0196: Literalle Bölmede de W2015 — Bölmenin Genişliğini Bağlam Seçer (#787)

> Statü: Uygulandı
> İlgili: ADR-0112 (W2015; karar 3'ün "literal işlenende uyarı yok" maddesini değiştirir), ADR-0119 (İ3: anlamı değişecek yer önce geçiş uyarısı alır), ADR-0197 (literal ağacının değeri ve sığmayan ağaçta E2010, #793), ADR-0200 (Karar 2'nin genişliği iki yanı da literal olmayan bölmeye de uygulanır)
> Issue: #787
> Tarih: 2026-12-26
> Etkilenen: `crates/volt-hir/src/typeck/division_cut.rs` (YENİ), `binop.rs`,
> `check.rs`, `synth.rs`, `stmt.rs`, `matching.rs`,
> `crates/volt-difftest/src/model.rs` (`literal_div_cut`), `volt explain
> W2015`, `book/src/limitations.md`

## Sorun

ADR-0112 karar 3, öteki işlenen literalken W2015 vermez: literal karşı yana
uyarlanır ve bölmenin tipi o yanın aralığıdır. Ama o aralıktan genişliği
sonucun girdiği yer seçer. `y : u8 = (a + b) / 2` 8 bitte bölünür, toplamın
taşma biti bölmeden önce düşer: a = 200, b = 100 için sonuç 22, kesin değer
150 (Verilator 5.054). 0.1.25 tanı vermiyordu.

Değer v0.2.0'da değişecek (ADR-0188 K1). ADR-0119 İ3'ün dördüncü koşulu,
anlamı değişecek her yerin önce uyarı almasını ister; bu biçim almıyordu.

## Karar

1. **W2015 literal işlenenli bölmede de çıkar.** Koşul aynıdır: aritmetik
   işlenenin doğal genişliği bölmenin yapıldığı genişlikten geniş. Kod,
   ileti ve öneri değişmez.
2. **Bölmenin genişliği** doğal genişlik, onu saran ve genişliği
   işlenenlerine geçen işlemlerin (`+ - * / %`, `& | ^`, `-x`, `~x`,
   `if`/`match` kolları) doğal genişlikleri ve yazılı hedefin genişliğinin
   en küçüğüdür. Karşılaştırma, kaydırma, seçim, `as`, `match`'in sınananı
   ve tipsiz `let` bölmeyi kendi doğal genişliğinde okur.
3. **Uyarı yok:** hiçbir bit düşmüyorsa (`o : u9 = (a + b) / 2`), iki yan da
   literalse (değer kesin hesaplanır) ve üst düzey `const` değerinde.
4. Uyarı reddetmez, üretilen SV değişmez. ADR-0112'nin öteki kararları ve
   "Sınırlar" bölümü geçerlidir: uyarı kuralı söyler, donanımı değil.

## Fark testi

Model aynı kuralı şartnameden kurar (`Model::literal_div_cut`: §4 literalin
uyarlanması, §3.3 ve ADR-0025 aralığın kesişimi). İki yanda da literal
olmayan bölmenin işareti değişmedi.

## İlke denetimi (ADR-0119)

- **İ3:** kural değişmiyor; v0.2.0'da anlamı değişecek yerlerin eksik kalan
  geçiş uyarısı veriliyor. Yeni kod yok (ADR-0100).
- **Belirsizlikte hata:** kabul edilen girdi kabul edilmeye devam eder.

## Etki

Depodaki `.volt` dosyalarından yalnız bu uyarıyı bilerek taşıyan fikstürler
W2015 alır (`no_volt_file_in_the_repository_gets_w2015`).
