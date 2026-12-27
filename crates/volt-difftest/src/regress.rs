//! Sabit regresyon kümesi: fark testinin bulduğu her kök nedenin en küçük
//! örneği. Her koşunun ilk toplu koşusudur (CI'daki küçük koşu dahil);
//! `VOLT_DIFFTEST_COUNT=0` yalnız bunu koşturur. Her örnek bulunduğu
//! issue'yu taşır.
//!
//! Beklenen değerin iki kaynağı vardır. Her vektörde değer referans
//! modelden gelir (`model.rs`). Ayrıca her issue'nun en az bir örneğinde
//! girişler ve beklenen çıkış spesifikasyondan elle hesaplanmıştır
//! (`pin`), gerekçesi örneğin altındaki yorumda; koşucu bu değerleri
//! Verilator'un çıktısıyla modelden bağımsız karşılaştırır. Model ile
//! derleyici aynı yanlışı yapsa bile elle hesaplanan değer onu yakalar;
//! `pins_agree_with_the_model` modelin de aynı değeri verdiğini sınar.
//! Elle hesap yalnız spesifikasyonun ya da bir ADR'nin değeri belirlediği
//! örneklerdedir: değeri bir varsayım etiketine (A1–A16; ADR-0108, ADR-0144) bağlı
//! örnek (işaretsiz çıkarmanın sarması, esnek toplamın kaydırması) elle
//! sabitlenmez. A12'nin okuması (işaretli `>>` genişlik kadar ya da fazla
//! kaydırınca işaretle dolar) ADR-0120'de kural olarak yazıldı; #302'nin
//! elle hesabı o kurala dayanır. A15'in okuması da kuraldır (ADR-0145
//! Karar 8): `t * x` (x : iN) bir işlemin işleneniyken iN içinde sarar
//! (t = -1, x = iN::MIN → iN::MIN); en üstte geniş bir hedefe yazılınca
//! ADR-0041 ile hedefe itilir. #463'ün A15 örnekleri o kurala dayanır.

use crate::ast::{BinOp, Expr, LitFmt, PortTy, UnOp};

fn p(k: usize) -> Expr {
    Expr::Port(k)
}

fn lit(v: i128) -> Expr {
    Expr::Lit(v, LitFmt::Dec)
}

fn hex(v: i128) -> Expr {
    Expr::Lit(v, LitFmt::Hex)
}

fn wide(v: u128, f: LitFmt) -> Expr {
    Expr::WideLit(v, f)
}

fn bin(op: BinOp, a: Expr, b: Expr) -> Expr {
    Expr::bin(op, a, b)
}

fn cast(a: Expr, t: PortTy) -> Expr {
    Expr::cast(a, t)
}

fn range(a: Expr, h: u32, l: u32) -> Expr {
    Expr::Range(Box::new(a), h, l)
}

fn index(a: Expr, i: Expr) -> Expr {
    Expr::Index(Box::new(a), Box::new(i))
}

/// Spesifikasyondan elle hesaplanmış bir değer: port başına giriş
/// (işaretli tipte işaretli değer; 128 bitlik işaretsiz portta 128 bitlik
/// örüntünün i128 okuması, 2^127 = `i128::MIN`) ve ifadenin doğal
/// tipindeki (`wide`: örneğin geniş hedefindeki) beklenen değer (`bool`
/// için 0/1).
#[derive(Clone, Debug)]
pub struct Pin {
    pub inputs: Vec<i128>,
    pub want: i128,
    pub wide: bool,
}

/// Regresyon örneği: issue, açıklama, port tipleri, ifade, elle
/// hesaplanmış değerler.
pub struct Regression {
    pub issue: &'static str,
    pub what: &'static str,
    pub ports: Vec<PortTy>,
    pub expr: Expr,
    pub pins: Vec<Pin>,
    /// C biçiminin `let`'e çıkaracağı alt ifadenin yolu (`Expr::at`);
    /// `None`: rastgele iç düğüm. Sabit yol, r biçiminin gövde `let`'ini
    /// tohumdan bağımsız kılar (#132).
    pub extract: Option<Vec<usize>>,
    /// w biçiminin (ifade daha geniş bir hedefe yazılır, ADR-0041 itmesi)
    /// sabit hedefi; `None`: rastgele genişlik.
    pub wide: Option<PortTy>,
}

impl Regression {
    fn pin(mut self, inputs: &[i128], want: i128) -> Regression {
        assert_eq!(inputs.len(), self.ports.len(), "{}", self.what);
        self.pins.push(Pin {
            inputs: inputs.to_vec(),
            want,
            wide: false,
        });
        self
    }

    /// Geniş hedefte (`target`, w biçimi) elle hesaplanmış değer.
    fn pin_wide(mut self, target: PortTy, inputs: &[i128], want: i128) -> Regression {
        assert_eq!(inputs.len(), self.ports.len(), "{}", self.what);
        assert!(
            self.wide.is_none_or(|t| t == target),
            "{}: tek geniş hedef",
            self.what
        );
        self.wide = Some(target);
        self.pins.push(Pin {
            inputs: inputs.to_vec(),
            want,
            wide: true,
        });
        self
    }

    fn extracting(mut self, path: &[usize]) -> Regression {
        self.extract = Some(path.to_vec());
        self
    }
}

fn r(issue: &'static str, what: &'static str, ports: Vec<PortTy>, expr: Expr) -> Regression {
    Regression {
        issue,
        what,
        ports,
        expr,
        pins: Vec::new(),
        extract: None,
        wide: None,
    }
}

