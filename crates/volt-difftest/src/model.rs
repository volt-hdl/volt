//! Referans model: Volt ifade anlamı, doğrudan spesifikasyondan.
//!
//! Kaynaklar: `docs/spec/type-inference.md` §3 (sentez), §4 (literal),
//! §5 (atanabilirlik), `docs/spec/operator-precedence.md`,
//! `docs/spec/sv-mapping.md` §6, ADR-0025 (esnek genişlik aralığı),
//! ADR-0035 (değişken indeks, `+:`/`-:`), ADR-0036 (işaretli kaydırma,
//! dönüşüm), ADR-0041 (check kipinde aynı işaretli genişleme ve itme),
//! ADR-0106 (karşılaştırma genişliği, bileşik değerden seçim), ADR-0197
//! (literal ağacı: `& | ^` ve `~`, kesin değer, bağlam),
//! `docs/spec/const-eval.md` §1, §4 (literal aritmetiği: `i128` tam değer,
//! taşma E2022, sıfıra bölme E2023; sığma E2010, #144). `Trit` (#458):
//! type-inference.md §3.3 (`Trit * Trit → Trit`, `Trit ± Trit → i3`,
//! `Trit * iN → iN`), §3.4 (`-t` Trit), §3.6 (`Trit as iN`, N >= 2; her
//! tipten Trit'e E2009), §4 (Trit literali {-1, 0, +1}, dışı E2011),
//! ADR-0003, ADR-0062 Karar 1–2 (kod +1 = `01`, 0 = `00`, -1 = `11`; geniş
//! hedefte çarpım hedef genişliğinde), ADR-0142 (`~`, `& | ^`, `<< >>`,
//! bit seçme Trit'te E2003).
//!
//! Derleyicinin hiçbir parçası kullanılmaz (sabit katlayıcı, tip
//! denetleyicisi, emitter): bu crate'in bağımlılığı yoktur.
//!
//! **Anlam.** Her alt ifadenin bağlamdan bağımsız bir değeri vardır: doğal
//! genişliğinde (aralığın üst ucu) bit örüntüsü. Volt'ta genişliği
//! işlenenler belirler, içinde bulunulan ifade değil. İkili işlem
//! işlenenlerini sonucun doğal genişliğine dönüştürür (geniş olan kesilir,
//! dar olan kendi işaretiyle genişler) ve sonucu o genişlikte hesaplar.
//! Check kipinde (çıkış ataması, tipli `let`) ADR-0041'in itmesi yalnız en
//! üstteki aritmetik işlemi hedef genişlikte yapar.
//!
//! Spesifikasyonun sessiz ya da belirsiz kaldığı her yer bir varsayım
//! etiketi taşır (`ASSUMPTIONS`); fark raporu farkı etiketleriyle birlikte
//! basar. Spesifikasyonun hiç tanımlamadığı biçimler `Unspecified`
//! döner ve karşılaştırılmaz.

use crate::ast::{BinOp, Expr, PortTy, UnOp};
use crate::value::{conv, fits, mask, to_i128};

/// Modelin tip gösterimi (type-inference.md §1, ADR-0025 esnek aralık).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Bool,
    /// `lo == hi` somut tip; `lo < hi` aritmetik sonucun esnek aralığı.
    Int {
        signed: bool,
        lo: u32,
        hi: u32,
    },
    Bits(u32),
    /// Dengeli üçlü {-1, 0, +1} (ADR-0003). Değer örüntüsü ADR-0062'nin
    /// işaretli iki bitlik kodudur.
    Trit,
    /// Soneksiz literal, değeriyle (§3.1, §4).
    Lit(i128),
}

impl Ty {
    pub fn int(signed: bool, w: u32) -> Ty {
        Ty::Int {
            signed,
            lo: w,
            hi: w,
        }
    }

    /// Doğal tip: kullanıcıya gösterilen, tipsiz `let`'in taşıdığı.
    pub fn natural(self) -> Option<PortTy> {
        match self {
            Ty::Bool => Some(PortTy::Bool),
            Ty::Int { signed, hi, .. } => Some(PortTy::int(signed, hi)),
            Ty::Bits(w) => Some(PortTy::Bits(w)),
            Ty::Trit => Some(PortTy::Trit),
            Ty::Lit(_) => None,
        }
    }

    /// Değer örüntüsünün genişliği (literal için 128).
    pub fn width(self) -> u32 {
        match self {
            Ty::Bool => 1,
            Ty::Int { hi, .. } => hi,
            Ty::Bits(w) => w,
            Ty::Trit => 2,
            Ty::Lit(_) => 128,
        }
    }

    fn of_port(p: PortTy) -> Ty {
        match p {
            PortTy::Bool => Ty::Bool,
            PortTy::UInt(w) => Ty::int(false, w),
            PortTy::SInt(w) => Ty::int(true, w),
            PortTy::Bits(w) => Ty::Bits(w),
            PortTy::Trit => Ty::Trit,
        }
    }
}

/// Trit'in değer kümesi (ADR-0003).
pub fn is_trit_value(v: i128) -> bool {
    (-1..=1).contains(&v)
}

