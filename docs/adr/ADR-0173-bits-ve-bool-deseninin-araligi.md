# ADR-0173: `bits<N>` ve `bool` Sınananda Değer Deseni Sınananın Aralığına Sığar — Sığmayan Desen E2010, Sığan Desen Kabul (#630)

> Statü: Uygulandı — 2026-12-10
> İlgili: ADR-0085 (değer deseni `x == P` gibi tiplenir ve sınananın aralığına sığar; bu ADR kuralı `bits<N>` ve `bool` sınanana uygular ve `x == P` okumasının bu iki tipteki istisnasını yazar)
> Issue: #630 (sessiz yanlış); spec notu #638 B6
> Tarih: 2026-12-09
> Etkilenen: `crates/volt-hir/src/typeck/matching.rs` (`check_value_pattern`, `bit_pattern_width`, `check_bit_pattern_literal`, `check_bit_const_pattern_fits`, `const_pattern_overflow`), `crates/volt-hir/src/typeck/literal_fold.rs` (`check_literal_in_range`, `check_literal_expr`'ten ayrıldı), `crates/volt-hir/src/typeck/diag.rs` (`literal_overflow`'un `bits<N>` ve `bool` üst sınırı), `crates/volt-hir/src/typeck/width.rs` (`uint_max`), `.cargo/mutants.toml` (`check_literal_expr`'in A1 kaydı taşınan karşılaştırmayla `check_literal_in_range`'e); spec: name-resolution.md §5.1, type-inference.md §3.9 (PR dışında yama; `docs/spec/` bakımcının)
> DOKUNULMADI: üretici (`volt-sv-emit`), `volt_ast::match_cover`; sığan desenlerin SV'si; yeni tanı kodu, sözdizimi, nitelik, `Volt.toml` anahtarı ya da komut seçeneği yok

## Sorun

Sınananı `bits<N>` ya da `bool` olan bir `match`'te sınananın aralığına
sığmayan tamsayı deseni tanısız kabul ediliyordu; üretici deseni
sınananın genişliğine keserek yazıyordu, kol yazılandan başka bir
değerde seçiliyordu:

```volt
module Bp {
    in  bt : bits<3>
    out y  : u2
    y = match bt { 9 => 1, _ => 3 }   // SV: 3'h1: y = 2'd1;  (bt = 1 bu kolu seçer)
}
```

main 0d649582'de ölçülen biçimler (hepsi tanısız):

| Biçim | Sınanan | SV etiketi |
|---|---|---|
| `9 =>`, `0x9`, `0b1001`, `0b1_001` | `bits<3>` | `3'h1:` |
| `-1 =>` | `bits<3>` | `-3'd1:` (3 bitte 7) |
| `const K : u8 = 9`, `K =>` | `bits<3>` | `3'h1:` |
| `const K : i8 = -1`, `K =>` | `bits<3>` | `-3'd1:` |
| `const K : u4 = 9`, `K => 1, 1 => 2` | `bits<3>` | `3'h1:` ve `3'd1:` (iki aynı etiket, W2014 yok) |
| `9 \| 1 =>`, `1 \| 9 =>` | `bits<3>` | `3'h1, 3'd1:` |
| `9 \| 2 => 1, 1 => 2` | `bits<3>` | bt = 1'de 9 için yazılan kol kazanır, `1 =>` hiç seçilmez |
| `2 =>`, `2 \| 0 =>`, `-1 =>`, `const K : u8 = 2` | `bool` | `1'h0:`, `1'h0, 1'd0:`, `-1'd1:`, `1'h0:` |
| `match (x as bits<3>) { 9 => .. }` | `bits<3>` | `3'h1:` |
| `0x40_0000_0000_0000_0000` (2^70) | `bits<70>` | `70'h0:` |
| `match instr[6:0] { 0x133 => .. }` | `bits<7>` | `7'h33:` (çözücü 0x33 işlem kodunu eşler) |
| generic modülde `N =>`, `G<9>` | `bits<3>` | `3'h1:` |
| `-1 =>` | `bits<128>` | `-128'd1:` |

