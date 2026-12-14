# ADR-0176: Generic Parametrenin Bildirilen Tipi Her Yerde Geçerlidir — Takma Ad, Modül Düzeyi `for` ve Argümanın Değer Kümesi

> Statü: Önerildi — 2026-12-14
> İlgili: ADR-0148 (Sınırlar'ın "Takma ad" ve "`G<2>`" maddelerini kapatır; literalin bildirilen tipini taşıyan yan tablo modül düzeyi `for` açılımında da taşınır; negatif literal argüman işaret ve büyüklüktür), ADR-0041 (monomorfizasyon: monomorfun parametre tipleri çözülür), ADR-0056 (modül düzeyi `for` açılımı: yinelemenin klonu generic literalin girişini alır, Trit olabilecek literali katlamaz)
> Issue: #484, #485, #697
> Tarih: 2026-12-14 (bakımcının kararları 2026-12-14: #697 bu değişiklikte düzeltilir; kullanılmayan parametrenin E2011'i argümanın konumundadır; örneklenen şablonda tanımsız parametre tipinin E1001'i kabul; aritmetik argüman kapsam dışı)
> Etkilenen: `crates/volt-ast/src/lib.rs` (`MonoParam`, `GenerateInfo::mono_params`), `crates/volt-syntax/src/parser/mono/mod.rs` (`signed_literal`, `record_arg_sites`, `clone_template`), `crates/volt-syntax/src/parser/mono/clone.rs` (`clone_expr`, `keeps_declared_type`, `fold_binary`), `crates/volt-hir/src/resolve/body.rs` (`resolve_module_body`), `crates/volt-hir/src/typeck/type_ref.rs` (`declared_trit`), `crates/volt-hir/src/typeck/generic_arg.rs` (YENİ), `crates/volt-hir/src/typeck/{synth,check,stmt,mod}.rs`, `tests/real_bugs/484_generic_trit_alias.volt` (YENİ), `tests/real_bugs/697_generic_trit_in_module_for.volt` (YENİ), `tests/ui/fail/{4841,4842,4843,4844,4851,4852,4853,6971,6972,6973}_*.volt` (YENİ), `tests/ui/pass/{4841,6971}_*.volt` (YENİ), `crates/volt-hir/tests/generic_trit_alias_tests.rs` (YENİ), `crates/volt-syntax/tests/{generic_arg_literal_tests,generic_literal_in_for_tests}.rs` (YENİ), `crates/volt-driver/tests/generic_trit_sim_tests.rs`, `crates/volt-driver/tests/seeded_bugs/specials.rs`, `book/src/limitations.md`, `CHANGELOG.md`
> DOKUNULMADI: tanı kodları ve iletileri (yeni kod yok, ADR-0100); `docs/spec/` (kurallar spec'te zaten böyle yazılı: type-inference.md §3.2, sv-mapping.md §9); Trit dışındaki generic const tiplerinin tiplenmesi (ADR-0148 §3); blok içi `for` (`comb`, `on`; açılmaz, doğruydu)

## Sorun

ADR-0148 generic `const S : Trit` parametresini tip denetiminde Trit
yaptı: monomorfizasyon parametreyi literale çevirir, literalin bildirilen
tipini bir yan tabloya yazar (`GenerateInfo::generic_literals`), tip
denetimi tabloyu okur. Kural üç yerde uygulanmıyordu. Ölçümler main'de
(560199fb), değerler Verilator 5.054'te (`volt test`, Docker); S = +1, x :
i8 = -128, z : i2 = -2.

**#484, takma ad.** `type W = Trit`, `module M<const S : W>`. Tablo
şablonun tip referansını tutar; şablon örneklenince öğe listesinden
çıkar, ad çözücü tip yolu `W`'yi hiç çözmez ve tip denetimi referansa
yalnız `Trit` yazılmış mı diye bakar. S literal tipleniyordu:

| Biçim | `const S : W` (main) | `const S : Trit` |
|---|---|---|
| `(-S * x) as i12`, `(-S * z) as i12`, `(-S * x) < 0`, `let q = -S * x` | +128, +2, false, +128 (test düşer) | -128, -2, true, -128 |
| `(S * x) as i12` | -128 ve W2010 | -128 |
| `let ls = S` sonra `-ls * z`; `match` kolundaki S | E2001 | geçer |
| `match S { 1 => … }` | E2005 | geçer |
| `x[S]`, `y = S` (y : i8) | tanısız | E2003 |
| `M<2>`, S okunuyor | tanısız (W2010) | E2011 |

Zincir (`type V = W`) ve iki parametreli şablonun ikinci parametresi aynı
sonucu veriyordu. Aynı kökten bir tanı boşluğu daha: örneklenen şablonun
parametre tipindeki tanımsız ad (`const S : Missing`) tanısız kabul
ediliyordu; hiç örneklenmeyen şablonda aynı ad E1001 alır.

**#697, modül düzeyi `for`.** Takma ad gerekmez. Modül düzeyi `for`
açılımı (ADR-0056) monomorfun gövdesini yineleme başına yeniden klonlar;
`Cloner::clone_expr` döngü literalinin girişini (`loop_literals`) klona
geçiriyor, generic literalin girişini geçirmiyordu. Açılım ayrıca iki
literalli aritmetiği katlar: `S + 1` tamsayı literali 2 oluyordu.

| Biçim (`const S : Trit`, `G<1, 1>`) | döngü gövdesinde (main) | döngünün dışında |
|---|---|---|
| `(-S * z) as i12`, modül düzeyi `for` ve iç içe `for` | +2 (test düşer) | -2 |
| aynısı, `comb` ve `on` içindeki `for` | -2 | -2 |
| `u[S]`, `y = S` (y : i8) | tanısız | E2003 |
| `u[S + 1]` | tanısız (bit 2) | E2003 (i3 indeks, ADR-0147) |
| `S * 2` | tanısız | E2011 |

Üretilen SV döngü gövdesinde `12'((-12'sd1 * 12'(z)))`, dışında Trit
seçicisiydi.

**#485, iki tanı boşluğu.** (1) Trit parametresinin değeri yalnız
literalinin tiplendiği yerde denetleniyordu (ADR-0148 Sınırlar): gövdesi
S'yi okumayan modül `M<2>`'yi tanısız kabul ediyordu. (2) Negatif literal
argüman ayrıştırıcının `i128` değerlendirmesinden geçiyordu: büyüklüğü
2^127 ve üstü olan `-K` "sabit değil" sayılıp E2008 alıyordu (`K : i8`
için `M<-170141183460469231731687303715884105728>`); `sint<128>`'in en
küçük değeri -2^127 de reddediliyordu.

## Karar

### 1. Monomorfun parametre tipleri çözülür (#484)

Monomorfizasyon her monomorf için parametrelerini bir yan tabloya yazar:
`GenerateInfo::mono_params`, klonun ad span'i → parametre başına
bildirilen tipin şablondaki referansı, argümanın işareti ve büyüklüğü,
monomorfu adlandıran her örneklemede argümanın konumu. Ayrıştırıcı tipi
yine yorumlamaz.

Ad çözücü monomorfun modül kapsamında her parametreyi bildirdikten sonra
(ADR-0041'in tablosu, `mono_generics`) o parametrenin bildirilen tipini
çözer: sıra ve kapsam, örneklenmeyen şablonunkiyle aynıdır
(`declare_generics`). Tip denetimi literalin bildirilen tipini takma ad
zinciri boyunca hedefine kadar izler (`declared_trit`): `Trit`'e varan
parametre Trit'tir ve ADR-0148'in bütün kuralları ona uygulanır. Zincir
birimdeki öğelerden uzun olamaz; kendine dönen takma ad (E4009) Trit
değildir. Başka bir tipin takma adı (`type B = i8`) ADR-0148 §3'teki gibi
literal kalır.

Sonucu: parametre tipindeki tanımsız ad, örneklenen şablonda da
örneklenmeyen şablondaki E1001'i alır (aynı konum, aynı ileti; birden çok
monomorfun aynı tanısı katlanır).

### 2. Yinelemenin klonu literalin bildirilen tipini taşır (#697)

`Cloner::clone_expr` klonladığı düğümün `generic_literals` girişini yeni
düğüme yazar (döngü literalinin girişi gibi, düğümün kendi yazımında;
açılım bütçesi değişmez). Modül düzeyi `for` ve iç içe `for` gövdesindeki
S, döngünün dışındaki S ile aynı tiplenir.

Açılımın katlaması (`fold_binary`) bildirilen tipi bir tamsayı tipi
olarak yazılmamış parametrenin literaline dokunmaz: `Trit` ve bir takma
ad olabilecek ad (`W`). `S + 1` ikili işlem kalır, tip denetimi onu Trit
toplamı (i3) olarak tipler. Bildirilen tipi `uN`, `iN`, `uint<N>`,
`sint<N>` ya da genişliği adında yazılı (`u128`) olan parametrenin
literali ve döngü değişkeninin literali önceki gibi katlanır. Bu
ayrıştırıcının tipi yorumlaması değildir: kural "tamsayı olarak yazılmış
mı" sorusudur, Trit'i tanıyan yer yine tip denetimidir (ADR-0137).

### 3. Trit argümanı değer kümesindedir, parametre okunmasa da (#485)

Tip denetimi her monomorfun gövdesinden sonra tabloya bakar
(`generic_arg.rs` `check_trit_args`): bildirilen tipi Trit olan, gövdenin
hiç tiplemediği ve argümanı {-1, 0, +1} dışında olan parametre için,
monomorfu adlandıran her örneklemede **argümanın konumunda** E2011.
İleti, etiket ve yardım Trit bağlamındaki literalinkidir
(type-inference.md §3.2: "kümenin dışındaki argüman Trit bağlamındaki
literal gibi E2011 alır"); etiket değeri işaretiyle yazar (`-2 is not in
this set`).

Gövdenin tiplediği parametre değerini orada denetletir (ADR-0148): tanı
eskisi gibi kullanım yerindedir, argüman ikinci bir tanı almaz
(bakımcının kararı). Kullanım monomorf başına kaydedilir: `G<1, 2>`
gövdesi S'yi okuyup `G<0, 2>` gövdesi (boş döngü) okumuyorsa her biri
kendi yerinde bir E2011 alır.

### 4. Negatif literal argüman işaret ve büyüklüktür (#485)

`M<-K>` ve `M<(-K)>` (K bir literal) değerlendirilmeden okunur
(`signed_literal`): işaret ve 2^128 - 1'e kadar büyüklük, çıplak
literalin okunduğu gibi (#207). Sıfırın işareti yoktur (`M<-0>` ile `M<0>`
aynı monomorftur). Değer parametrenin tipine sığmıyorsa var olan E2010'u
alır (`minimum …`); `sint<128>` parametresine -2^127 sığar. Aralığını
ayrıştırıcının okumadığı tipte (`Trit`) değer kümesini §3 denetler.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; parametrenin tipi yazılıdır.
2. **Çıkarım (İ2):** S'li ifadenin tipi tek cevaplıdır ve S'nin nerede
   okunduğuna (döngü içi, dışı) ya da tipinin nasıl yazıldığına (`Trit`,
   takma ad) bağlı değildir.
3. **Anlam değişikliği (İ3):** önce kabul edilen girdinin tipi ve değeri
   değişir, bir kısmı reddedilir; hepsi takma adlı Trit parametresinde ve
   modül düzeyi `for` gövdesindeki Trit parametresinde: `S * x` i(2N)'den
   iN'e iner (köşede `(-S * z) as i12` +2 → -2), `x[S]`, `y = S` (y : iN),
   `S * u` E2003, `S * 2` ve okunan `M<2>` E2011. Ayrıca: okunmayan Trit
   parametresinin küme dışı argümanı E2011; örneklenen şablonda tanımsız
   parametre tipi E1001. Gerekçe ADR-0100: sessiz yanlış ve yanlış tanı
   düzeltmesi. Önce reddedilen girdi kabul edilir: takma adlı S ile `match
   S`, `S == 1`, `let ls = S` sonra `ls * z`; `sint<128>` parametresine
   -2^127. E2008 alan büyük negatif literal E2010 alır. CHANGELOG'da
   "Davranış değişikliği" maddeleri.
4. **Niyet tahmini (İ4):** uygulanmaz.
5. **ADR-0139 denetimi.** Değer kümesi tip denetimindedir (`declared_trit`
   ve `check_int_lit`'in Trit kuralı); ayrıştırıcı ve üretici Trit'in
   temsilini öğrenmez. `is_trit`'in sözdizimsel kolları büyümez.

## Doğrulama

- **Önce kırmızı (main ikilisi, 560199fb):** yeni on `tests/ui/fail`
  dosyasının dokuzu tanısız kabul edilir, biri (4853) E2010 yerine E2008
  alır; `tests/ui/pass/4841` E2001/E2003 alır. İki `tests/real_bugs`
  dosyası `volt test`'te köşe testinde düşer (`1 passed; 1 failed`),
  dalda `2 passed`.
- **Değerler (Verilator 5.054, Docker):** takma adlı, zincirli ve iki
  parametreli şablonda on biçim (fn argümanı, `let`, `match` dahil) ve
  takma adsız biçim: dalda 40 testin 40'ı geçer; main'de takma adlı üç
  şablonun dörder testi düşer. Döngü biçimleri (modül düzeyi, iç içe,
  `comb`, `on`; `Trit` ve `W`): dalda 10/10, main'de 3/10.
- **`generic_trit_sim_tests`:** S'li her biçimin aynı yerdeki Trit
  sinyaline eşitliği takma ad zinciriyle bildirilen parametre için de
  sınanır.
- **Seeded-bug derlemi (ADR-0113):** `trit.generic-alias`,
  `trit.generic-argument-out-of-set`, `trit.generic-in-module-for`; beklenen
  kodlar spec'ten (§3.2, §3.5, §5, ADR-0003).

## Sınırlar

- **Aritmetik argüman:** `M<0 - K>`, K `i128`'e sığmayan bir literal,
  E2008 kalır (ayrıştırıcının sabit değerlendirmesi `i128`'dir);
  bakımcının kararıyla kapsam dışı.
- **64 bitten geniş adlı tipler** (`const K : i128`): ayrıştırıcı bunları
  ad olarak taşır ve argümanın aralığını denetlemez (`sint<128>`
  denetlenir); main'de de böyledir. Takma adlı tamsayı tipi (`type B =
  i8`, `const K : B`) de denetlenmez. İkisi için issue metni önerildi.
- **Katlama:** takma adı bir tamsayı tipi olan parametrenin literali
  (`type B = u8`, `const K : B`) modül düzeyi `for` gövdesinde artık
  katlanmaz (`K + 1` ikili işlem kalır); değeri aynıdır, tip denetiminin
  literal aritmetiği hesaplar.
- **Desen konumu** ve **yerleşik primitifler** ADR-0148 Sınırlar'daki
  gibidir.

## Reddedilenler

- **Takma adı ayrıştırıcıda çözmek.** Ad çözümünü (gölgeleme, dosya
  görünürlüğü, `use`) ikinci bir yerde yazmak olurdu; çözücü zaten var.
- **Monomorfa tipin bir kopyasını klonlamak.** Şablonun referansı her
  monomorfta aynı tanıma çözülür; kopya, tanımsız adın tanısını monomorf
  başına ayrı konum bağlamıyla çoğaltırdı.
- **Tip denetiminde `resolve_type_ref` ile tipi kurmak.** Parametre
  tipinin genişlik tanılarını (E2025) örneklenen şablonda yeni yerlerde
  üretirdi; soru yalnız "Trit mi"dir.
- **Küme dışı argümanı ayrıştırıcıda E2010 ile reddetmek.** Değer kümesi
  tip denetimindedir (ADR-0139), kod Trit için E2011'dir ve ayrıştırıcı
  takma adı görmez.
- **Kullanılan parametrede tanıyı da argümana taşımak.** Var olan
  tanıların konumunu değiştirirdi (bakımcının kararı: değişmesin).
- **Döngü gövdesinde bütün generic literallerin katlamasını kapatmak.**
  Tamsayı parametreli tasarımların SV'sini değiştirirdi.