pub fn all() -> Vec<Regression> {
    use PortTy::*;
    vec![
        // ── `as`: SV ifadesinin işareti hedefin işareti değil ──
        r(
            "#115",
            "sign-extending cast to a signed type compares unsigned",
            vec![SInt(10)],
            bin(BinOp::Gt, cast(p(0), SInt(11)), lit(880)),
        )
        // `p0 as i11 > 880`, p0 : i10. type-inference §3.6: i10 → i11
        // genişletmedir, değer korunur (-1 → -1). §3.3/§4: soneksiz 880
        // karşı yanın tipini (i11) alır ve sığar; karşılaştırma iki i11
        // arasında, işaretli: -1 > 880 yanlış. i10'un en büyüğü 511 < 880,
        // ifade hep yanlış. Düzeltmeden önce SV `{{1{a[9]}}, a} > 11'sd880`
        // işaretsizdi: -1 = 2047 > 880, doğru.
        .pin(&[-1], 0)
        .pin(&[-512], 0)
        .pin(&[511], 0),
        r(
            "#115",
            "narrowing cast to a signed type compares unsigned",
            vec![SInt(36)],
            bin(BinOp::Gt, cast(p(0), SInt(1)), lit(0)),
        ),
        r(
            "#115",
            "zero-extending cast to a signed type shifts logically",
            vec![UInt(22), UInt(1)],
            bin(
                BinOp::Gt,
                bin(BinOp::Shr, cast(p(0), SInt(38)), p(1)),
                lit(-92_102_428_598),
            ),
        ),
        r(
            "#115",
            "sign-extending cast then right shift is logical",
            vec![SInt(7)],
            bin(BinOp::Shr, cast(p(0), SInt(50)), lit(8)),
        ),
        r(
            "#115",
            "narrowing a signed sum to an unsigned type keeps the sign",
            vec![SInt(14)],
            cast(bin(BinOp::Add, p(0), p(0)), UInt(7)),
        ),
        r(
            "#115",
            "negating a sign-extended value",
            vec![SInt(2)],
            Expr::un(UnOp::Neg, cast(p(0), SInt(4))),
        )
        // `-(p0 as i4)`, p0 : i2. §3.6: i2 → i4 değer korunur; §3.4: tekli
        // `-` i4'ü i5 yapar, -(-1) = 1 ve -(-2) = 2 sığar (i5: -16..15).
        // Önceden `-(5'({{2{s2[1]}}, s2}))`: birleştirme işaretsiz, 5 bitte
        // sıfırla genişliyor, -(01111) = 0x11 = -15.
        .pin(&[-1], 1)
        .pin(&[-2], 2)
        .pin(&[1], -1),
        // ── literaller ──
        r(
            "#116",
            "hex literal in a signed comparison",
            vec![SInt(50)],
            bin(BinOp::Gt, p(0), hex(0)),
        )
        // `p0 > 0x0`, p0 : i50. §4: soneksiz literal karşı yanın tipini
        // (i50) alır; yazımı (onaltılık) değerini değiştirmez, değer 0.
        // İşaretli karşılaştırma: -1 > 0 yanlış, 1 > 0 doğru. Önceden
        // `50'h0` işaretsizdi ve karşılaştırmayı işaretsiz yapıyordu.
        .pin(&[-1], 0)
        .pin(&[1], 1),
        r(
            "#116",
            "hex literal in a signed bitwise operation",
            vec![SInt(18)],
            bin(BinOp::Gt, bin(BinOp::Or, p(0), hex(0x1FFFF)), lit(95146)),
        ),
        r(
            "#116",
            "most negative literal of the width",
            vec![SInt(1)],
            cast(bin(BinOp::Mul, p(0), lit(-1)), UInt(35)),
        )
        // `(p0 * (-1)) as u35`, p0 : i1. §3.4: `-1` soneksiz literaldir;
        // §3.3: literal karşı yanın tipini (i1) alır, -1 i1'e sığar;
        // i1 * i1 → i2 (`*` genişlikleri toplar), (-1)(-1) = 1, i2'ye
        // sığar. §3.6: i2 → u35 işaret değişimi; değer pozitif olduğundan
        // hangi işaretle genişlerse genişlesin 1. Önceden `-1'sd1` geniş
        // bağlamda +1'e dönüyordu: sonuç 0x7_FFFF_FFFF.
        .pin(&[-1], 1)
        .pin(&[0], 0),
        // ── değeri bağlama göre değişen alt ifade (#106 sınıfı) ──
        r(
            "#117",
            "unsigned subtraction under a wider product",
            vec![UInt(12), UInt(12)],
            bin(BinOp::Mul, bin(BinOp::Sub, p(0), lit(4095)), p(1)),
        ),
        r(
            "#117",
            "unsigned subtraction under a wider sum",
            vec![UInt(8), UInt(8), UInt(9)],
            bin(BinOp::Add, bin(BinOp::Sub, p(0), p(1)), p(2)),
        ),
        r(
            "#117",
            "unsigned subtraction in a widening cast",
            vec![UInt(8), UInt(8)],
            cast(bin(BinOp::Sub, p(0), p(1)), UInt(16)),
        ),
        r(
            "#117",
            "carry of an operand dropped by a bitwise operation, in a wider sum",
            vec![UInt(8), UInt(8), UInt(8)],
            bin(
                BinOp::Add,
                bin(BinOp::Or, bin(BinOp::Add, p(0), p(1)), p(2)),
                p(2),
            ),
        )
        // `((p0 + p1) | p2) + p2`, hepsi u8. §3.3: u8 + u8 → u9; ADR-0025:
        // toplamın aralığı [8, 9], u8 ile bit işleminde kesişim 8: `|`
        // u8'dir, taşma biti düşer. 200 + 100 = 300 → 8 bitte 44; 44 | 3 =
        // 47; u8 + u8 → u9, 47 + 3 = 50. Önceden `|` 9 bitte yapılıyordu:
        // (300 | 3) + 3 = 306.
        .pin(&[200, 100, 3], 50)
        .pin(&[255, 1, 0], 0),
        r(
            "#117",
            "right shift of a sum reads the carry",
            vec![UInt(8), UInt(8), UInt(3)],
            bin(BinOp::Shr, bin(BinOp::Add, p(0), p(1)), p(2)),
        ),
        r(
            "#117",
            "negation inside a shift",
            vec![SInt(20), UInt(2)],
            bin(BinOp::Shr, Expr::un(UnOp::Neg, p(0)), p(1)),
        )
        // `(-p0) >> p1`, p0 : i20, p1 : u2. §3.4: `-` i20'yi i21 yapar;
        // -(-524288) = 524288 = 2^19, i21'e sığar (en büyüğü 2^20 - 1).
        // §3.3: kaydırma sol işlenenin tipinde (i21); değer pozitif,
        // 524288 >> 1 = 262144. p1 = 0 iken kaydırma yok: -3. Önceden
        // `-s20` 20 bitte taşıyordu: -524288 >>> 1 = -262144.
        .pin(&[-524_288, 1], 262_144)
        .pin(&[3, 0], -3),
        r(
            "#117",
            "~ under a same-width cast",
            vec![Bits(10)],
            bin(
                BinOp::Add,
                cast(Expr::un(UnOp::BitNot, p(0)), UInt(10)),
                lit(0),
            ),
        )
        // `(~p0) as u10 + 0`, p0 : bits<10>. §3.4: `~` genişliği korur
        // (bits<10>); §3.6: bits<10> → u10 aynı genişlik; §3.3: 0 u10
        // olur, u10 + u10 → u11. ~0 = 1023, 1023 + 0 = 1023. Önceden `~` 11
        // bitte yapılıyordu: 2047.
        .pin(&[0], 1023)
        .pin(&[0x3FF], 0),
        // ── geçersiz SV ──
        r(
            "#118",
            "-(-x) is written as the SV decrement operator",
            vec![SInt(56)],
            Expr::un(UnOp::Neg, Expr::un(UnOp::Neg, p(0))),
        )
        // `-(-p0)`, p0 : i56. §3.4: her `-` bir bit ekler, i56 → i57 →
        // i58; -(-x) = x. En küçük değer -2^55: -(-2^55) = 2^55 i57'ye
        // sığar, -(2^55) = -2^55. Önceden SV `--(...)` (azaltma işleci),
        // Verilator derlemiyordu.
        .pin(&[-1], -1)
        .pin(&[-36_028_797_018_963_968], -36_028_797_018_963_968),
        r(
            "#119",
            "range of a range of a computed value",
            vec![Bits(70), UInt(6)],
            range(range(bin(BinOp::Shr, p(0), p(1)), 69, 0), 69, 0),
        ),
        r(
            "#119",
            "bit of a range of a cast",
            vec![UInt(34)],
            index(range(cast(p(0), Bits(34)), 28, 0), lit(27)),
        )
        // `(p0 as bits<34>)[28:0][27]`, p0 : u34. §3.6: u34 → bits<34>
        // aynı genişlik, bit örüntüsü aynı; §3.5: `[28:0]` bits<29>, alt 29
        // bit; `[27]` onun 27. biti, yani p0'ın 27. biti (bool). p0 = 2^27
        // → doğru; 27. bit dışında hepsi bir → yanlış. Önceden `29'(q)[27]`
        // geçersiz SV'ydi.
        .pin(&[134_217_728], 1)
        .pin(&[17_045_651_455], 0),
        r(
            "#120",
            "bit 0 of a one-bit value",
            vec![UInt(1)],
            index(p(0), lit(0)),
        )
        // `p0[0]`, p0 : u1. §3.5: sabit indeks 0 < 1 geçerli, sonuç bool:
        // p0'ın tek biti. Önceden `one[0]` skaler `logic`'ten seçimdi,
        // geçersiz SV.
        .pin(&[1], 1)
        .pin(&[0], 0),
        r(
            "#120",
            "range [0:0] of bits<1>",
            vec![Bits(1)],
            range(p(0), 0, 0),
        ),
        r(
            "#120",
            "bit 0 of a signed one-bit value is unsigned (part-select start)",
            vec![Bits(69), SInt(1)],
            Expr::Part(
                Box::new(p(0)),
                Box::new(cast(range(p(1), 0, 0), UInt(1))),
                68,
                true,
            ),
        )
        // `p0[(p1[0:0] as u1) +: 68]`, p0 : bits<69>, p1 : i1. §3.5:
        // `p1[0:0]` bits<1>, p1'in bit örüntüsü (-1 → 1); §3.6: bits<1> →
        // u1, başlangıç 1 (işaretsiz). ADR-0035: `[s +: 68]` s..s+67
        // bitleri, s = 1 sınır içinde (1 + 68 ≤ 69). p0 = 2^68 → bit 68
        // sonucun 67. biti: 2^67; p0 = 1 → 0. p1 = 0 → başlangıç 0, p0 = 1
        // → 1. Önceden başlangıç SV'de işaretli kalıyordu (-1).
        .pin(
            &[295_147_905_179_352_825_856, -1],
            147_573_952_589_676_412_928,
        )
        .pin(&[1, -1], 0)
        .pin(&[1, 0], 1),
        // ── Verilator WIDTH (ölümcül): indeks adres genişliğinde değil ──
        r(
            "#123",
            "variable bit index narrower than the address width",
            vec![UInt(15), UInt(3)],
            index(p(0), p(1)),
        )
        // `p0[p1]`, p0 : u15, p1 : u3. §3.5: değişken indeks, bool; u3'ün
        // en büyüğü 7 < 15, hep sınır içinde. p0 = 2^7: indeks 7 → doğru,
        // 6 → yanlış.
        .pin(&[128, 7], 1)
        .pin(&[128, 6], 0),
        r(
            "#123",
            "variable part-select start wider than the address width",
            vec![UInt(51), UInt(8)],
            Expr::Part(Box::new(p(0)), Box::new(p(1)), 35, true),
        )
        // `p0[p1 +: 35]`, p0 : u51, p1 : u8. ADR-0035: p1..p1+34 bitleri,
        // bits<35>; p1 ≤ 16 iken sınır içinde. p0 = 2^50 + 1: p1 = 16 →
        // 16..50 bitleri, bit 50 sonucun 34. biti: 2^34; p1 = 0 → 0..34
        // bitleri: 1.
        .pin(&[1_125_899_906_842_625, 16], 17_179_869_184)
        .pin(&[1_125_899_906_842_625, 0], 1),
        // ── Ad hijyeni: açılmış fn gövdesinin const'u (r biçimi) ──
        r(
            "#128",
            "constant index in an inlined function called in a loop whose variable has the constant's name",
            vec![UInt(8)],
            index(p(0), lit(1)),
        )
        // `p0[1]`, p0 : u8: bool, bit 1 (ADR-0035). r biçiminde `1` kök
        // `const t<id>r : u32 = 1` olur ve çağrı `for t<id>r in 2..3`
        // içindedir; gövde t<id>r'yi fn kapsamında, kökte çözer (ADR-0081
        // Karar 12.1, name-resolution.md §2): yine bit 1. p0 = 0b10 → 1;
        // p0 = 0b100 → 0 (#128'de döngü değişkeni seçilirdi: bit 2, 1).
        .pin(&[2], 1)
        .pin(&[4], 0),
        // ── Ayrıştırıcının ikamesi: generic parametreyi gölgeleyen `let` ──
        // İki örnek art arda: kimlikleri (listedeki sıra, 25 ve 26) birini
        // modül düzeyi `for` gövdesine, birini `comb`'a koyar
        // (`hygiene::module_level`).
        r(
            "#130",
            "argument through a body let of a module-level for that shadows a generic parameter",
            vec![UInt(8), UInt(8)],
            bin(BinOp::Xor, p(0), p(1)),
        )
        // `p0 ^ p1`, ikisi u8: u8 (type-inference §3.3, bit işlemi). r
        // biçiminde p0, çağıran `R<id>r<0, ..>`'nin `let s<id>r = p0`'ından
        // geçer; `let` generic `s<id>r`'yi gölgeler (name-resolution.md §2,
        // §6), argüman p0'dır: 15 ^ 240 = 255; 1 ^ 2 = 3. (#130'da argüman
        // generic'in değeri 0 olurdu: 240, 2.)
        .pin(&[15, 240], 255)
        .pin(&[1, 2], 3),
        r(
            "#130",
            "argument through a block let in comb that shadows a generic parameter",
            vec![UInt(8), UInt(8)],
            bin(BinOp::Xor, p(0), p(1)),
        )
        // Aynı ifade, çağrı `comb` içinde: blok `let s<id>r` generic'i
        // gölgeler. 85 ^ 170 = 255; 5 ^ 7 = 2 (#130'da 170, 7).
        .pin(&[85, 170], 255)
        .pin(&[5, 7], 2),
        // ── Literal aritmetiği tam değerle katlanır (#144) ──
        // Listenin sonunda: #130'un iki örneğinin kimlikleri (25, 26) kaymaz.
        r(
            "#144",
            "literal division compared with a narrow signal",
            vec![UInt(2)],
            bin(BinOp::Eq, p(0), bin(BinOp::Div, lit(7), lit(3))),
        )
        // `p0 == 7 / 3`, p0 : u2. type-inference §3.3: iki literalin
        // aritmetiği literaldir; const-eval §1, §4: değeri i128'de tam, 7 / 3
        // = 2 (sıfıra doğru). §4 ve ADR-0106 §1: literal karşı yanın tipine
        // (u2) uyarlanır, 2 sığar. p0 = 2'de doğru, 1'de yanlış. (#144'te SV
        // `p0 == 2'h3 / 2'd3`: sağ yan 1.)
        .pin(&[2], 1)
        .pin(&[1], 0),
        r(
            "#144",
            "literal remainder as the bound of an ordering comparison",
            vec![UInt(2)],
            bin(BinOp::Lt, p(0), bin(BinOp::Rem, lit(5), lit(3))),
        )
        // `p0 < 5 % 3`: 5 % 3 = 2 (const-eval §4 `checked_rem`), u2'ye
        // sığar. p0 = 1'de doğru, 2'de yanlış (#144'te sağ yan 1: 1 < 1
        // yanlış).
        .pin(&[1], 1)
        .pin(&[2], 0),
        r(
            "#144",
            "literal division as a bitwise operand",
            vec![UInt(2)],
            bin(BinOp::And, p(0), bin(BinOp::Div, lit(7), lit(3))),
        )
        // `p0 & (7 / 3)`: literal u2'ye uyarlanır (§3.3 bit işlemi), değeri
        // 2: 3 & 2 = 2; 1 & 2 = 0. (#144'te `p0 & 2'h3 / 2'd3` = p0 & 1.)
        .pin(&[3], 2)
        .pin(&[1], 0),
        r(
            "#144",
            "intermediate value of literal arithmetic wider than the context",
            vec![UInt(2)],
            bin(
                BinOp::Add,
                p(0),
                bin(BinOp::Div, bin(BinOp::Mul, lit(100), lit(3)), lit(150)),
            ),
        )
        // `p0 + 100 * 3 / 150`: ara değer 300 hiçbir dar tipe sığmaz ama
        // kesilmez (const-eval §1); 300 / 150 = 2, u2'ye sığar. Toplam u3
        // (§3.3: u2 + u2 → u3): 1 + 2 = 3, 3 + 2 = 5. (#144'te literaller u3
        // bağlamına kesiliyordu: 3'h4 * 3'd3 / 3'h6.)
        .pin(&[1], 3)
        .pin(&[3], 5),
        r(
            "#144",
            "signed literal division compared with a signed signal",
            vec![SInt(4)],
            bin(
                BinOp::Eq,
                p(0),
                bin(BinOp::Div, Expr::un(UnOp::Neg, lit(9)), lit(2)),
            ),
        )
        // `p0 == -9 / 2`, p0 : i4. -9 i4'e (-8..=7) sığmaz ama ara değerdir;
        // -9 / 2 = -4 (const-eval §4 `checked_div`, sıfıra doğru), i4'e sığar.
        // p0 = -4'te doğru, -5'te yanlış. (#144'te `4'sh7 / 4'sd2` = 3.)
        .pin(&[-4], 1)
        .pin(&[-5], 0),
        r(
            "#144",
            "literal arithmetic as an operand of a subtraction pushed into a wider target",
            vec![UInt(11)],
            bin(BinOp::Sub, bin(BinOp::Div, lit(34090), lit(40)), p(0)),
        ),
        // `34090 / 40 - p0`, p0 : u11. Literal aritmetiği literaldir (§3.3):
        // W biçiminde (daha geniş hedef) ADR-0041'in itmesi çıkarmayı hedef
        // genişlikte yapar, literal işlenen itmeyi engellemez (type-inference
        // §5: "literal olmayan operandları"). Düzeltmeden önce üretici yalnız
        // çıplak literali literal sayıyordu: `17'($unsigned(12'd852 -
        // 12'(p0)))`, doğal 12 bitte sarıp genişletiyordu. Değer işaretsiz
        // çıkarmanın sarmasına (A3) bağlı, elle sabitlenmez.
        // ── Açılmış fn'in tipsiz gövde `let`'i (#132) ──
        // İki örnek art arda (kimlikleri 33 ve 34): r biçiminde birinin
        // çağrısı modül düzeyi `for`'da (tel kipi), öbürününki `comb`'da
        // (ikame kipi, `hygiene::module_level`). C biçimi sabit yoldaki
        // `p0 + p1`'i çıkarır; r biçiminde o gövdenin `let s<id>r`'si olur.
        r(
            "#132",
            "untyped body let of an inlined function narrowed by a bitwise operation, in a wider sum (module level)",
            vec![UInt(8), UInt(8), UInt(8)],
            bin(
                BinOp::Add,
                bin(BinOp::Or, bin(BinOp::Add, p(0), p(1)), p(2)),
                p(2),
            ),
        )
        .extracting(&[0, 0])
        // `((p0 + p1) | p2) + p2`, üçü u8 (#132'nin örneği). type-inference
        // §3.3, ADR-0025: `p0 + p1` esnek u8..u9; `| p2` aralıkların
        // kesişiminde, 8 bitte, sonuç u8 (bit işleminde kesişimin üst ucu
        // sonucun doğal genişliğidir, A1'in iki okuması aynı); `+ p2` u8 + u8
        // → u9. 255, 255, 255: 510 → 8 bitte 254; 254 | 255 = 255; 255 + 255
        // = 510. 128, 128, 128: 256 → 0; 0 | 128 = 128; + 128 = 256.
        .pin(&[255, 255, 255], 510)
        .pin(&[128, 128, 128], 256),
        r(
            "#132",
            "untyped body let of an inlined function narrowed by a bitwise operation, in a wider sum (comb)",
            vec![UInt(8), UInt(8), UInt(8)],
            bin(
                BinOp::Add,
                bin(BinOp::Or, bin(BinOp::Add, p(0), p(1)), p(2)),
                p(2),
            ),
        )
        .extracting(&[0, 0])
        // Aynı ifade, çağrı `comb` içinde. Düzeltmeden önce ikame kipi
        // `let`'i doğal genişliğinde yazıyor, `|`'yu 9 bitte yapıyordu:
        // (510 | 255) + 255 = 766 → 9 bitte 254; (256 | 128) + 128 = 512 →
        // 0 (ve Verilator WIDTHEXPAND).
        .pin(&[255, 255, 255], 510)
        .pin(&[128, 128, 128], 256),
        // ── 2^127 ve üstündeki literaller (#207) ──
        // Elle değerler: literal 128 bite sığar (`IntLit { value: u128 }`,
        // ast-nodes.md). Soneksiz literalin dönüşümünü §3.6 saymaz (A14,
        // #122); düşünülen her okuma (dar hedefe `as`'in daraltması gibi
        // kesmek ya da sığmayanı E2010 saymak) sığan literalde literalin
        // kendi değerini verir, değer okumadan bağımsızdır. Pin girdileri
        // `i128`: 2^127 = i128::MIN'in, 2^128 - 1 = -1'in 128 bitlik
        // örüntüsüdür (koşucu porta maskeleyerek yazar). #207'de üretici üç
        // literali de 2^127 - 1 (`128'h7FFF…FFFF`) yazıyordu.
        r(
            "#207",
            "2^127 as bits<128> compared with a 128-bit input",
            vec![Bits(128)],
            bin(
                BinOp::Eq,
                p(0),
                cast(wide(1u128 << 127, LitFmt::Dec), Bits(128)),
            ),
        )
        // p0 = 2^127: eşit (1); p0 = 2^127 - 1: eşit değil (0). #207'de tersi.
        .pin(&[i128::MIN], 1)
        .pin(&[i128::MAX], 0),
        r(
            "#207",
            "2^127 + 1 as bits<128> in an inequality",
            vec![Bits(128)],
            bin(
                BinOp::Ne,
                p(0),
                cast(wide((1u128 << 127) + 1, LitFmt::Hex), Bits(128)),
            ),
        )
        // p0 = 2^127 + 1: eşit, `!=` 0; p0 = 2^127 - 1: 1.
        .pin(&[i128::MIN + 1], 0)
        .pin(&[i128::MAX], 1),
        r(
            "#207",
            "2^128 - 1 as bits<128> as a mask, upper half",
            vec![Bits(128)],
            range(
                bin(
                    BinOp::And,
                    p(0),
                    cast(wide(u128::MAX, LitFmt::Hex), Bits(128)),
                ),
                127,
                64,
            ),
        )
        // p0 = 2^128 - 1: maske bütün bitleri geçirir, üst yarı 2^64 - 1;
        // p0 = 2^127: üst yarı 2^63. #207'de maske 2^127 - 1: 2^63 - 1 ve 0.
        .pin(&[-1], 0xFFFF_FFFF_FFFF_FFFF)
        .pin(&[i128::MIN], 0x8000_0000_0000_0000),
        // ── İşaretli `>>`, genişlik kadar ya da fazla sabit miktar ──
        // Verilator 5.050–5.052, sabit K ≥ C++ kelime genişliği (63 bit
        // için 64) ve genişlik kelimenin katı değilken negatif değeri 0'a
        // kaydırıyordu; üretici `a >>> 64` yazıyordu. Düzeltmeyle
        // `a >>> 62` (ADR-0120).
        r(
            "#302",
            "signed i63 shifted right by 64",
            vec![SInt(63)],
            bin(BinOp::Shr, p(0), lit(64)),
        )
        // `p0 >> 64`, p0 : i63. ADR-0036 §1: işaretli `>>` aritmetiktir
        // (`>>>`); ADR-0120: K ≥ w'de bütün bitler boşalır ve işaret
        // bitiyle dolar (IEEE 1800-2017 §11.4.10; const-eval.md'nin i128
        // `>>`'i aynı değeri verir). Sonuç i63 (type-inference §3.3, sol
        // operandın tipi). -1 ve en küçük değer -2^62 negatif: 63 bitin
        // hepsi 1, yani -1. 2^62 - 1 negatif değil: 0. #302'de Verilator
        // 5.052 negatif değerlere 0 veriyordu.
        .pin(&[-1], -1)
        .pin(&[-(1 << 62)], -1)
        .pin(&[(1 << 62) - 1], 0),
        // ── Aynı genişlik ve işaretli `as` zinciri, daha geniş bağlamda ──
        // Büyük koşunun (run 44075586023) en küçük beş örneği ve #303
        // taramasının işaretli sınıfı. Değer genişlikten bağımsızdır;
        // bulgu w biçiminde (işaretlide a biçiminde de) Verilator'un
        // WIDTHEXPAND'idir, varsayılan olarak ölümcül: üretici zincirin
        // bileşik işlenenini `W'(…)` içinde sınırsız basıyordu ve SV onu
        // hedef genişlikte hesaplıyordu.
        r(
            "#303",
            "masked u43 through as bits<43> as u43",
            vec![UInt(43)],
            cast(
                cast(
                    bin(
                        BinOp::And,
                        bin(BinOp::Or, p(0), hex(0x361_2E6A_3554)),
                        hex(0x4CB_BBD4_0467),
                    ),
                    Bits(43),
                ),
                UInt(43),
            ),
        )
        // `((p0 | K1) & K2) as bits<43> as u43`, p0 : u43. type-inference
        // §3.6: iki dönüşüm aynı 43 biti yeniden yorumlar; §3.3 bit
        // işlemleri genişlemez. p0'ın 43 biti 1: p0 | K1 hepsi 1, & K2 =
        // K2. p0 = 0: K1 & K2, onaltılık basamak basamak (3&4, 6&C, 1&B,
        // 2&B, E&B, 6&D, A&4, 3&0, 5&4, 5&6, 4&7) = 0x412A400444. p0 =
        // 2^42: p0 | K1 = 0x7612E6A3554, & K2'nin en üst basamağı 7&4 = 4.
        .pin(&[0x7FF_FFFF_FFFF], 0x4CB_BBD4_0467)
        .pin(&[0], 0x41_2A40_0444)
        .pin(&[1 << 42], 0x441_2A40_0444),
        r(
            "#303",
            "u1 or-and through as bits<1> as u1",
            vec![UInt(1), UInt(1), UInt(1)],
            cast(
                cast(
                    bin(BinOp::Or, p(0), bin(BinOp::And, p(1), p(2))),
                    Bits(1),
                ),
                UInt(1),
            ),
        )
        // p0 | (p1 & p2), 1 bit: 0 | (1 & 0) = 0; 0 | (1 & 1) = 1.
        .pin(&[0, 1, 0], 0)
        .pin(&[0, 1, 1], 1),
        r(
            "#303",
            "u7 or-and through as bits<7> as u7",
            vec![UInt(7), UInt(7)],
            cast(
                cast(
                    bin(BinOp::And, bin(BinOp::Or, p(1), lit(65)), p(0)),
                    Bits(7),
                ),
                UInt(7),
            ),
        ),
        r(
            "#303",
            "u53 quotient masked through as bits<53> as u53",
            vec![UInt(53)],
            cast(
                cast(
                    bin(BinOp::And, bin(BinOp::Div, p(0), p(0)), lit(3)),
                    Bits(53),
                ),
                UInt(53),
            ),
        ),
        r(
            "#303",
            "u18 xor-and through as bits<18> as u18",
            vec![UInt(18)],
            cast(
                cast(
                    bin(BinOp::Xor, p(0), bin(BinOp::And, lit(27184), p(0))),
                    Bits(18),
                ),
                UInt(18),
            ),
        ),
        r(
            "#303",
            "i8 xor-and through as i8, widened to i11",
            vec![SInt(8), SInt(8)],
            cast(
                cast(
                    bin(BinOp::Xor, p(0), bin(BinOp::And, hex(0x35), p(1))),
                    SInt(8),
                ),
                SInt(11),
            ),
        )
        // `(p0 ^ 0x35 & p1) as i8 as i11`, p0, p1 : i8. §3.3: `&` `^`'den
        // sıkı bağlar, i8'de kalır; `as i8` aynı değer, `as i11` işaretle
        // genişletir (sv-mapping §6). p0 = -128, p1 = 127: 0x35 & 0x7F =
        // 0x35, 0x80 ^ 0x35 = 0xB5 = -75. p0 = 53, p1 = 0: 53.
        .pin(&[-128, 127], -75)
        .pin(&[53, 0], 53),
        // ── Trit çarpımının ve `-t`'nin genişliği (#463) ──
        // SV üreticisinin doğal genişlik aralığı Trit'i iki bitlik tamsayı
        // sayıyordu: tipsiz `let`'in teli kısa kalıyor, `-(t * x)`
        // genişlemiyordu. Genişlik artık tip denetiminden (ADR-0145).
        r(
            "#463",
            "Trit product of i14 kept in an untyped let",
            vec![Trit, SInt(14), Trit],
            bin(BinOp::Mul, bin(BinOp::Mul, p(0), p(1)), p(2)),
        )
        // `p0 * p1 * p2`, p0, p2 : Trit, p1 : i14. type-inference §3.3:
        // `Trit * iN` iN'dir (ternary MAC: +1 → x, -1 → -x, 0 → 0), sonra
        // `iN * Trit` yine i14; tipsiz `let` i14 tutar. p0 = p2 = +1, p1 =
        // -8192 (örüntü 0x2000; real-bug dosyasının 8192'si, çıkış portu
        // örüntüyü okur): değer -8192. Düzeltmeden önce tel 4 bitti, alt
        // dört bit 0. p0 = -1, p1 = 4096: -4096 (örüntü 0x3000, alt dört
        // bit yine 0). p0 = 0: 0.
        .pin(&[1, -8192, 1], -8192)
        .pin(&[-1, 4096, 1], -4096)
        .pin(&[0, -8192, 1], 0),
        r(
            "#463",
            "minus of a Trit product of i17, bits 17..1",
            vec![Trit, SInt(17)],
            range(Expr::un(UnOp::Neg, bin(BinOp::Mul, p(0), p(1))), 17, 1),
        )
        // `(-(p0 * p1))[17:1]`, p0 : Trit, p1 : i17. §3.3: `p0 * p1` i17;
        // §3.4: `-z` (z : i17) i18; §3.5: `[17:1]` i18 değerinin 17..1
        // bitleri, bits<17>. p0 = +1, p1 = 1: -1 i18'de 0x3FFFF, bitleri
        // 17..1 0x1FFFF = 131071. Düzeltmeden önce eksi 17 bitte alınıyordu:
        // 0x1FFFF'in 17..1 bitleri 0x0FFFF = 65535. p0 = +1, p1 = -65536
        // (i17'nin en küçüğü): -(-65536) = 65536 = 2^16 i18'e sığar,
        // bitleri 17..1 2^15 = 32768. p0 = 0: 0.
        .pin(&[1, 1], 131_071)
        .pin(&[1, -65_536], 32_768)
        .pin(&[0, 1], 0),
        // ── A15: Trit çarpımı bir işlemin işleneniyken iN'de sarar (#463) ──
        // ADR-0145 Karar 8: `t * x` (t : Trit, x : iN) iN'dir; bir işlemin
        // işleneniyken (as, `+`, `-`, bit işlemi, karşılaştırma, seçim) iN
        // içinde ikiye tümleyenle sarar, t = -1, x = iN::MIN → iN::MIN. En
        // üstte geniş hedefe yazılan çarpım ADR-0041 ile hedefe itilir
        // (ADR-0062 Karar 2). Düzeltmeden önce üretici çarpımı iki durumda
        // işlemin bağlamında basıyordu, seçicinin -(x)'i orada +2^(N-1)
        // verir: iki yanı aynı genişlikte olan i2 çarpımı (main'de de) ve
        // itilen aritmetiğin işleneni olan çarpım (bu PR'ın ilk hâlinde:
        // tip denetimi itilen işlenene hedef tipi kaydeder, ADR-0041).
        // Örnekler fark testinin #466'daki büyük koşusunun (45989294363)
        // bulgularının en küçükleri; ilk iki örnek sınırın iki yanı.
        r(
            "#463",
            "Trit product of i8: natural width, and at the top of a wider target",
            vec![Trit, SInt(8)],
            bin(BinOp::Mul, p(0), p(1)),
        )
        // Sınırın en üstteki yanı. `p0 * p1` i8; p0 = -1, p1 = -128: doğal
        // tipte (i8) çarpım sarar, -128. i12 hedefte en üstteki çarpım
        // hedefe itilir ve 12 bitte yapılır: +128 = 0x080. p0 = +1: -128,
        // i12'de 0xF80.
        .pin(&[-1, -128], -128)
        .pin_wide(SInt(12), &[-1, -128], 128)
        .pin_wide(SInt(12), &[1, -128], -128),
        r(
            "#463",
            "Trit product of i8 cast to i12",
            vec![Trit, SInt(8)],
            cast(bin(BinOp::Mul, p(0), p(1)), SInt(12)),
        )
        // Sınırın iç içe yanı. `(p0 * p1) as i12`: çarpım dönüşümün
        // işlenenidir, i8'de yapılır; aynı işaretli genişletme işaretle
        // genişletir (§3.6). p0 = -1, p1 = -128: -128, i12'de 0xF80 (main'de
        // de doğruydu: iki yanı farklı genişlikteki çarpım yalıtılıyordu).
        // p0 = -1, p1 = 5: -5. p0 = 0: 0.
        .pin(&[-1, -128], -128)
        .pin(&[-1, 5], -5)
        .pin(&[0, -128], 0),
        r(
            "#463",
            "Trit product of i2 cast to i12",
            vec![Trit, SInt(2)],
            cast(bin(BinOp::Mul, p(0), p(1)), SInt(12)),
        )
        // `(p0 * p1) as i12`, p1 : i2. p0 = -1, p1 = -2: +2 i2'ye sığmaz,
        // çarpım -2'ye sarar; i12'de 0xFFE. Düzeltmeden önce (main'de de)
        // çarpım 12 bitte yapılıyordu: +2. p0 = +1: -2.
        .pin(&[-1, -2], -2)
        .pin(&[1, -2], -2),
        r(
            "#463",
            "minus Trit times i13, operand of +",
            vec![Trit, SInt(13), SInt(13)],
            bin(
                BinOp::Add,
                bin(BinOp::Mul, Expr::un(UnOp::Neg, p(0)), p(1)),
                p(2),
            ),
        )
        // `-p0 * p1 + p2`: `-p0` Trit (§3.4), `-p0 * p1` i13, toplam i14.
        // p0 = +1 (etkin Trit -1), p1 = -4096 = i13::MIN: çarpım -4096, + 0
        // = -4096 (i14 örüntüsü 0x3000; 14 bitte 0x1000 olurdu). p2 =
        // 4095: -1. p0 = 0: p2, 7.
        .pin(&[1, -4096, 0], -4096)
        .pin(&[1, -4096, 4095], -1)
        .pin(&[0, -4096, 7], 7),
        r(
            "#463",
            "Trit times i33, operand of -",
            vec![Trit, SInt(33), SInt(33)],
            bin(BinOp::Sub, bin(BinOp::Mul, p(0), p(1)), p(2)),
        )
        // `p0 * p1 - p2`, i34. p0 = -1, p1 = -2^32: çarpım -2^32; - 0 =
        // -2^32, - 1 = -2^32 - 1. p1 = 5: -5.
        .pin(&[-1, -(1 << 32), 0], -(1 << 32))
        .pin(&[-1, -(1 << 32), 1], -(1 << 32) - 1)
        .pin(&[-1, 5, 0], -5),
        r(
            "#463",
            "i37 times minus a Trit product, operand of +",
            vec![SInt(37), Trit, Trit, SInt(37)],
            bin(
                BinOp::Add,
                bin(
                    BinOp::Mul,
                    p(0),
                    Expr::un(UnOp::Neg, bin(BinOp::Mul, p(1), p(2))),
                ),
                p(3),
            ),
        )
        // `p0 * -(p1 * p2) + p3`, i38: `p1 * p2` Trit, `-` Trit, çarpım
        // i37. p1 = p2 = +1: etkin Trit -1; p0 = -2^36: -2^36. p0 = 5: -5.
        // p1 = 0: p3, 3.
        .pin(&[-(1 << 36), 1, 1, 0], -(1 << 36))
        .pin(&[5, 1, 1, 0], -5)
        .pin(&[-(1 << 36), 0, 1, 3], 3),
        r(
            "#463",
            "i53 times a literal times a Trit product, operand of +",
            vec![SInt(53), Trit, Trit, SInt(53)],
            bin(
                BinOp::Add,
                bin(
                    BinOp::Mul,
                    p(0),
                    bin(
                        BinOp::Mul,
                        lit(1),
                        bin(
                            BinOp::Mul,
                            Expr::un(UnOp::Neg, p(1)),
                            Expr::un(UnOp::Neg, p(2)),
                        ),
                    ),
                ),
                p(3),
            ),
        )
        // `p0 * (1 * (-p1 * -p2)) + p3`, i54: literal Trit'e uyarlanır
        // (§4), `1 * (...)` Trit; çarpım i53. p1 = +1, p2 = -1: (-1)(+1) =
        // -1; p0 = -2^52: -2^52. p0 = 7: -7.
        .pin(&[-(1 << 52), 1, -1, 0], -(1 << 52))
        .pin(&[7, 1, -1, 0], -7),
        r(
            "#463",
            "Trit times i2 or 1, cast to i55, bits 41..7 as u35",
            vec![Trit, SInt(2)],
            cast(
                range(
                    cast(
                        bin(BinOp::Or, bin(BinOp::Mul, p(0), p(1)), lit(1)),
                        SInt(55),
                    ),
                    41,
                    7,
                ),
                UInt(35),
            ),
        )
        // `((p0 * p1 | 1) as i55)[41:7] as u35`. p0 = -1, p1 = -2: çarpım
        // i2'de -2 (0b10), `| 1` -1 (0b11); i55'te bütün bitler 1, bitleri
        // 41..7 35 tane 1: 0x7_FFFF_FFFF. 55 bitte çarpım +2, `| 1` 3
        // olurdu: 0. p0 = +1, p1 = 0: 1, bitleri 41..7 0.
        .pin(&[-1, -2], 0x7_FFFF_FFFF)
        .pin(&[1, 0], 0),
        r(
            "#463",
            "i2 minus a Trit product times i2",
            vec![SInt(2), Trit, Trit, SInt(2)],
            bin(
                BinOp::Sub,
                p(0),
                bin(BinOp::Mul, bin(BinOp::Mul, p(1), p(2)), p(3)),
            ),
        )
        // `p0 - (p1 * p2) * p3`, i3. p1 = +1, p2 = -1: etkin Trit -1; p3 =
        // -2: çarpım i2'de -2; 0 - (-2) = 2 (3 bitte -2 olurdu). p0 = -2,
        // p3 = 1: -2 - (-1) = -1.
        .pin(&[0, 1, -1, -2], 2)
        .pin(&[-2, 1, -1, 1], -1),
        r(
            "#463",
            "i2 plus i2 times a Trit times a literal",
            vec![SInt(2), SInt(2), Trit],
            bin(
                BinOp::Add,
                p(0),
                bin(BinOp::Mul, p(1), bin(BinOp::Mul, p(2), lit(1))),
            ),
        )
        // `p0 + p1 * (p2 * 1)`, i3. p2 = -1, p1 = -2: çarpım i2'de -2; 0 +
        // (-2) = -2 (3 bitte +2 olurdu). p0 = 1: -1. p1 = 1, p0 = -2: -3.
        .pin(&[0, -2, -1], -2)
        .pin(&[1, -2, -1], -1)
        .pin(&[-2, 1, -1], -3),
        r(
            "#463",
            "i2 times a Trit, bitwise and, at a wider target",
            vec![SInt(2), Trit],
            bin(BinOp::And, bin(BinOp::Mul, p(0), p(1)), lit(-1)),
        )
        // `p0 * p1 & -1`, i2: bit işlemi itilmez, çarpım işlemin
        // işlenenidir. p0 = -2, p1 = -1: -2 & -1 = -2; i12 hedefte işaretle
        // genişler, 0xFFE (12 bitte +2 olurdu). p0 = 1: -1, 0xFFF.
        .pin(&[-2, -1], -2)
        .pin_wide(SInt(12), &[-2, -1], -2)
        .pin_wide(SInt(12), &[1, -1], -1),
        // ── Generic `const S : Trit` (#468, #471) ──
        // Ayrıştırıcı parametreyi literale çevirir (ADR-0041); tip denetimi
        // S'nin Trit olduğunu görmüyordu ve `S * x` tamsayı çarpımı
        // kuralıyla tipleniyordu: A15 köşesinde değer spec'ten ayrılıyordu.
        // Bakımcının kararı (#468): S aynı yerdeki bir Trit sinyalinin
        // tipini ve değerini alır. Bu örneklerde p0'ı t biçimi `S` yapar
        // (`T<id>t<const S : Trit>`, M<1>, M<0>, M<-1>; #471 ile `-1`
        // yazılabilir); pinler a–e ve t biçimlerinde sınanır.
        r(
            "#468",
            "minus a generic Trit times i8, cast to i12",
            vec![Trit, SInt(8)],
            cast(bin(BinOp::Mul, Expr::un(UnOp::Neg, p(0)), p(1)), SInt(12)),
        )
        // `(-p0 * p1) as i12` (t biçiminde `(-S * p1) as i12`). §3.4: `-S`
        // Trit; §3.3: Trit × i8 i8; ADR-0145 Karar 8: `as`'ın işleneni olan
        // çarpım i8'de sarar. p0 = +1 (M<1>), p1 = -128: -S = -1, -(-128) =
        // +128 i8'e sığmaz, -128; i12'de -128. Tamsayı kuralı +128 veriyordu
        // (#468'in ölçümü). p0 = -1 (M<-1>): -S = +1, -128. p1 = 5: -5 ve 5.
        .pin(&[1, -128], -128)
        .pin(&[-1, -128], -128)
        .pin(&[1, 5], -5)
        .pin(&[-1, 5], 5),
        r(
            "#468",
            "a generic Trit times i2, cast to i12",
            vec![Trit, SInt(2)],
            cast(bin(BinOp::Mul, p(0), p(1)), SInt(12)),
        )
        // `(p0 * p1) as i12`, p1 : i2. p0 = -1 (M<-1>), p1 = -2: +2 i2'ye
        // sığmaz, -2; i12'de -2. Tamsayı kuralı +2 veriyordu. p0 = +1
        // (M<1>): -2. p0 = -1, p1 = 1: -1.
        .pin(&[-1, -2], -2)
        .pin(&[1, -2], -2)
        .pin(&[-1, 1], -1),
        r(
            "#468",
            "minus a generic Trit times i8, operand of +",
            vec![Trit, SInt(8), SInt(8)],
            bin(
                BinOp::Add,
                bin(BinOp::Mul, Expr::un(UnOp::Neg, p(0)), p(1)),
                p(2),
            ),
        )
        // `-p0 * p1 + p2`, i9: `+`'nın işleneni olan çarpım i8'de sarar.
        // p0 = +1 (M<1>), p1 = -128, p2 = -128: -128 + (-128) = -256
        // (tamsayı kuralıyla 128 - 128 = 0). p0 = -1 (M<-1>), p2 = 0: -128.
        // p0 = 0 (M<0>): p2, 7.
        .pin(&[1, -128, -128], -256)
        .pin(&[-1, -128, 0], -128)
        .pin(&[0, -128, 7], 7),
        // ── Generic Trit sabitiyle kurulan literal ağacı (#626) ──
        // Üretici `S + (-1)`'i bağlamın genişliğinde bir literale katlıyordu
        // (`4'sd0`); yanındaki `|` i3 yerine 4 bitte yapılıyor, `p + 1`
        // sarmıyordu. Gece fark testinin (#625, tohum 2026120700) en küçük
        // biçimi; p0'ı t biçimi `S` yapar.
        r(
            "#626",
            "literal minus a generic Trit plus a literal, or i3 plus one",
            vec![Trit, SInt(3)],
            bin(
                BinOp::Sub,
                lit(3),
                bin(
                    BinOp::Or,
                    bin(BinOp::Add, p(0), lit(-1)),
                    bin(BinOp::Add, p(1), lit(1)),
                ),
            ),
        )
        // `3 - (p0 + (-1) | p1 + 1)`, i4. §3.3: Trit + literal i3; `p1 + 1`
        // i3..i4 (ADR-0025); `|` ortak genişlikte, i3: p1 = 3 için `p1 + 1`
        // = 4, i3'te -4 (0b100). p0 = +1 (M<1>): 0 | -4 = -4, 3 - (-4) = 7
        // (4 bitte 0 | 4 = 4, 3 - 4 = -1 veriyordu). p0 = 0: -1 | -4 = -1,
        // 4. p0 = -1: -2 (0b110) | -4 = -2, 5. p1 = 0, p0 = +1: 0 | 1 = 1, 2.
        .pin(&[1, 3], 7)
        .pin(&[0, 3], 4)
        .pin(&[-1, 3], 5)
        .pin(&[1, 0], 2),
        // ── Daraltan dönüşümün yanındaki `~` dar bağlamda (#627) ──
        // Üretici `~`'yi işleneninin doğal genişliğinde kesiyordu
        // (`11'(22'(~(...)))`): geniş dönüşüm `>>` ve `%`'nin dar işlenenini
        // geniş bağlama sokuyor, Verilator WIDTHEXPAND ile duruyordu. Değer
        // doğruydu. Gece fark testinin iki en küçük biçimi.
        r(
            "#627",
            "bit not over a product with a part-select of an expression, under &",
            vec![UInt(11), Bits(23), Bits(23), UInt(11), UInt(7)],
            bin(
                BinOp::And,
                p(0),
                Expr::un(
                    UnOp::BitNot,
                    bin(
                        BinOp::Mul,
                        cast(range(bin(BinOp::Or, p(1), p(2)), 16, 6), UInt(11)),
                        bin(BinOp::Shr, p(3), p(4)),
                    ),
                ),
            ),
        )
        // `p0 & ~((p1 | p2)[16:6] as u11 * (p3 >> p4))`, u11. §3.3: u11 * u11
        // u22, `>>` sol işlenenin tipinde; §3.4: `~` işleneninin tipinde; `&`
        // ortak genişlikte, u11. (192 | 0)[16:6] = 3, 2047 >> 1 = 1023; 3069
        // = 0xBFD, alt 11 biti 1021, tersi 1026. p4 = 11: 0, tersi 2047.
        .pin(&[2047, 192, 0, 2047, 1], 1026)
        .pin(&[2047, 192, 0, 2047, 11], 2047),
        r(
            "#627",
            "bit not over a remainder plus a chain of casts, under &",
            vec![UInt(12), SInt(3), UInt(12)],
            bin(
                BinOp::And,
                Expr::un(
                    UnOp::BitNot,
                    bin(
                        BinOp::Add,
                        bin(BinOp::Rem, p(0), lit(3)),
                        cast(cast(p(1), SInt(22)), UInt(12)),
                    ),
                ),
                p(2),
            ),
        )
        // `~(p0 % 3 + p1 as i22 as u12) & p2`, u12. 101 % 3 = 2; -1 i22'de
        // -1, u12'de 4095; toplam 4097, alt 12 biti 1, tersi 4094. 7 % 3 = 1,
        // 1 + 3 = 4, tersi 4091, & 255 = 251.
        .pin(&[101, -1, 4095], 4094)
        .pin(&[7, 3, 255], 251),
        // ── #789, #792, #798: literal ağacı ve bölmenin genişliği ──
        // `y : u16 = a - (1 | 2)`: ağaç literaldir, çıkarma hedefin 16
        // bitinde yapılır (ADR-0041, ADR-0197 Karar 1). 0 - 3 mod 2^16 =
        // 65533; 200 - 3 = 197.
        r(
            "#789",
            "a difference with a bitwise literal tree keeps the width of its target",
            vec![UInt(8)],
            bin(BinOp::Sub, p(0), bin(BinOp::Or, lit(1), lit(2))),
        )
        .pin_wide(UInt(16), &[0], 65533)
        .pin_wide(UInt(16), &[200], 197),
        // `((a + b) / 3) as u7`: toplam 9 bitte 300, bölüm 100 (ADR-0025).
        // `/ 16`: 300 / 16 = 18, u4'te 18 - 16 = 2.
        r(
            "#792",
            "a narrowing cast does not cut the sum that a division reads",
            vec![UInt(8), UInt(8)],
            cast(
                bin(BinOp::Div, bin(BinOp::Add, p(0), p(1)), lit(3)),
                UInt(7),
            ),
        )
        .pin(&[200, 100], 100)
        .pin(&[3, 6], 3),
        r(
            "#792",
            "the quotient itself is narrowed",
            vec![UInt(8), UInt(8)],
            cast(
                bin(BinOp::Div, bin(BinOp::Add, p(0), p(1)), lit(16)),
                UInt(4),
            ),
        )
        .pin(&[200, 100], 2),
        // `a | ~1`: u8'dir, `~1` = 255 - 1 = 254; 16 bitlik hedefe değeri
        // genişler (ADR-0197 Karar 2 ve 4). 0 | 254 = 254; 1 | 254 = 255.
        r(
            "#798",
            "~ of a literal beside | has the width of the other operand",
            vec![UInt(8)],
            bin(BinOp::Or, p(0), Expr::un(UnOp::BitNot, lit(1))),
        )
        .pin_wide(UInt(16), &[0], 254)
        .pin_wide(UInt(16), &[1], 255),
        // `(a + ~1) as u16`: `~1` u8'de 254; 0 + 254 = 254, 2 + 254 = 256.
        r(
            "#798",
            "~ of a literal in a sum under a widening cast",
            vec![UInt(8)],
            cast(
                bin(BinOp::Add, p(0), Expr::un(UnOp::BitNot, lit(1))),
                UInt(16),
            ),
        )
        .pin(&[0], 254)
        .pin(&[2], 256),
        // `(a + ~1) >> 1`: 9 bitlik toplam; (0 + 254) / 2 = 127,
        // (255 + 254) / 2 = 254 (tam bölüm 254,5).
        r(
            "#798",
            "~ of a literal in a shifted sum",
            vec![UInt(8)],
            cast(
                bin(
                    BinOp::Shr,
                    bin(BinOp::Add, p(0), Expr::un(UnOp::BitNot, lit(1))),
                    lit(1),
                ),
                UInt(16),
            ),
        )
        .pin(&[0], 127)
        .pin(&[255], 254),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use crate::value::mask;

    fn raw(v: i128, w: u32) -> u128 {
        (v as u128) & mask(w)
    }

    /// Elle hesaplanan değer modelinkiyle aynı: ikisinden biri yanlışsa
    /// burada görünür (koşucu Verilator'u ikisine de ayrı ayrı karşılaştırır).
    #[test]
    fn pins_agree_with_the_model() {
        for r in all() {
            let m = Model { ports: &r.ports };
            let nat = m
                .synth(&r.expr)
                .expect("geçerli")
                .ty
                .natural()
                .expect("doğal tip");
            for pin in &r.pins {
                let inp: Vec<u128> = pin
                    .inputs
                    .iter()
                    .zip(&r.ports)
                    .map(|(v, t)| {
                        let w = t.width();
                        let (lo, hi) = if t.signed() {
                            (-(1i128 << (w - 1)), (1i128 << (w - 1)) - 1)
                        } else if w >= 128 {
                            // 128 bitlik işaretsiz değer i128'e sığmaz: girdi
                            // örüntünün i128 okumasıdır (#207).
                            (i128::MIN, i128::MAX)
                        } else {
                            (0, (1i128 << w) - 1)
                        };
                        assert!(
                            (lo..=hi).contains(v),
                            "{}: giriş {v} {t:?} tipine sığmaz",
                            r.what
                        );
                        raw(*v, w)
                    })
                    .collect();
                let out = if pin.wide {
                    r.wide.expect("geniş hedef")
                } else {
                    nat
                };
                assert_eq!(
                    m.eval_check(&r.expr, out, &inp),
                    Some(raw(pin.want, out.width())),
                    "{} {}: {:?}",
                    r.issue,
                    r.what,
                    pin.inputs
                );
            }
        }
    }

    /// Her issue'nun en az bir örneği elle hesaplanmış değer taşır.
    #[test]
    fn every_issue_has_a_hand_computed_value() {
        let regs = all();
        let issues: std::collections::BTreeSet<&str> = regs.iter().map(|r| r.issue).collect();
        for i in issues {
            assert!(
                regs.iter().any(|r| r.issue == i && !r.pins.is_empty()),
                "{i}: elle hesaplanmış değer yok"
            );
        }
    }

    /// #132'nin iki örneği r biçiminde biri tel, biri ikame kipindedir:
    /// kimlikleri (listedeki sıra) farklı tekliktedir.
    #[test]
    fn issue_132_examples_cover_both_inlining_modes() {
        let ids: Vec<usize> = all()
            .iter()
            .enumerate()
            .filter(|(_, r)| r.issue == "#132")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(ids.len(), 2, "{ids:?}");
        assert_ne!(
            crate::hygiene::module_level(ids[0]),
            crate::hygiene::module_level(ids[1]),
            "{ids:?}"
        );
    }

    /// #132'nin örneklerinde gövdenin `let`'i tohumdan bağımsız olarak
    /// `p0 + p1`'dir (sabit çıkarma yolu); rastgele seçim `| p2`'yi de
    /// seçebilirdi, o zaman hata görünmezdi.
    #[test]
    fn issue_132_examples_put_the_sum_in_the_body_let_for_every_seed() {
        for seed in [1, 20_261_104, 20_261_106] {
            for (i, r) in all().iter().enumerate().filter(|(_, r)| r.issue == "#132") {
                let mut rng = crate::rng::Rng::new(seed);
                let c = crate::harness::Case::new_extracting(
                    i,
                    r.expr.clone(),
                    &r.ports,
                    &mut rng,
                    r.extract.as_deref(),
                );
                let h = c.hygiene.as_ref().expect("r biçimi");
                assert!(
                    matches!(&h.body_let, Some(Expr::Bin(BinOp::Add, a, b))
                        if matches!(**a, Expr::Port(0)) && matches!(**b, Expr::Port(1))),
                    "tohum {seed}, {}: {:?}",
                    r.what,
                    h.body_let
                );
            }
        }
    }

    #[test]
    fn every_regression_is_valid_in_the_model() {
        for r in all() {
            let m = Model { ports: &r.ports };
            assert!(
                m.synth(&r.expr).is_ok(),
                "{}: {:?}",
                r.what,
                m.synth(&r.expr)
            );
        }
    }
}