Aynı biçimler `uN`/`iN` sınananda doğru: `match u { 9 => .. }` (`u : u3`)
`error[E2010]: literal 9 does not fit in type u3 (maximum 7)` alır,
`match (x as u3) { 9 => .. }` de. Neden `typeck/matching.rs`'teydi:
`check_value_pattern` aralık denetimini yalnız sınananın tamsayı aralığı
varken (`int_range` `Some`) yapıyordu; `bits` ve `bool` için `None`
döndüğünden literal de `const` adı da denetlenmiyordu. Belgeler böyle bir
istisna yazmaz: name-resolution.md §5.1 "Değer deseni `x == P` gibi
tiplenir: literal ve sabitin değeri sınananın aralığına sığmalı (E2010)"
der; ADR-0085 `u8` üzerinde `300`'ü (`8'd300` = 44) kapanmış bir sessiz
yanlış olarak kaydeder.

Belgelerde açık kalan soru: `bits<3>` için `bt == 5` E2003'tür
("comparison operands must have the same type"; bits ham bittir, sayı
değildir — type-inference.md §3.3), ama `5 =>` deseni kabul ediliyordu.
Değer deseni `x == P` gibi tiplenseydi `5 =>` de E2003 olurdu.

## Karar

### 1. `bits<N>` sınanan: desen 0..2^N − 1 aralığına sığar

Sınanan `bits<N>` ise bir tamsayı değer deseninin değeri 0..2^N − 1
aralığında olmalı; sığmayan desen **E2010**'dur. Kural her tamsayı
desenine uygulanır: literal (onluk, `0x`, `0b`, `_` ayırıcılı), `-K`
(negatif literal), sayı tipli `const` adı ve generic parametre (örneğin
değeriyle, monomorf edilmiş hâliyle), alternatif desenin (`P | Q`) her
parçası. Sınanan `as bits<N>` dönüşümü ya da bit seçimi (`instr[6:0]`,
`bits<7>`) olabilir; kural sınananın tipine bakar.

- Negatif değer hiçbir zaman sığmaz (type-inference.md §4: negatif
  literal `uN`/`bits<N>`'e sığmaz). `-0` 0'dır ve sığar.
- N ≥ 128'de negatif olmayan her literal sığar (literal en çok
  2^128 − 1).
- −2^127'nin altındaki negatif literal derleme zamanı aralığının
  dışındadır: `u3` sınananda olduğu gibi **E2022**.

### 2. `bool` sınanan: desen 0..=1 aralığına sığar

Sınanan `bool` ise aynı kural 0..=1 aralığıyla geçerlidir: `0` ve `1`
desenleri (ve değeri 0 ya da 1 olan sayı tipli `const`) kabul edilir,
`2`, `-1`, `2 | 0` ve değeri 2 olan `const` E2010 alır. `true` ve `false`
desenleri değişmez.

### 3. Sığan desen kabul edilir; `x == P` okumasının bu iki tipteki istisnası

Sığan tamsayı deseni `bits<N>` ve `bool` sınananda bugünkü gibi kabul
edilir (`match instr[6:0] { 0x33 => .. }`, `match b { 0 => .., 1 => .. }`),
`bt == 5` E2003 kalsa da. Bu iki tipte desen, ifade bağlamındaki
karşılaştırma gibi değil, **sınananın bit kalıbı** olarak okunur: değer
deseni `x == P` gibi tiplenir kuralının değer yarısı (değer sınananın
aralığına sığar, E2010) geçerlidir, tip yarısı (iki yan aynı tipte,
E2003) bu iki tipte uygulanmaz.

Gerekçe:

- Desende yalnız eşitlik vardır ve değer 0..2^N − 1 aralığına sığdığı
  sürece ona karşılık gelen N bitlik kalıp tektir: `5` ile `bits<3>`'ün
  `101`'i arasında yorum belirsizliği yoktur. İfade bağlamında `bt == 5`
  bir aritmetik bağlam açar (genişlik, işaret, esnek aralık; ADR-0106);
  bits'i sayı saymamak orada açık `as uN` dönüşümünü ister. Desen bu
  soruların hiçbirini açmaz.
- Komut çözücüler ve durum kodları bu biçimde yazılır
  (`match instr[6:0] { 0x33 => .. }`); kabulü kaldırmak doğru tasarımları
  bozar ve kaynakta yalnız `as u7` gürültüsü ekler. Bakımcının #630
  kararı (v0.1.16 kapsamı) sığan desenleri korur.
- Sığmayan desende bit kalıbı yoktur: üretici ancak keserek yazabilir,
  bu da sessiz yanlıştır. Kural tam olarak bunu reddeder.

`bits<N>` ve `bool` sınananda desen tipinin öteki bakımları eski kuralda
kalır: sayı olmayan `const` (ör. `const K : bool`) `bits<N>` sınananda
tanı almaz, `const K : bits<3>` deseni bugünkü gibi E0003'tür (#422).
Bunlar bu ADR'nin kararı değildir (Sınırlar).

### 4. Tanı: var olan E2010 iletileri, sınananın tipiyle

Yeni tanı kodu yok. İletiler `uN` sınananın iletileriyle aynıdır, tip
adı sınananınkidir:

- çıplak literal: `literal 9 does not fit in type bits<3> (maximum 7)`,
  `literal 2 does not fit in type bool (maximum 1)`; etiket "value is
  outside the type's range", help "use a wider type or reduce the value";
- `-K`: `literal expression evaluates to -1, which does not fit in type
  bits<3> (0..=7)` (literal ifadesinin iletisi, gerekçe notuyla);
- `const` adı: `constant 'K' = 9 does not fit in type bits<3> of the
  matched value`; etiket "this arm could never be taken", help "match on
  a wider value, or remove the arm".

Generic parametre monomorf edilince desende literaldir; ileti `u3`
sınanandaki gibi literalin iletisidir. Hiçbir ileti makine önerisi
taşımaz (bugün de taşımıyordu); gidiş-dönüş fikstürü gerekmez.

### 5. Değişmeyenler

- Sığan desenlerin SV'si değişmez: E2010 alan desen üreticiye ulaşmaz,
  üreticiye ve `match_cover`'a dokunulmaz. Derlem karşılaştırması (depodaki
  bütün `.volt` dosyaları ve kitabın `volt` blokları, `volt check --format
  json` ve `volt build --single-file --emit=sva,sdc,xdc,rust,c,regmap`)
  yalnız yeni E2010'ları gösterir.
- `uN`/`iN` sınananın kuralı ve iletileri değişmez.

### 6. Sürüm

ADR-0100: sessiz yanlış düzeltmesi son haneye girer. Önce kabul edilen
girdi (sığmayan desen) reddedilir; değişiklik `CHANGELOG.md`'de ve sürüm
notunun "Behavior changes" bölümünde "Davranış değişikliği" olarak yazılır.

## İlke denetimi (ADR-0119 §3)

1. **Beyan:** istenmez; aralık sınananın yazılı tipinden gelir.
2. **Çıkarım:** yok. Aralık sınananın tipinin (`bits<N>`, `bool`) yerel
   ve tek cevaplı sonucudur; desen kendi kolunda denetlenir.
3. **Anlam değişikliği:** yok. Sığan desen aynı donanımı üretir
   (derlemde SV aynı); sığmayan desen artık reddedilir, yani hiçbir
   tasarım aynı kodla ve uyarısız başka bir devre üretmez. Önce kabul
   edilen girdinin reddi sessiz yanlış düzeltmesidir (ADR-0100, son
   hane); İ3'ün geçiş uyarısı gerekmez.
4. **Niyet tahmini:** yok. Tanı ne olduğunu (değer, tip, aralık) söyler;
   help genel kalır, makine önerisi yoktur.
5. **Eşdeğer yazımlar:** `9`, `0x9`, `0b1001`, `0b1_001` aynı değerdir ve
   aynı tanıyı alır (`tests/ui/fail/6301_*`); deyim ve ifade `match`'i
   aynı kuralı izler (`tests/ui/fail/630_*`, ADR-0117'nin `match_form`
   yeniden yazımı `on`/`comb` içinde iki biçimi karşılaştırır).
   `bits<N>` sınananda `5 =>` ile `bt == 5`'in farkı (Karar 3) iki
   eşdeğer yazım değildir: şartname ikisini ayrı kurallarla yazar.

## Sonuçlar

- Sığmayan desen derleme hatasıdır; donanım artık yazılmayan bir değerde
  kol seçemez. Etkilenen kullanıcı deseni sınananın aralığına göre
  düzeltir (ör. `instr[6:0]` için 0x00..0x7F) ya da daha geniş bir değer
  üzerinde eşler.
- Spec: name-resolution.md §5.1'e `bits<N>` ve `bool` sınananın satırı;
  type-inference.md §3.9'un desen maddesine E2010.

## Doğrulama

- Birim: `typeck/matching.rs` `issue_630_*` (düzeltmeden önce beşi
  başarısız, sonra altısı geçer).
- ui: `tests/ui/fail/630_*`, `6301_*`..`6306_*` (21 işaretli biçim,
  `crates/volt-driver/tests/bits_pattern_fits_tests.rs` her satırı
  iletisiyle sınar); `tests/ui/pass/630_bits_pattern_fits.volt` (sığan
  desenler; test bloklarının değerleri desenlerden elle, Verilator'da).
- Gerçek hata derlemi: `tests/real_bugs/630_bits_pattern_does_not_fit.volt`.

## Sınırlar

- `bits<N>` sınananda `true`/`false` deseni ve `const K : bool` deseni
  tanı almaz (bugün `bits<3>` üzerinde `1'b1:`/`3'd1:` yazılır; bt = 1
  seçer). Bu, sığma değil tip sorusudur; ayrı bir karar ister.
- `const K : bits<N>` deseni E0003 kalır (#422).