/// Modelin bir ifade için kararı (geçerli değilse).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    /// Spesifikasyon hata der; tanı kodu ya da kod adlandırılmamışsa `"?"`.
    Invalid(&'static str),
    /// Belgelenmiş "henüz desteklenmiyor" sınırı (E0003).
    Unsupported(&'static str),
    /// Spesifikasyon tanımlamıyor: değer karşılaştırılmaz.
    Unspecified(&'static str),
}

/// En geniş tam sayı (ADR-0031: `uN`/`iN` 64'e kadar; üstü E0003).
pub const MAX_INT: u32 = 64;
/// Sınanan en geniş `bits<N>` (görev: 1–70 bit).
pub const MAX_BITS: u32 = 70;

/// Varsayım etiketleri: spesifikasyonun açık bıraktığı yerde modelin
/// seçtiği okuma. Kimlikler ADR-0108'deki tabloyla (A15–A16: ADR-0144)
/// aynıdır.
pub mod tag {
    /// A1: aralıklı (esnek) işlenen sonucun doğal genişliğine dönüştürülür;
    /// sonucun işlem genişliğine (kesişimin üst ucu) kesilmez.
    pub const FLEX_OPERAND: u32 = 1 << 0;
    /// A2: check kipinde itme işlenenlerin sentezlenmiş değerini genişletir;
    /// iç içe aritmetiğe hedef genişlik özyineli itilmez.
    pub const PUSH_NESTED: u32 = 1 << 1;
    /// A3: işaretsiz çıkarma doğal genişlikte (N+1 bit) modüler sarar.
    pub const UNSIGNED_SUB: u32 = 1 << 2;
    /// A4: esnek sol işlenenin kaydırması doğal genişliğinde yapılır.
    pub const SHIFT_FLEX: u32 = 1 << 3;
    /// A5: esnek işlenenin `~`'i doğal genişliğinde yapılır.
    pub const NOT_FLEX: u32 = 1 << 4;
    /// A6: işaret değiştiren genişletme kaynağın işaretiyle genişletir.
    pub const CAST_SIGN_EXT: u32 = 1 << 5;
    /// A7: `iN as iM` (M < N) geçerli ve keser (§3.6 yalnız işaretsiz
    /// daraltmayı sayar).
    pub const SIGNED_NARROW: u32 = 1 << 6;
    /// A8: `iN as bits<N>` geçerli (§3.6 yalnız `uN` ↔ `bits<N>` sayar).
    pub const SINT_TO_BITS: u32 = 1 << 7;
    /// A9: esnek işlenenin yanındaki literal doğal genişliğe sığmalı.
    pub const LIT_FLEX: u32 = 1 << 8;
    /// A10: esnek işaretli işlenenin `-`'si `i(doğal+1)`.
    pub const NEG_FLEX: u32 = 1 << 9;
    /// A11: `~b` (`b : bool`) `bool` verir (§3.4 `BitNot => ot`).
    pub const BOOL_BITNOT: u32 = 1 << 10;
    /// A12: işaretli `>>` genişlik kadar ya da fazla kaydırınca işaretle
    /// dolar. Okuma ADR-0120'de kural olarak yazıldı (#302): ADR-0036 §1,
    /// const-eval.md'nin i128 `>>`'i ve IEEE `>>>` aynı değeri verir; W2013
    /// eskiden "sonuç hep 0" diyordu. Etiket raporda kalır: değeri bu
    /// kurala bağlı ifadeler ayrı sayılır.
    pub const SHR_OVERSHIFT: u32 = 1 << 11;
    /// A13: çalışma zamanında işaretli `/` sıfıra doğru keser, `%`
    /// bölünenin işaretini alır (const-eval.md §4'ün `checked_div` /
    /// `checked_rem`'i; şartname çalışma zamanını söylemez).
    pub const SIGNED_DIV: u32 = 1 << 12;
    /// İşaret, varsayım değil (`ASSUMPTIONS`'ta yok; ADR-0112, #173): bir
    /// `/` ya da `%` işleneninin doğal genişliği bölmenin yapıldığı
    /// genişlikten (kesişimin üst ucu, §3.3) geniş; işlenen bölmeden önce
    /// kesilir. Öteki işlenen literalse genişliği bağlam seçer
    /// (`Model::literal_div_cut`, ADR-0196). Derleyicinin W2015'i aynı
    /// ifadelerde çıkmalı.
    pub const DIV_CUT: u32 = 1 << 13;
    /// A14: soneksiz literalin `bits<N>`'e dönüşümü, literal N bite
    /// sığıyorsa literalin değerini taşır (§3.6 literalin dönüşümünü
    /// saymaz; derleyici kabul eder, #207). Sığmayan literal üretilmez.
    pub const LIT_TO_BITS: u32 = 1 << 14;
    /// A15 (#458): `t * x` (`t : Trit`, `x : iN`) iN'dir (§3.3); t = -1,
    /// x = iN::MIN'de çarpım (2^(N-1)) iN'e sığmaz. Okuma ADR-0145 Karar
    /// 8'de kural olarak yazıldı (#463): çarpım bir işlemin işleneniyken
    /// iN içinde ikiye tümleyenle sarar (iN::MIN); check kipinde en üstteki
    /// çarpım ADR-0041 ile hedefe itilir ve hedef genişliğinde yapılır
    /// (ADR-0062 Karar 2). Model bu ikisini zaten böyle hesaplıyordu. Etiket
    /// her `Trit * iN`'de raporda kalır (A12 gibi): değeri bu kurala bağlı
    /// ifadeler ayrı sayılır.
    pub const TRIT_MUL_WRAP: u32 = 1 << 15;
    /// A16 (#458): iki Trit'in sıralama karşılaştırması (`<`, `<=`, `>`,
    /// `>=`) değerleri karşılaştırır, -1 < 0 < +1. §3.3 karşılaştırmada
    /// yalnız "aynı tip" ister; Trit'te sıralamanın anlamını söylemez.
    pub const TRIT_ORDER: u32 = 1 << 16;
}

/// `(etiket, kimlik, açıklama)` — rapor ve ADR için.
pub const ASSUMPTIONS: &[(u32, &str, &str)] = &[
    (
        tag::FLEX_OPERAND,
        "A1",
        "flex operand converted to the result's natural width, not truncated to the common (intersection) width",
    ),
    (
        tag::PUSH_NESTED,
        "A2",
        "check-mode push widens the operands' synthesized values; it does not recurse into nested arithmetic",
    ),
    (
        tag::UNSIGNED_SUB,
        "A3",
        "unsigned subtraction wraps modulo 2^(N+1) at its natural width",
    ),
    (
        tag::SHIFT_FLEX,
        "A4",
        "shift of a flex left operand happens at its natural width",
    ),
    (
        tag::NOT_FLEX,
        "A5",
        "~ of a flex operand happens at its natural width",
    ),
    (
        tag::CAST_SIGN_EXT,
        "A6",
        "a sign-changing widening cast extends by the source's sign",
    ),
    (
        tag::SIGNED_NARROW,
        "A7",
        "iN as iM (M < N) is legal and truncates",
    ),
    (
        tag::SINT_TO_BITS,
        "A8",
        "iN as bits<N> is legal",
    ),
    (
        tag::LIT_FLEX,
        "A9",
        "a literal next to a flex operand has to fit the natural width",
    ),
    (
        tag::NEG_FLEX,
        "A10",
        "-x of a flex signed x is i(natural + 1)",
    ),
    (
        tag::BOOL_BITNOT,
        "A11",
        "~b of a bool is a bool",
    ),
    (
        tag::SHR_OVERSHIFT,
        "A12",
        "signed >> by the width or more fills with the sign bit (rule: ADR-0120)",
    ),
    (
        tag::SIGNED_DIV,
        "A13",
        "signed / truncates toward zero and % takes the sign of the dividend at run time",
    ),
    (
        tag::LIT_TO_BITS,
        "A14",
        "an untyped literal cast to bits<N> keeps its value when it fits in N bits",
    ),
    (
        tag::TRIT_MUL_WRAP,
        "A15",
        "t * x (t : Trit, x : iN) wraps in iN as an operand: -1 * iN::MIN is iN::MIN; at the top of a wider target it is computed at the target width (rule: ADR-0145 Decision 8)",
    ),
    (
        tag::TRIT_ORDER,
        "A16",
        "an ordering comparison of two Trits compares their values, -1 < 0 < +1",
    ),
];

pub fn tag_ids(tags: u32) -> String {
    let ids: Vec<&str> = ASSUMPTIONS
        .iter()
        .filter(|(t, ..)| tags & t != 0)
        .map(|(_, id, _)| *id)
        .collect();
    if ids.is_empty() {
        "-".into()
    } else {
        ids.join(",")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Typed {
    pub ty: Ty,
    pub tags: u32,
}

impl Typed {
    fn new(ty: Ty, tags: u32) -> Typed {
        Typed { ty, tags }
    }
}

type R<T> = Result<T, Reject>;

pub struct Model<'a> {
    pub ports: &'a [PortTy],
}

/// Soneksiz literallerden kurulan ağaç (ADR-0197 Karar 1).
fn is_literal(e: &Expr) -> bool {
    match e {
        Expr::Lit(..) => true,
        Expr::Name(_, b) => is_literal(b),
        Expr::Un(op, x) => *op != UnOp::Not && is_literal(x),
        Expr::Bin(op, x, y) => !op.is_cmp() && is_literal(x) && is_literal(y),
        _ => false,
    }
}

/// İçinde `~` olan literal ağacı: değeri bağlamının genişliğine bağlıdır.
pub fn inverts_literal(e: &Expr) -> bool {
    fn inverts(e: &Expr) -> bool {
        match e {
            Expr::Name(_, b) => inverts(b),
            Expr::Un(op, x) => *op == UnOp::BitNot || inverts(x),
            Expr::Bin(_, x, y) => inverts(x) || inverts(y),
            _ => false,
        }
    }
    is_literal(e) && inverts(e)
}

fn lit_bitwise(op: BinOp, a: i128, b: i128) -> i128 {
    match op {
        BinOp::And => a & b,
        BinOp::Or => a | b,
        BinOp::Xor => a ^ b,
        _ => unreachable!("lit_bitwise yalnız bit işleciyle"),
    }
}

/// Literal ağacının `w` bitlik bağlamdaki kesin değeri (ADR-0197 Karar 3 ve
/// 4): `~x` işaretsizde 2^w - 1 - x, işaretlide -1 - x. Bir düğümü bağlama
/// sığmayan ağaç `None`.
pub fn literal_in(e: &Expr, signed: bool, w: u32) -> Option<i128> {
    let v = match e {
        Expr::Lit(v, _) => *v,
        Expr::Name(_, b) => literal_in(b, signed, w)?,
        Expr::Un(UnOp::Neg, x) => literal_in(x, signed, w)?.checked_neg()?,
        Expr::Un(UnOp::BitNot, x) => {
            let ones = if signed {
                -1
            } else {
                i128::try_from(mask(w)).ok()?
            };
            ones - literal_in(x, signed, w)?
        }
        Expr::Bin(op, x, y) => {
            let (a, b) = (literal_in(x, signed, w)?, literal_in(y, signed, w)?);
            if op.is_bitwise() {
                lit_bitwise(*op, a, b)
            } else if op.is_arith() {
                Model::lit_arith(*op, a, b).ok()?
            } else {
                return None;
            }
        }
        _ => return None,
    };
    fits(v, w, signed).then_some(v)
}

fn meet(a: (u32, u32), b: (u32, u32)) -> Option<(u32, u32)> {
    let lo = a.0.max(b.0);
    let hi = a.1.min(b.1);
    (lo <= hi).then_some((lo, hi))
}

impl Model<'_> {
    // ── Sentez (type-inference.md §3) ───────────────────────────────

    pub fn synth(&self, e: &Expr) -> R<Typed> {
        match e {
            Expr::Port(k) => Ok(Typed::new(Ty::of_port(self.ports[*k]), 0)),
            Expr::Name(_, b) => self.synth(b),
            Expr::Lit(v, _) => Ok(Typed::new(Ty::Lit(*v), 0)),
            // Geniş literal yalnız `bits<N>` dönüşümünün işleneni olarak
            // tiplidir (`Cast` kolu, A14).
            Expr::WideLit(..) => Err(Reject::Unspecified("untyped literal expression")),
            Expr::Un(op, x) => {
                let t = self.synth(x)?;
                let (ty, tags) = self.unary(*op, t.ty)?;
                Ok(Typed::new(ty, t.tags | tags))
            }
            Expr::Bin(op, x, y) => {
                let (a, b) = self.synth_sides(*op, x, y)?;
                let (ty, tags) = self.binary(*op, a.ty, b.ty)?;
                Ok(Typed::new(ty, a.tags | b.tags | tags))
            }
            Expr::Index(b, i) => {
                let tb = self.synth(b)?;
                // ADR-0142 §4: bit seçme Trit'te E2003.
                if tb.ty == Ty::Trit {
                    return Err(Reject::Invalid("E2003"));
                }
                let w = Self::select_width(tb.ty)?;
                let ti = self.synth(i)?;
                match ti.ty {
                    Ty::Lit(v) if v < 0 || v >= i128::from(w) => Err(Reject::Invalid("E2006")),
                    Ty::Lit(_) | Ty::Int { signed: false, .. } => {
                        Ok(Typed::new(Ty::Bool, tb.tags | ti.tags))
                    }
                    // ADR-0147: indeks işaretsiz olmalı, E2003 (#475).
                    Ty::Int { signed: true, .. } => Err(Reject::Invalid("E2003")),
                    Ty::Bits(_) => Err(Reject::Unspecified("bits<N> index")),
                    // ADR-0146: indeks Trit olamaz, E2003 (#465).
                    Ty::Trit => Err(Reject::Invalid("E2003")),
                    Ty::Bool => Err(Reject::Invalid("?")),
                }
            }
            Expr::Range(b, h, l) => {
                let tb = self.synth(b)?;
                let w = Self::select_width(tb.ty)?;
                if h < l {
                    return Err(Reject::Invalid("E2007"));
                }
                if *h >= w {
                    return Err(Reject::Invalid("E2006"));
                }
                Ok(Typed::new(Ty::Bits(h - l + 1), tb.tags))
            }
            Expr::Part(b, s, pw, up) => {
                let tb = self.synth(b)?;
                let w = Self::select_width(tb.ty)?;
                let ts = self.synth(s)?;
                // ADR-0146: başlangıç Trit olamaz, E2003 (#465); ADR-0147:
                // işaretli olamaz, E2003 (#475). Derleyici bunu genişlikten
                // önce denetler.
                if matches!(ts.ty, Ty::Trit | Ty::Int { signed: true, .. }) {
                    return Err(Reject::Invalid("E2003"));
                }
                if *pw == 0 || *pw > w {
                    return Err(Reject::Invalid("E2006"));
                }
                match ts.ty {
                    Ty::Lit(v) => {
                        let (lo, hi) = if *up {
                            (v, v + i128::from(*pw) - 1)
                        } else {
                            (v - i128::from(*pw) + 1, v)
                        };
                        if lo < 0 || hi >= i128::from(w) {
                            return Err(Reject::Invalid("E2006"));
                        }
                    }
                    Ty::Int { signed: false, .. } => {}
                    Ty::Bits(_) => return Err(Reject::Unspecified("bits<N> part-select start")),
                    Ty::Trit | Ty::Int { signed: true, .. } => {
                        unreachable!("Trit and signed starts are rejected above")
                    }
                    Ty::Bool => return Err(Reject::Invalid("?")),
                }
                Ok(Typed::new(Ty::Bits(*pw), tb.tags | ts.tags))
            }
            Expr::Cast(x, t) if matches!(&**x, Expr::WideLit(..)) => {
                let Expr::WideLit(v, _) = &**x else {
                    unreachable!()
                };
                match t {
                    PortTy::Bits(w) if *v <= mask(*w) => {
                        Ok(Typed::new(Ty::Bits(*w), tag::LIT_TO_BITS))
                    }
                    _ => Err(Reject::Unspecified("cast of an untyped literal")),
                }
            }
            Expr::Cast(x, t) => {
                let tx = self.synth(x)?;
                let (ty, tags) = Self::cast(tx.ty, *t)?;
                Ok(Typed::new(ty, tx.tags | tags))
            }
            Expr::Concat(_) => Err(Reject::Unsupported(
                "concat(): no SystemVerilog mapping yet (E0003, ADR-0072)",
            )),
        }
    }

    /// İkili işlemin iki yanının tipi. `~` taşıyan literal ağacının değeri
    /// öteki işlenenin tipine bağlıdır (ADR-0197 Karar 2 ve 4).
    fn synth_sides(&self, op: BinOp, x: &Expr, y: &Expr) -> R<(Typed, Typed)> {
        if !op.is_shift() {
            if inverts_literal(x) && !is_literal(y) {
                let b = self.synth(y)?;
                return Ok((Self::inverted_literal(x, b.ty)?, b));
            }
            if inverts_literal(y) && !is_literal(x) {
                let a = self.synth(x)?;
                return Ok((a, Self::inverted_literal(y, a.ty)?));
            }
        }
        Ok((self.synth(x)?, self.synth(y)?))
    }

    /// `e`'nin `t` bağlamındaki değeri. Bir düğümü `t`'ye sığmayan ağacın
    /// (Karar 5 ve 6) ve esnek bağlamın modeli yoktur.
    fn inverted_literal(e: &Expr, t: Ty) -> R<Typed> {
        match t {
            Ty::Int { signed, lo, hi } if lo == hi => literal_in(e, signed, hi)
                .map(|v| Typed::new(Ty::Lit(v), 0))
                .ok_or(Reject::Unspecified(
                    "a literal tree with ~ that does not fit",
                )),
            _ => Err(Reject::Unspecified("~ of a literal beside a flex operand")),
        }
    }

    /// Kökteki işaretsiz aritmetiğin `~` taşıyan literal işleneni, hedef
    /// yazılmışsa hedefin, yazılmamışsa öteki işlenenin tipindedir (ADR-0197
    /// Karar 2): değer yazıldığı yere bağlıdır, biçimler karşılaştırılamaz.
    pub fn depends_on_the_target(&self, e: &Expr) -> bool {
        let Expr::Bin(op, x, y) = e else {
            return false;
        };
        let signed = matches!(
            self.synth(e),
            Ok(Typed {
                ty: Ty::Int { signed: true, .. },
                ..
            })
        );
        op.is_arith() && !signed && (inverts_literal(x) || inverts_literal(y))
    }

    /// Seçimin gördüğü genişlik: bileşik değerin doğal genişliği
    /// (ADR-0106 §4), `bits<N>`'in N'i.
    fn select_width(t: Ty) -> R<u32> {
        match t {
            Ty::Int { hi, .. } => Ok(hi),
            Ty::Bits(w) => Ok(w),
            // Aralık ve parça seçimi Trit'te: §3.5 `width_of` Trit'in
            // genişliğini söylemez (kodlama bilgisi, ADR-0139); hata, kodu
            // adlandırılmamış. Bit seçme ayrı: E2003 (`Expr::Index`).
            Ty::Bool | Ty::Trit => Err(Reject::Invalid("?")),
            Ty::Lit(_) => Err(Reject::Unspecified("select of an untyped literal")),
        }
    }

    fn unary(&self, op: UnOp, t: Ty) -> R<(Ty, u32)> {
        match (op, t) {
            (UnOp::Not, Ty::Bool) => Ok((Ty::Bool, 0)),
            (UnOp::Not, _) => Err(Reject::Invalid("?")),
            // §3.4: `~x` genişlik korunur.
            (UnOp::BitNot, Ty::Bool) => Ok((Ty::Bool, tag::BOOL_BITNOT)),
            (UnOp::BitNot, Ty::Int { lo, hi, .. }) => {
                Ok((t, if lo != hi { tag::NOT_FLEX } else { 0 }))
            }
            (UnOp::BitNot, Ty::Bits(_)) => Ok((t, 0)),
            // ADR-0142 §1: `~` Trit'te tanımlı değil.
            (UnOp::BitNot, Ty::Trit) => Err(Reject::Invalid("E2003")),
            (UnOp::BitNot, Ty::Lit(_)) => Err(Reject::Unspecified("~ of an untyped literal")),
            // §3.4: `-x` işaretli olmalı, 1 bit genişler; ADR-0025 eki: somut i(N+1).
            (
                UnOp::Neg,
                Ty::Int {
                    signed: true,
                    lo,
                    hi,
                },
            ) => {
                if hi + 1 > MAX_INT {
                    return Err(Reject::Unspecified("natural width over 64"));
                }
                Ok((
                    Ty::int(true, hi + 1),
                    if lo != hi { tag::NEG_FLEX } else { 0 },
                ))
            }
            (UnOp::Neg, Ty::Int { signed: false, .. }) => Err(Reject::Invalid("E2002")),
            // §3.4: `-Trit → Trit`; -(+1) = -1, -0 = 0, -(-1) = +1 (ADR-0142).
            (UnOp::Neg, Ty::Trit) => Ok((Ty::Trit, 0)),
            (UnOp::Neg, Ty::Lit(v)) => Ok((Ty::Lit(-v), 0)),
            (UnOp::Neg, _) => Err(Reject::Invalid("?")),
        }
    }

    fn binary(&self, op: BinOp, a: Ty, b: Ty) -> R<(Ty, u32)> {
        if op.is_arith() {
            return match (a, b) {
                // §3.3: literal + literal → literal; değer derleme zamanında
                // tam hesaplanır (const-eval.md §1, §4; #144).
                (Ty::Lit(x), Ty::Lit(y)) => Ok((Ty::Lit(Self::lit_arith(op, x, y)?), 0)),
                // §3.3: literal somut tipe uyarlanır.
                (Ty::Lit(v), t @ Ty::Int { .. }) | (t @ Ty::Int { .. }, Ty::Lit(v)) => {
                    let lt = Self::lit_in(v, t)?;
                    let (ty, tags) = Self::int_arith(op, t, t)?;
                    Ok((ty, tags | lt))
                }
                (Ty::Int { .. }, Ty::Int { .. }) => Self::int_arith(op, a, b),
                // §3.3: literal Trit'e uyarlanır (`(IntLit, _) =>
                // arith_result(rt, rt)`); değeri {-1, 0, +1} olmalı
                // (ADR-0003, E2011).
                (Ty::Trit, Ty::Trit) | (Ty::Trit, Ty::Lit(_)) | (Ty::Lit(_), Ty::Trit) => {
                    if let (Ty::Lit(v), _) | (_, Ty::Lit(v)) = (a, b) {
                        if !is_trit_value(v) {
                            return Err(Reject::Invalid("E2011"));
                        }
                    }
                    match op {
                        BinOp::Mul => Ok((Ty::Trit, 0)),
                        BinOp::Add | BinOp::Sub => Ok((Ty::int(true, 3), 0)),
                        // `error_bad_op`: kodu adlandırılmamış.
                        _ => Err(Reject::Invalid("?")),
                    }
                }
                // §3.3: `Trit × iN → iN` (ternary MAC), her iki sırada.
                (
                    Ty::Trit,
                    Ty::Int {
                        signed: true,
                        lo,
                        hi,
                    },
                )
                | (
                    Ty::Int {
                        signed: true,
                        lo,
                        hi,
                    },
                    Ty::Trit,
                ) if op == BinOp::Mul => {
                    if lo != hi {
                        // ADR-0025'in esnek aralığı Trit çarpımında tanımlı değil.
                        return Err(Reject::Unspecified("Trit times a flex-width operand"));
                    }
                    Ok((Ty::int(true, hi), tag::TRIT_MUL_WRAP))
                }
                (Ty::Bits(_), _) | (_, Ty::Bits(_)) => Err(Reject::Invalid("E2004")),
                _ => Err(Reject::Invalid("?")),
            };
        }
        if op.is_bitwise() {
            // ADR-0142 §4: `& | ^` Trit'te E2003.
            if a == Ty::Trit || b == Ty::Trit {
                return Err(Reject::Invalid("E2003"));
            }
            // §3.3 "Bit Düzeyi: Genişlemez"; ADR-0025: kesişim aralığı korunur.
            return match (a, b) {
                (Ty::Bool, Ty::Bool) => Ok((Ty::Bool, 0)),
                (Ty::Bits(x), Ty::Bits(y)) if x == y => Ok((Ty::Bits(x), 0)),
                (Ty::Bits(_), Ty::Bits(_)) => Err(Reject::Invalid("?")),
                (Ty::Lit(v), t @ Ty::Int { .. }) | (t @ Ty::Int { .. }, Ty::Lit(v)) => {
                    let lt = Self::lit_in(v, t)?;
                    Ok((t, lt))
                }
                (
                    Ty::Int {
                        signed: s1,
                        lo: l1,
                        hi: h1,
                    },
                    Ty::Int {
                        signed: s2,
                        lo: l2,
                        hi: h2,
                    },
                ) => {
                    if s1 != s2 {
                        return Err(Reject::Invalid("?"));
                    }
                    let (lo, hi) = meet((l1, h1), (l2, h2)).ok_or(Reject::Invalid("E2001"))?;
                    Ok((Ty::Int { signed: s1, lo, hi }, 0))
                }
                // ADR-0197 Karar 3: ağacın değeri i128'de kesin.
                (Ty::Lit(x), Ty::Lit(y)) => Ok((Ty::Lit(lit_bitwise(op, x, y)), 0)),
                (Ty::Lit(_), Ty::Bits(_)) | (Ty::Bits(_), Ty::Lit(_)) => Err(Reject::Unspecified(
                    "literal in a bits<N> bitwise operation",
                )),
                _ => Err(Reject::Invalid("?")),
            };
        }
        if op.is_shift() {
            // §3.3 "Kaydırma: Sol Operandın Tipi"; ADR-0036 işaretli `>>`.
            let mut tags = 0;
            let w = match a {
                Ty::Int { lo, hi, .. } => {
                    if lo != hi {
                        tags |= tag::SHIFT_FLEX;
                    }
                    hi
                }
                Ty::Bits(w) => w,
                Ty::Lit(_) => return Err(Reject::Unspecified("shift of an untyped literal")),
                // ADR-0142 §4: kaydırma Trit'te E2003.
                Ty::Trit => return Err(Reject::Invalid("E2003")),
                Ty::Bool => return Err(Reject::Invalid("?")),
            };
            let max_amount: u128 = match b {
                Ty::Lit(v) if v >= 0 => v as u128,
                // ADR-0149 Karar 6: değeri derleme zamanında bilinen negatif
                // miktar E2024 (#488).
                Ty::Lit(_) => return Err(Reject::Invalid("E2024")),
                Ty::Int {
                    signed: false, hi, ..
                } => mask(hi),
                // ADR-0149: miktar işaretsiz olmalı, E2003 (#480).
                Ty::Int { signed: true, .. } => return Err(Reject::Invalid("E2003")),
                Ty::Bits(_) => return Err(Reject::Unspecified("bits<N> shift amount")),
                // §3.3 "miktar sayısal olmalı": Trit'in sayısal olup olmadığını
                // söylemez.
                Ty::Trit => return Err(Reject::Unspecified("Trit shift amount")),
                Ty::Bool => return Err(Reject::Invalid("?")),
            };
            if op == BinOp::Shr
                && matches!(a, Ty::Int { signed: true, .. })
                && max_amount >= u128::from(w)
            {
                tags |= tag::SHR_OVERSHIFT;
            }
            return Ok((a, tags));
        }
        // Karşılaştırma (§3.3, ADR-0106 §1).
        let ordering = !matches!(op, BinOp::Eq | BinOp::Ne);
        match (a, b) {
            (Ty::Bool, Ty::Bool) | (Ty::Bits(_), Ty::Bits(_)) if ordering => Err(
                Reject::Unspecified("ordering comparison of bool or bits<N>"),
            ),
            (Ty::Bool, Ty::Bool) => Ok((Ty::Bool, 0)),
            (Ty::Bits(x), Ty::Bits(y)) if x == y => Ok((Ty::Bool, 0)),
            (Ty::Bits(_), Ty::Bits(_)) => Err(Reject::Invalid("?")),
            // §3.3 "aynı tip olmalı"; literal Trit'e uyarlanır (E2011 dışı).
            // Sıralama: A16.
            (Ty::Trit, Ty::Trit) | (Ty::Trit, Ty::Lit(_)) | (Ty::Lit(_), Ty::Trit) => {
                if let (Ty::Lit(v), _) | (_, Ty::Lit(v)) = (a, b) {
                    if !is_trit_value(v) {
                        return Err(Reject::Invalid("E2011"));
                    }
                }
                Ok((Ty::Bool, if ordering { tag::TRIT_ORDER } else { 0 }))
            }
            (
                Ty::Int {
                    signed: s1,
                    lo: l1,
                    hi: h1,
                },
                Ty::Int {
                    signed: s2,
                    lo: l2,
                    hi: h2,
                },
            ) => {
                // Karşılaştırmada işaret farkının kodunu spesifikasyon
                // adlandırmaz (§3.3 `unify_for_comparison`: "aynı tip olmalı").
                if s1 != s2 {
                    return Err(Reject::Invalid("?"));
                }
                if meet((l1, h1), (l2, h2)).is_none() {
                    return Err(Reject::Invalid("E2003"));
                }
                if h1 != h2 {
                    return Err(Reject::Invalid("E2031"));
                }
                Ok((Ty::Bool, 0))
            }
            // ADR-0106 §2: literal geniş yanın doğal genişliğinde.
            (Ty::Lit(v), Ty::Int { signed, hi, .. }) | (Ty::Int { signed, hi, .. }, Ty::Lit(v)) => {
                if fits(v, hi, signed) {
                    Ok((Ty::Bool, 0))
                } else {
                    Err(Reject::Invalid("E2010"))
                }
            }
            (Ty::Lit(_), Ty::Lit(_)) => Err(Reject::Unspecified("literal-literal comparison")),
            _ => Err(Reject::Invalid("?")),
        }
    }

    /// Somut ya da esnek tam sayı yanındaki literal (§3.3, §4).
    fn lit_in(v: i128, t: Ty) -> R<u32> {
        let Ty::Int { signed, lo, hi } = t else {
            unreachable!()
        };
        if !fits(v, hi, signed) {
            return Err(Reject::Invalid("E2010"));
        }
        Ok(if fits(v, lo, signed) {
            0
        } else {
            tag::LIT_FLEX
        })
    }

    /// §3.3 + ADR-0025: işaret aynı, aralıklar kesişmeli; `+ -` 1 bit,
    /// `*` iki kat.
    fn int_arith(op: BinOp, a: Ty, b: Ty) -> R<(Ty, u32)> {
        let (
            Ty::Int {
                signed: s1,
                lo: l1,
                hi: h1,
            },
            Ty::Int {
                signed: s2,
                lo: l2,
                hi: h2,
            },
        ) = (a, b)
        else {
            unreachable!()
        };
        if s1 != s2 {
            return Err(Reject::Invalid("E2002"));
        }
        let (lo, c) = meet((l1, h1), (l2, h2)).ok_or(Reject::Invalid("E2001"))?;
        let n = match op {
            BinOp::Add | BinOp::Sub => c + 1,
            BinOp::Mul => 2 * c,
            // §3.3: bölme/mod genişlemez.
            BinOp::Div | BinOp::Rem => c,
            _ => unreachable!(),
        };
        if n > MAX_INT {
            return Err(Reject::Unspecified("natural width over 64"));
        }
        let mut tags = 0;
        if h1.max(h2) > c {
            tags |= tag::FLEX_OPERAND;
        }
        if op == BinOp::Sub && !s1 {
            tags |= tag::UNSIGNED_SUB;
        }
        if op.is_div() && s1 {
            tags |= tag::SIGNED_DIV;
        }
        if op.is_div() && h1.max(h2) > c {
            tags |= tag::DIV_CUT;
        }
        Ok((
            Ty::Int {
                signed: s1,
                lo,
                hi: n,
            },
            tags,
        ))
    }

    /// İki literalin aritmetiği (const-eval.md §4 `eval_binop`): `i128`'de
    /// tam değer, `checked_*` taşması E2022, bölen 0 E2023.
    pub fn lit_arith(op: BinOp, a: i128, b: i128) -> R<i128> {
        if op.is_div() && b == 0 {
            return Err(Reject::Invalid("E2023"));
        }
        match op {
            BinOp::Add => a.checked_add(b),
            BinOp::Sub => a.checked_sub(b),
            BinOp::Mul => a.checked_mul(b),
            BinOp::Div => a.checked_div(b),
            BinOp::Rem => a.checked_rem(b),
            _ => unreachable!("lit_arith yalnız aritmetik işleçle"),
        }
        .ok_or(Reject::Invalid("E2022"))
    }

    /// `n` bitlik iki örüntünün aritmetiği, sonucun `n` bitlik örüntüsü;
    /// bölen 0 `None` (SV'de x, karşılaştırılmaz). `iN::MIN / -1` de
    /// `None`: sonuç N bite sığmaz, §3.3 "bölme/mod genişlemez" der ama
    /// taşmayı söylemez (#122); karşılaştırılmaz.
    fn arith_bits(op: BinOp, a: u128, b: u128, n: u32, signed: bool) -> Option<u128> {
        let r = match op {
            BinOp::Add => a.wrapping_add(b),
            BinOp::Sub => a.wrapping_sub(b),
            BinOp::Mul => a.wrapping_mul(b),
            BinOp::Div | BinOp::Rem if b & mask(n) == 0 => return None,
            BinOp::Div | BinOp::Rem if signed => {
                // A13: sıfıra doğru, kalan bölünenin işaretinde (n <= 64,
                // i128'de taşmaz).
                let (x, y) = (to_i128(a, n, true), to_i128(b, n, true));
                if op == BinOp::Div && y == -1 && x == -(1i128 << (n - 1)) {
                    return None;
                }
                (if op == BinOp::Div { x / y } else { x % y }) as u128
            }
            BinOp::Div => (a & mask(n)) / (b & mask(n)),
            BinOp::Rem => (a & mask(n)) % (b & mask(n)),
            _ => unreachable!("arith_bits yalnız aritmetik işleçle"),
        };
        Some(r & mask(n))
    }

    /// §3.6 `check_cast_legal`; esnek kaynak doğal genişliğine sabitlenir
    /// (ADR-0025).
    fn cast(src: Ty, t: PortTy) -> R<(Ty, u32)> {
        let e2009 = Err(Reject::Invalid("E2009"));
        match (src, t) {
            // §3.6: `(Trit, SInt { width }) if width >= 2`; sayısaldan (ve
            // literalden) Trit'e `(_, Trit) => false`. `t as Trit`'i de o
            // kol reddeder, ama §3.6'da `bits<N>` ve `bool` için de özdeşlik
            // kolu yoktur ve derleyici üçünü de kabul eder: belirsiz (#458).
            (Ty::Trit, PortTy::SInt(b)) if b >= 2 => Ok((Ty::int(true, b), 0)),
            (Ty::Trit, PortTy::Trit) => Err(Reject::Unspecified(
                "Trit as Trit (no identity arm in §3.6)",
            )),
            (Ty::Trit, _) | (_, PortTy::Trit) => e2009,
            (Ty::Int { signed, hi, .. }, PortTy::UInt(b) | PortTy::SInt(b)) => {
                let ts = t.signed();
                let mut tags = 0;
                if signed == ts && b < hi && signed {
                    tags |= tag::SIGNED_NARROW;
                }
                if signed != ts && b > hi && signed {
                    tags |= tag::CAST_SIGN_EXT;
                }
                Ok((Ty::int(ts, b), tags))
            }
            (Ty::Int { signed, hi, .. }, PortTy::Bits(b)) => {
                if hi != b {
                    return e2009;
                }
                Ok((Ty::Bits(b), if signed { tag::SINT_TO_BITS } else { 0 }))
            }
            (
                Ty::Int {
                    signed: false,
                    hi: 1,
                    ..
                },
                PortTy::Bool,
            ) => Ok((Ty::Bool, 0)),
            (Ty::Int { .. }, PortTy::Bool) => e2009,
            (Ty::Bits(a), PortTy::UInt(b) | PortTy::SInt(b)) if a == b => {
                Ok((Ty::int(t.signed(), b), 0))
            }
            (Ty::Bits(_), _) => e2009,
            (Ty::Bool, PortTy::UInt(1)) => Ok((Ty::int(false, 1), 0)),
            (Ty::Bool, _) => e2009,
            (Ty::Lit(_), _) => Err(Reject::Unspecified("cast of an untyped literal")),
        }
    }

    // ── Değer ───────────────────────────────────────────────────────

    /// Doğal genişliğinde değer örüntüsü; `None` = SV'de x (sınır dışı
    /// değişken seçim, ADR-0035 §1) ya da tanımsız.
    pub fn eval(&self, e: &Expr, inp: &[u128]) -> Option<u128> {
        match e {
            Expr::Port(k) => Some(inp[*k] & mask(self.ports[*k].width())),
            Expr::Name(_, b) => self.eval(b, inp),
            Expr::Lit(v, _) => Some(*v as u128),
            Expr::WideLit(v, _) => Some(*v),
            Expr::Un(op, x) => {
                let t = self.synth(x).ok()?.ty;
                let v = self.eval(x, inp)?;
                match (op, t) {
                    (UnOp::Not, _) => Some(v ^ 1),
                    (UnOp::BitNot, _) => Some(!v & mask(t.width())),
                    (UnOp::Neg, Ty::Int { hi, .. }) => {
                        let n = to_i128(v, hi, true);
                        Some((n.wrapping_neg() as u128) & mask(hi + 1))
                    }
                    (UnOp::Neg, Ty::Lit(n)) => Some(n.wrapping_neg() as u128),
                    (UnOp::Neg, Ty::Trit) => {
                        Some((to_i128(v, 2, true).wrapping_neg() as u128) & mask(2))
                    }
                    _ => None,
                }
            }
            Expr::Bin(op, x, y) => self.eval_bin(*op, x, y, inp),
            Expr::Index(b, i) => {
                let w = Self::select_width(self.synth(b).ok()?.ty).ok()?;
                let v = self.eval(b, inp)?;
                let idx = self.eval_unsigned(i, inp)?;
                (idx < u128::from(w)).then(|| (v >> idx) & 1)
            }
            Expr::Range(b, h, l) => {
                if h < l {
                    return None;
                }
                let v = self.eval(b, inp)?;
                Some((v >> l) & mask(h - l + 1))
            }
            Expr::Part(b, s, pw, up) => {
                let w = u128::from(Self::select_width(self.synth(b).ok()?.ty).ok()?);
                let v = self.eval(b, inp)?;
                let st = self.eval_unsigned(s, inp)?;
                let pw128 = u128::from(*pw);
                let lo = if *up {
                    if st + pw128 > w {
                        return None;
                    }
                    st
                } else {
                    if st >= w || st + 1 < pw128 {
                        return None;
                    }
                    st + 1 - pw128
                };
                Some((v >> lo) & mask(*pw))
            }
            // A14: sığan geniş literal değerini taşır (sentez sığmayanı
            // reddeder).
            Expr::Cast(x, PortTy::Bits(w)) if matches!(&**x, Expr::WideLit(..)) => {
                self.eval(x, inp).map(|v| v & mask(*w))
            }
            Expr::Cast(x, t) => {
                let src = self.synth(x).ok()?.ty;
                let v = self.eval(x, inp)?;
                match (src, t) {
                    // §3.6 "Trit → sayısal (genişleme)": işaretle genişler.
                    (Ty::Trit, PortTy::SInt(b)) => Some(conv(v, 2, true, *b)),
                    (Ty::Int { signed, hi, .. }, PortTy::UInt(b) | PortTy::SInt(b)) => {
                        Some(conv(v, hi, signed, *b))
                    }
                    (Ty::Int { hi, .. }, PortTy::Bits(_)) => Some(v & mask(hi)),
                    (Ty::Int { .. }, PortTy::Bool) => Some(v & 1),
                    (Ty::Bits(w), _) => Some(v & mask(w)),
                    (Ty::Bool, _) => Some(v & 1),
                    // Trit'e dönüşüm geçersiz (§3.6, E2009); Trit'ten yalnız iN.
                    (_, PortTy::Trit) | (Ty::Lit(_) | Ty::Trit, _) => None,
                }
            }
            Expr::Concat(_) => None,
        }
    }

    /// İndeks/başlangıç/kaydırma miktarı: işaretsiz değer.
    fn eval_unsigned(&self, e: &Expr, inp: &[u128]) -> Option<u128> {
        match self.synth(e).ok()?.ty {
            Ty::Lit(v) => (v >= 0).then_some(v as u128),
            Ty::Int { signed: false, .. } => self.eval(e, inp),
            _ => None,
        }
    }

    /// İşleneni `n` bite dönüştürür: literal ikiye tümleyenle, tam sayı
    /// kendi işaretiyle.
    fn operand(&self, e: &Expr, t: Ty, n: u32, inp: &[u128]) -> Option<u128> {
        if let Ty::Lit(v) = t {
            return Some(v as u128 & mask(n));
        }
        let v = self.eval(e, inp)?;
        Some(match t {
            Ty::Lit(_) => return None,
            Ty::Int { signed, hi, .. } => conv(v, hi, signed, n),
            Ty::Bits(w) => conv(v, w, false, n),
            // Trit sayısal değeriyle, işaretle genişler (ADR-0062 Karar 3).
            Ty::Trit => conv(v, 2, true, n),
            Ty::Bool => v & 1,
        })
    }

    fn eval_bin(&self, op: BinOp, x: &Expr, y: &Expr, inp: &[u128]) -> Option<u128> {
        let (tx, ty) = self.synth_sides(op, x, y).ok()?;
        let (tx, ty) = (tx.ty, ty.ty);
        if op.is_arith() || op.is_bitwise() {
            let rt = self.binary(op, tx, ty).ok()?.0;
            // Literal aritmetiğinin değeri tam değerdir (#144).
            if let Ty::Lit(v) = rt {
                return Some(v as u128);
            }
            let n = rt.width();
            let a = self.operand(x, tx, n, inp)?;
            let b = self.operand(y, ty, n, inp)?;
            let signed = matches!(rt, Ty::Int { signed: true, .. });
            return match op {
                BinOp::And => Some(a & b),
                BinOp::Or => Some(a | b),
                BinOp::Xor => Some(a ^ b),
                _ => Self::arith_bits(op, a, b, n, signed),
            }
            .map(|r| r & mask(n));
        }
        if op.is_shift() {
            let w = tx.width();
            let v = self.eval(x, inp)? & mask(w);
            let amt = self.eval_unsigned(y, inp)?;
            let signed = matches!(tx, Ty::Int { signed: true, .. });
            let big = amt >= u128::from(w);
            return Some(match op {
                BinOp::Shl if big => 0,
                BinOp::Shl => (v << amt) & mask(w),
                BinOp::Shr if !signed && big => 0,
                BinOp::Shr if !signed => v >> amt,
                _ => {
                    let s = to_i128(v, w, true);
                    let sh = if big { 127 } else { amt as u32 };
                    ((s >> sh) as u128) & mask(w)
                }
            });
        }
        // Karşılaştırma: iki yan aynı doğal genişlikte, işaretliyse işaretli.
        let num = |t: Ty, e: &Expr| -> Option<i128> {
            Some(match t {
                Ty::Lit(n) => n,
                Ty::Int { signed, hi, .. } => to_i128(self.eval(e, inp)?, hi, signed),
                Ty::Trit => to_i128(self.eval(e, inp)?, 2, true),
                _ => self.eval(e, inp)? as i128,
            })
        };
        let a = num(tx, x)?;
        let b = num(ty, y)?;
        let r = match op {
            BinOp::Eq => a == b,
            BinOp::Ne => a != b,
            BinOp::Lt => a < b,
            BinOp::Le => a <= b,
            BinOp::Gt => a > b,
            BinOp::Ge => a >= b,
            _ => unreachable!(),
        };
        Some(u128::from(r))
    }

    // ── Check kipi (§4, §5, ADR-0041) ───────────────────────────────

    /// ADR-0041 itmesi uygulanıyor mu? `e` aritmetik ikili işlemse ve
    /// literal olmayan her işlenen int tipli, hedefle aynı işaretli ve
    /// doğal genişliği hedefe sığıyorsa işlenen tipleri.
    fn push(&self, e: &Expr, signed: bool, w: u32) -> R<Option<u32>> {
        let Expr::Bin(op, x, y) = e else {
            return Ok(None);
        };
        if !op.is_arith() {
            return Ok(None);
        }
        let mut tags = 0;
        let mut lits = Vec::new();
        let mut trits = 0;
        let sides = self.synth_sides(*op, x, y)?;
        for (side, t) in [(x, sides.0), (y, sides.1)] {
            tags |= t.tags;
            match t.ty {
                Ty::Lit(v) => lits.push(v),
                Ty::Trit => trits += 1,
                Ty::Int { signed: s, hi, .. } if s == signed && hi <= w => {
                    if let Expr::Bin(inner, ..) = &**side {
                        if inner.is_arith() && hi < w {
                            tags |= tag::PUSH_NESTED;
                        }
                    }
                }
                _ => return Ok(None),
            }
        }
        // İki yan da literal: itme yok, literal aritmetiği (#144) sentez
        // yolunda tam değerle katlanır; yaprakların hedefe sığması gerekmez.
        if lits.len() == 2 {
            return Ok(None);
        }
        // `Trit * iN` iN'dir (§3.3); geniş hedefte çarpım hedef genişliğinde
        // yapılır (ADR-0062 Karar 2: x ve sıfır "çarpımın etkin bağlamında,
        // ADR-0041: max(kendi, hedef)"). Trit'in öteki işlemleri (`Trit *
        // Trit`, `Trit ± Trit` → i3) itilmez: Trit tipi tam sayı hedefe
        // atanmaz, i3 toplamı taşmaz.
        if trits > 0 {
            if *op != BinOp::Mul || trits != 1 || !lits.is_empty() || !signed {
                return Ok(None);
            }
            return Ok(Some(tags | tag::TRIT_MUL_WRAP));
        }
        if lits.iter().any(|&v| !fits(v, w, signed)) {
            return Err(Reject::Invalid("E2010"));
        }
        if *op == BinOp::Sub && !signed {
            tags |= tag::UNSIGNED_SUB;
        }
        if op.is_div() && signed {
            tags |= tag::SIGNED_DIV;
        }
        Ok(Some(tags))
    }

    /// `target` tipine atanan `e` geçerli mi (§5, ADR-0041); varsayım
    /// etiketleri.
    pub fn check(&self, e: &Expr, target: PortTy) -> R<u32> {
        let tags = self.check_tags(e, target)?;
        let cut = match target {
            PortTy::UInt(w) | PortTy::SInt(w) => self.literal_div_cut(e, w),
            PortTy::Bool | PortTy::Bits(_) | PortTy::Trit => self.literal_div_cut(e, u32::MAX),
        };
        Ok(if cut { tags | tag::DIV_CUT } else { tags })
    }

    /// `e`'nin sonucunun yalnız `room` biti okunuyor: içinde işleneni
    /// bölmenin genişliğinden geniş bir `/` ya da `%` var mı? §4: literal
    /// karşı yanın tipini alır, bölmenin aralığı o yanın aralığıdır; §3.3
    /// ve ADR-0025: aralıktan genişliği, sonucun girdiği yer seçer. İki yanı
    /// da literal olmayan bölmede yalnız bağlamın kesmesi sorulur,
    /// kesişiminki `int_arith`'te işaretlenir (ADR-0200). Aritmetik ve bit işlemi, `-x` ve `~x` işlenenlerini kendi
    /// genişliğinde okur; başka her biçim işleneninin tam değerini.
    fn literal_div_cut(&self, e: &Expr, room: u32) -> bool {
        let hi = |x: &Expr| match self.synth(x) {
            Ok(Typed {
                ty: Ty::Int { hi, .. },
                ..
            }) => Some(hi),
            _ => None,
        };
        let is_lit = |x: &Expr| {
            inverts_literal(x) || matches!(self.synth(x), Ok(Typed { ty: Ty::Lit(_), .. }))
        };
        let natural = hi(e).unwrap_or(u32::MAX);
        let own = room.min(natural);
        match e {
            Expr::Port(_) | Expr::Lit(..) | Expr::WideLit(..) => false,
            Expr::Name(_, b) => self.literal_div_cut(b, u32::MAX),
            Expr::Un(op, x) => {
                let inner = if *op == UnOp::Not { u32::MAX } else { own };
                self.literal_div_cut(x, inner)
            }
            Expr::Bin(op, x, y) => {
                let here = op.is_div()
                    && [(x, y), (y, x)].into_iter().any(|(a, l)| {
                        (is_lit(l) || own < natural) && hi(a).is_some_and(|n| n > own)
                    });
                let passes = op.is_arith() || op.is_bitwise();
                let inner = if passes { own } else { u32::MAX };
                here || self.literal_div_cut(x, inner) || self.literal_div_cut(y, inner)
            }
            Expr::Index(b, i) => {
                self.literal_div_cut(b, u32::MAX) || self.literal_div_cut(i, u32::MAX)
            }
            Expr::Part(b, s, ..) => {
                self.literal_div_cut(b, u32::MAX) || self.literal_div_cut(s, u32::MAX)
            }
            Expr::Range(b, ..) | Expr::Cast(b, _) => self.literal_div_cut(b, u32::MAX),
            Expr::Concat(parts) => parts.iter().any(|p| self.literal_div_cut(p, u32::MAX)),
        }
    }

    fn check_tags(&self, e: &Expr, target: PortTy) -> R<u32> {
        match target {
            // §4: literal Trit'e uyarlanır, {-1, 0, +1} dışı E2011; §5
            // `(IntLit, ... | Trit)`.
            PortTy::Trit => match self.synth(e)? {
                Typed { ty: Ty::Trit, tags } => Ok(tags),
                Typed {
                    ty: Ty::Lit(v),
                    tags,
                } if is_trit_value(v) => Ok(tags),
                Typed { ty: Ty::Lit(_), .. } => Err(Reject::Invalid("E2011")),
                _ => Err(Reject::Invalid("E2003")),
            },
            PortTy::Bool => match self.synth(e)? {
                Typed { ty: Ty::Bool, tags } => Ok(tags),
                _ => Err(Reject::Invalid("E2003")),
            },
            PortTy::Bits(w) => match self.synth(e)? {
                Typed {
                    ty: Ty::Bits(x),
                    tags,
                } if x == w => Ok(tags),
                Typed {
                    ty: Ty::Bits(_), ..
                } => Err(Reject::Invalid("E2001")),
                _ => Err(Reject::Invalid("E2003")),
            },
            PortTy::UInt(w) | PortTy::SInt(w) => {
                let signed = target.signed();
                if let Some(tags) = self.push(e, signed, w)? {
                    return Ok(tags);
                }
                let t = self.synth(e)?;
                match t.ty {
                    Ty::Int { signed: s, .. } if s != signed => Err(Reject::Invalid("E2002")),
                    Ty::Int { lo, .. } if w < lo => Err(Reject::Invalid("E2001")),
                    Ty::Int { .. } => Ok(t.tags),
                    Ty::Lit(v) if fits(v, w, signed) => Ok(t.tags),
                    Ty::Lit(_) => Err(Reject::Invalid("E2010")),
                    _ => Err(Reject::Invalid("E2003")),
                }
            }
        }
    }

    /// `target`'e atanmış `e`'nin değeri (`check` geçerli dediyse).
    pub fn eval_check(&self, e: &Expr, target: PortTy, inp: &[u128]) -> Option<u128> {
        match target {
            PortTy::Bool | PortTy::Bits(_) | PortTy::Trit => self.eval(e, inp),
            PortTy::UInt(w) | PortTy::SInt(w) => {
                let signed = target.signed();
                if let Ok(Some(_)) = self.push(e, signed, w) {
                    let Expr::Bin(op, x, y) = e else {
                        unreachable!()
                    };
                    let (tx, ty) = self.synth_sides(*op, x, y).ok()?;
                    let a = self.operand(x, tx.ty, w, inp)?;
                    let b = self.operand(y, ty.ty, w, inp)?;
                    return Self::arith_bits(*op, a, b, w, signed);
                }
                let t = self.synth(e).ok()?.ty;
                let v = self.eval(e, inp)?;
                Some(match t {
                    Ty::Int { signed: s, hi, .. } => conv(v, hi, s, w),
                    _ => v & mask(w),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{Expr as E, LitFmt};

    fn p(k: usize) -> E {
        E::Port(k)
    }

    fn lit(v: i128) -> E {
        E::Lit(v, LitFmt::Dec)
    }

    const PORTS: &[PortTy] = &[
        PortTy::UInt(8),  // 0: a
        PortTy::UInt(8),  // 1: b
        PortTy::UInt(16), // 2
        PortTy::SInt(8),  // 3
        PortTy::Bits(8),  // 4
        PortTy::Bool,     // 5
        PortTy::UInt(3),  // 6
        PortTy::UInt(4),  // 7
    ];

    fn m() -> Model<'static> {
        Model { ports: PORTS }
    }

    fn ty(e: &E) -> Result<Ty, Reject> {
        m().synth(e).map(|t| t.ty)
    }

    /// type-inference.md §10 test vektörleri.
    #[test]
    fn spec_section_10_vectors() {
        assert_eq!(ty(&lit(42)), Ok(Ty::Lit(42)));
        let add = E::bin(BinOp::Add, p(0), p(1));
        assert_eq!(ty(&add).unwrap().natural(), Some(PortTy::UInt(9)));
        let mul = E::bin(BinOp::Mul, p(0), p(1));
        assert_eq!(ty(&mul).unwrap().natural(), Some(PortTy::UInt(16)));
        let and = E::bin(BinOp::And, p(0), p(1));
        assert_eq!(ty(&and), Ok(Ty::int(false, 8)));
        assert_eq!(ty(&E::bin(BinOp::Eq, p(0), p(1))), Ok(Ty::Bool));
        assert_eq!(ty(&E::un(UnOp::Not, p(5))), Ok(Ty::Bool));
        assert_eq!(ty(&E::un(UnOp::BitNot, p(0))), Ok(Ty::int(false, 8)));
        assert_eq!(ty(&E::un(UnOp::Neg, p(3))), Ok(Ty::int(true, 9)));
        assert_eq!(
            ty(&E::Index(Box::new(p(0)), Box::new(lit(3)))),
            Ok(Ty::Bool)
        );
        assert_eq!(ty(&E::Range(Box::new(p(0)), 7, 4)), Ok(Ty::Bits(4)));
        assert_eq!(ty(&E::cast(p(0), PortTy::UInt(16))), Ok(Ty::int(false, 16)));
        // Hatalar
        assert_eq!(
            ty(&E::bin(BinOp::Add, p(0), p(2))),
            Err(Reject::Invalid("E2001"))
        );
        assert_eq!(
            ty(&E::bin(BinOp::Add, p(0), p(3))),
            Err(Reject::Invalid("E2002"))
        );
        assert_eq!(
            ty(&E::bin(BinOp::Add, p(4), p(4))),
            Err(Reject::Invalid("E2004"))
        );
        assert_eq!(
            ty(&E::Index(Box::new(p(0)), Box::new(lit(9)))),
            Err(Reject::Invalid("E2006"))
        );
    }

    /// ADR-0025: u16 + (u16 * u16 → [16, 32]) 16'da buluşur.
    #[test]
    fn flex_ranges_meet_by_intersection() {
        let mul = E::bin(BinOp::Mul, p(2), p(2));
        assert_eq!(
            ty(&mul),
            Ok(Ty::Int {
                signed: false,
                lo: 16,
                hi: 32
            })
        );
        let sum = E::bin(BinOp::Add, p(2), mul);
        assert_eq!(
            ty(&sum),
            Ok(Ty::Int {
                signed: false,
                lo: 16,
                hi: 17
            })
        );
    }

    /// ADR-0106: farklı doğal genişlikte karşılaştırma E2031; literal
    /// geniş yanın doğal genişliğinde (c + d < 300 doğru okunur).
    #[test]
    fn comparison_width_rules() {
        let b1 = E::bin(BinOp::Add, p(6), lit(1));
        assert_eq!(
            ty(&E::bin(BinOp::Eq, p(6), b1)),
            Err(Reject::Invalid("E2031"))
        );
        let cd = E::bin(BinOp::Add, p(0), p(1));
        let lt = E::bin(BinOp::Lt, cd, lit(300));
        assert_eq!(ty(&lt), Ok(Ty::Bool));
        // 250 + 11 = 261 < 300: doğru
        let mut inp = vec![0u128; PORTS.len()];
        inp[0] = 250;
        inp[1] = 11;
        assert_eq!(m().eval(&lt, &inp), Some(1));
    }

    /// ADR-0106 §6: `a << 4` u8'dir (a = 255 → 240), `~a` u8'dir (0 → 255),
    /// daha geniş hedefe atanınca da.
    #[test]
    fn self_sized_operands_in_a_wider_target() {
        let mut inp = vec![0u128; PORTS.len()];
        inp[0] = 255;
        let sh = E::bin(BinOp::Shl, p(0), lit(4));
        assert_eq!(m().eval_check(&sh, PortTy::UInt(12), &inp), Some(240));
        inp[0] = 0;
        let not = E::bin(BinOp::Add, E::un(UnOp::BitNot, p(0)), lit(0));
        assert_eq!(m().check(&not, PortTy::UInt(12)), Ok(0));
        assert_eq!(m().eval_check(&not, PortTy::UInt(12), &inp), Some(255));
    }

    /// ADR-0041: `let c : u10 = a + b` hedefte toplar; aynı ifadenin
    /// doğal değeri (u9) genişletilince de aynı. İşaretsiz çıkarmada
    /// itme sonucu değiştirir (A3).
    #[test]
    fn check_mode_push() {
        let mut inp = vec![0u128; PORTS.len()];
        inp[0] = 0;
        inp[1] = 1;
        let sub = E::bin(BinOp::Sub, p(0), p(1));
        assert_eq!(m().eval(&sub, &inp), Some(511));
        assert_eq!(m().eval_check(&sub, PortTy::UInt(9), &inp), Some(511));
        assert_eq!(m().eval_check(&sub, PortTy::UInt(10), &inp), Some(1023));
        let t = m().check(&sub, PortTy::UInt(10)).unwrap();
        assert_ne!(t & tag::UNSIGNED_SUB, 0);
        // a8 + u16 synth'te E2001, u16 hedefte itme geçerli kılar.
        let mixed = E::bin(BinOp::Add, p(0), p(2));
        assert_eq!(m().check(&mixed, PortTy::UInt(16)), Ok(0));
    }

    /// ADR-0106 §4: bileşik değerden seçim doğal genişlikte.
    #[test]
    fn select_of_a_sum_reads_the_carry() {
        let mut inp = vec![0u128; PORTS.len()];
        inp[0] = 200;
        inp[1] = 100;
        let sum = E::bin(BinOp::Add, p(0), p(1));
        let carry = E::Index(Box::new(sum.clone()), Box::new(lit(8)));
        assert_eq!(m().eval(&carry, &inp), Some(1));
        let hi = E::Range(Box::new(sum), 8, 5);
        assert_eq!(m().eval(&hi, &inp), Some(300 >> 5));
    }

    #[test]
    fn signed_shift_and_cast() {
        let mut inp = vec![0u128; PORTS.len()];
        inp[3] = 0x80; // -128
        let sh = E::bin(BinOp::Shr, p(3), lit(2));
        assert_eq!(m().eval(&sh, &inp), Some(0xE0));
        let wide = E::cast(p(3), PortTy::SInt(12));
        assert_eq!(m().eval(&wide, &inp), Some(0xF80));
        let u = E::cast(p(3), PortTy::UInt(8));
        assert_eq!(m().eval(&u, &inp), Some(0x80));
    }

    /// const-eval.md §1, §4 (#144): literal aritmetiği tam değer; `/` ve
    /// `%` sıfıra doğru; bölen 0 E2023; sonuç karşı yanın ya da hedefin
    /// tipine sığmalı (E2010).
    #[test]
    fn literal_arithmetic_is_exact_and_must_fit() {
        let div = E::bin(BinOp::Div, lit(7), lit(3));
        assert_eq!(ty(&div), Ok(Ty::Lit(2)));
        assert_eq!(ty(&E::bin(BinOp::Rem, lit(5), lit(3))), Ok(Ty::Lit(2)));
        let neg9 = E::un(UnOp::Neg, lit(9));
        assert_eq!(
            ty(&E::bin(BinOp::Div, neg9.clone(), lit(2))),
            Ok(Ty::Lit(-4))
        );
        assert_eq!(ty(&E::bin(BinOp::Rem, neg9, lit(4))), Ok(Ty::Lit(-1)));
        let wide = E::bin(BinOp::Div, E::bin(BinOp::Mul, lit(100), lit(3)), lit(150));
        assert_eq!(ty(&wide), Ok(Ty::Lit(2)));
        assert_eq!(
            ty(&E::bin(
                BinOp::Div,
                lit(1),
                E::bin(BinOp::Sub, lit(2), lit(2))
            )),
            Err(Reject::Invalid("E2023"))
        );
        assert_eq!(m().check(&div, PortTy::UInt(2)), Ok(0));
        let seven = E::bin(BinOp::Add, lit(5), lit(2));
        assert_eq!(
            m().check(&seven, PortTy::UInt(2)),
            Err(Reject::Invalid("E2010"))
        );
        // p6 : u3; 7 / 3 u3'e uyarlanır.
        let mut inp = vec![0u128; PORTS.len()];
        inp[6] = 2;
        let eq = E::bin(BinOp::Eq, p(6), div.clone());
        assert_eq!(m().eval(&eq, &inp), Some(1));
        let out = E::bin(BinOp::Add, p(6), E::bin(BinOp::Add, lit(6), lit(2)));
        assert_eq!(ty(&out), Err(Reject::Invalid("E2010")));
    }

    /// §3.3: `/` ve `%` genişlemez; çalışma zamanında bölen 0 ve
    /// `iN::MIN / -1` x'tir (karşılaştırılmaz). İşaretli: A13.
    #[test]
    fn runtime_division_and_remainder() {
        let mut inp = vec![0u128; PORTS.len()];
        inp[0] = 200;
        inp[1] = 7;
        let div = E::bin(BinOp::Div, p(0), p(1));
        let rem = E::bin(BinOp::Rem, p(0), p(1));
        assert_eq!(ty(&div), Ok(Ty::int(false, 8)));
        assert_eq!(m().eval(&div, &inp), Some(28));
        assert_eq!(m().eval(&rem, &inp), Some(4));
        inp[1] = 0;
        assert_eq!(m().eval(&div, &inp), None);
        assert_eq!(m().eval(&rem, &inp), None);
        // p3 : i8. -7 / 2 = -3, -7 % 2 = -1; -128 / -1 i8'e sığmaz,
        // karşılaştırılmaz (#122).
        let sdiv = E::bin(BinOp::Div, p(3), lit(2));
        let srem = E::bin(BinOp::Rem, p(3), lit(2));
        inp[3] = (-7i128 as u128) & 0xFF;
        assert_eq!(m().eval(&sdiv, &inp), Some(0xFD));
        assert_eq!(m().eval(&srem, &inp), Some(0xFF));
        let t = m().synth(&sdiv).unwrap().tags;
        assert_ne!(t & tag::SIGNED_DIV, 0);
        inp[3] = 0x80;
        let min = E::bin(BinOp::Div, p(3), E::un(UnOp::Neg, lit(1)));
        assert_eq!(m().eval(&min, &inp), None);
        assert_eq!(
            m().eval(&E::bin(BinOp::Rem, p(3), E::un(UnOp::Neg, lit(1))), &inp),
            Some(0)
        );
        // ADR-0041: check kipinde i12 hedefte işlem i12'de: -128 / -1 = 128.
        assert_eq!(m().eval_check(&min, PortTy::SInt(12), &inp), Some(128));
    }

    #[test]
    fn variable_part_select_out_of_range_is_x() {
        let mut inp = vec![0u128; PORTS.len()];
        let part = E::Part(Box::new(p(0)), Box::new(p(7)), 4, true);
        inp[7] = 4;
        inp[0] = 0xA5;
        assert_eq!(m().eval(&part, &inp), Some(0xA));
        inp[7] = 5;
        assert_eq!(m().eval(&part, &inp), None);
    }

    /// ADR-0112: `tag::DIV_CUT` W2015'in koşuludur: bölmenin işleneni
    /// kesişimin üst ucundan geniş (§3.3, ADR-0025). İtilen bölme (check
    /// kipi, ADR-0041) ve literal işlenen kesilmez.
    #[test]
    fn div_cut_marks_an_operand_wider_than_the_division() {
        let cut = |e: &E, t: PortTy| m().check(e, t).unwrap() & tag::DIV_CUT != 0;
        let prod = E::bin(BinOp::Mul, p(0), p(1)); // u8..u16
        let sum = E::bin(BinOp::Add, p(0), p(1)); // u8..u9
                                                  // `a * b / a`: 8 bitte bölme, çarpım 16 bitten kesilir.
        assert!(cut(
            &E::bin(BinOp::Div, prod.clone(), p(0)),
            PortTy::UInt(8)
        ));
        // `%` de; bölen tarafı da.
        assert!(cut(&E::bin(BinOp::Rem, sum.clone(), p(0)), PortTy::UInt(8)));
        assert!(cut(&E::bin(BinOp::Div, p(0), sum.clone()), PortTy::UInt(8)));
        // #150: `a * b / a + b` (u9): üstteki `+` itilir, bölme itilmez.
        let issue = E::bin(BinOp::Add, E::bin(BinOp::Div, prod.clone(), p(0)), p(1));
        assert!(cut(&issue, PortTy::UInt(9)));
        // İtilen bölme: `(a + b) / a` u9 hedefte 9 bitte, kesilmez.
        assert!(!cut(
            &E::bin(BinOp::Div, sum.clone(), p(0)),
            PortTy::UInt(9)
        ));
        // Atom ve literal işlenen.
        assert!(!cut(&E::bin(BinOp::Div, p(0), p(1)), PortTy::UInt(8)));
        assert!(!cut(
            &E::bin(BinOp::Div, sum.clone(), lit(3)),
            PortTy::UInt(9)
        ));
        // ADR-0196: öteki işlenen literalse genişliği sonucun yeri seçer.
        let third = E::bin(BinOp::Div, sum.clone(), lit(3));
        assert!(cut(&third, PortTy::UInt(8)));
        assert!(cut(
            &E::bin(BinOp::Rem, lit(200), sum.clone()),
            PortTy::UInt(8)
        ));
        assert!(cut(&E::bin(BinOp::Div, prod, lit(3)), PortTy::UInt(9)));
        let masked = E::bin(BinOp::And, third.clone(), p(0));
        assert!(cut(&masked, PortTy::UInt(16)));
        assert!(cut(&E::bin(BinOp::Shr, masked, lit(1)), PortTy::UInt(8)));
        // ADR-0200: iki yan da bölmenin ortak genişliğinden dar bir yerde
        // bölünüyorsa ikisi de kesilir, literal olmasa da.
        let both = E::bin(BinOp::Div, sum.clone(), sum.clone());
        assert!(cut(&both, PortTy::UInt(8)));
        assert!(!cut(&both, PortTy::UInt(9)));
        // Kaydırma ve dönüşüm sol yanı doğal genişliğinde okur.
        assert!(!cut(
            &E::bin(BinOp::Shr, third.clone(), lit(1)),
            PortTy::UInt(8)
        ));
        assert!(!cut(
            &E::Cast(Box::new(third), PortTy::UInt(8)),
            PortTy::UInt(8)
        ));
        // DIV_CUT bir varsayım değil: rapor listesinde yok.
        assert!(ASSUMPTIONS.iter().all(|(t, ..)| *t != tag::DIV_CUT));
    }
}
