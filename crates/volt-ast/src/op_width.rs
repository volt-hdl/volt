//! Bir işlemin SV'de hesaplandığı genişlik (type-inference.md §3.3, §4;
//! ADR-0025, ADR-0041, ADR-0106), tek yerde.
//!
//! SV üreticisi işlemi bu genişlikte yazar, tip denetimi bir literalin
//! orada kesilip kesilmediğini sorar (#786, #793, ADR-0197). İkisi ayrı
//! hesaplarken bir Trit çarpımının yanında ayrıştılar (#794): denetim 8 bit
//! derken üretici 9 bit yazıyordu. Kural burada, okuyanın bildiği olgular
//! (adların, sabitlerin ve Trit'in genişliği) [`WidthFacts`]'tedir.

use crate::const_eval::MAX_WIDTH;
use crate::{BinOp, Expr, ExprKind, Idx, MatchArmBody, SourceFile, UnOp};

/// Bir işlemin yapıldığı genişlik ve işaret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Width {
    pub width: u32,
    pub signed: bool,
}

/// Tam sayı ifadesinin genişlik aralığı `lo..=hi` (ADR-0025); somut tipte
/// `lo == hi`. Üst uç doğal genişliktir, alt uç işlemin en az kaç bitte
/// yapıldığı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidthRange {
    pub signed: bool,
    pub lo: u32,
    pub hi: u32,
}

impl WidthRange {
    pub fn exact(w: Width) -> Self {
        WidthRange {
            signed: w.signed,
            lo: w.width,
            hi: w.width,
        }
    }

    /// Doğal genişlik (üst uç).
    pub fn natural(self) -> Width {
        Width {
            width: self.hi,
            signed: self.signed,
        }
    }

    /// İki aralığın ortak kısmı; işaret farkı ya da boş kesişim `None`
    /// (tip denetimi orada zaten hata verir).
    pub fn meet(self, other: WidthRange) -> Option<WidthRange> {
        let lo = self.lo.max(other.lo);
        let hi = self.hi.min(other.hi);
        (self.signed == other.signed && lo <= hi).then_some(WidthRange {
            signed: self.signed,
            lo,
            hi,
        })
    }
}

/// Genişlik kuralının okuyandan istediği olgular.
pub trait WidthFacts<'a> {
    fn ast(&self) -> &'a SourceFile;

    /// Aralığı biçiminden değil başka yerden bilinen ifade: toplu sabitin
    /// yaprağı, Trit aritmetiği (ADR-0145). `Some(None)`: aralığı yok.
    fn given_range(&mut self, e: Idx<Expr>) -> Option<Option<WidthRange>>;

    /// İşlem olmayan ifadenin (ad, seçim, dönüşüm, çağrı...) aralığı;
    /// soneksiz literalin yoktur.
    fn leaf_range(&mut self, e: Idx<Expr>) -> Option<WidthRange>;

    /// Aralığı olmayan ifadenin kaba genişliği.
    fn rough_width(&mut self, e: Idx<Expr>) -> Option<Width>;

    /// Literal olarak yazılan yaprak: değeri genişliğe bağlı değildir.
    fn is_written_as_literal(&self, e: Idx<Expr>) -> bool;

    /// `Trit × iN` çarpımı.
    fn is_trit_product(&self, e: Idx<Expr>) -> bool;

    /// Değeri derleme zamanında hesaplanan ifade.
    fn is_folded(&self, e: Idx<Expr>) -> bool;

    /// Karşı işlenenin genişliğine uyan işlenen: literal ya da sabit.
    fn adapts(&self, e: Idx<Expr>) -> bool;
}

/// Koşullu ifadenin değer kolları: `if`'in iki dalı ya da `match`
/// ifadesinin ifade gövdeli kolları, yazıldıkları sırayla; başka ifade
/// `None`. type-inference.md §3.9 (ADR-0083): match ifadesi çok kollu `if`
/// ifadesidir, genişlik davranışı ayrışmaz (#215). Blok gövdeli kol
/// gramerde ifade konumunda yoktur (E0001), atlanır.
pub fn value_arms(kind: &ExprKind) -> Option<Vec<Idx<Expr>>> {
    if let ExprKind::If {
        then_expr,
        else_expr,
        ..
    } = kind
    {
        return Some(vec![*then_expr, *else_expr]);
    }
    let ExprKind::Match { arms, .. } = kind else {
        return None;
    };
    Some(
        arms.iter()
            .filter_map(|a| match a.body {
                MatchArmBody::Expr(e) => Some(e),
                MatchArmBody::Block(_) => None,
            })
            .collect(),
    )
}

pub fn is_arith(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
    )
}

pub fn is_bitwise(op: BinOp) -> bool {
    matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor)
}

/// `hi` bitlik işlenenlerin `op` sonucunu tutan genişlik: toplama ve
/// çıkarma 1 bit, çarpma iki kat genişler; bölme, kalan ve bit işlemi
/// genişlemez.
pub fn result_width(op: BinOp, hi: u32) -> u32 {
    let natural = if matches!(op, BinOp::Add | BinOp::Sub) {
        hi.saturating_add(1)
    } else if op == BinOp::Mul {
        hi.saturating_mul(2)
    } else {
        hi
    };
    natural.min(MAX_WIDTH)
}

/// İfadenin genişlik aralığı. Aritmetik ve bit işleminde işlenenlerin ortak
/// aralığı, sonucun üst ucu [`result_width`]; `~` ve kaydırma sol
/// işlenenin, karşılaştırma ve mantıksal işleç 1 bit.
pub fn int_range<'a, F: WidthFacts<'a>>(f: &mut F, e: Idx<Expr>) -> Option<WidthRange> {
    if let Some(given) = f.given_range(e) {
        return given;
    }
    let ast = f.ast();
    let kind = &ast.exprs[e].kind;
    if let ExprKind::Binary { op, lhs, rhs } = kind {
        if is_arith(*op) || is_bitwise(*op) {
            // Soneksiz literalin genişliği yok, karşı yana uyar.
            let common = match (int_range(f, *lhs), int_range(f, *rhs)) {
                (Some(l), Some(r)) => l.meet(r),
                (l, r) => l.or(r),
            }?;
            return Some(WidthRange {
                hi: result_width(*op, common.hi),
                ..common
            });
        }
        if matches!(op, BinOp::Shl | BinOp::Shr) {
            return int_range(f, *lhs);
        }
        return Some(WidthRange::exact(Width {
            width: 1,
            signed: false,
        }));
    }
    if let ExprKind::Unary { op, operand } = kind {
        if *op == UnOp::BitNot {
            return int_range(f, *operand);
        }
        if *op == UnOp::Neg {
            // `-x` somut `i(N+1)`dir; işaretsiz işlenen E2002 almıştır.
            let r = int_range(f, *operand)?;
            return r.signed.then(|| {
                WidthRange::exact(Width {
                    width: result_width(BinOp::Sub, r.hi),
                    signed: true,
                })
            });
        }
    }
    // Literal kol aralık vermez, öteki kolların aralıkları kesişir (§3.7,
    // §3.9).
    if let Some(arms) = value_arms(kind) {
        let ranges: Vec<WidthRange> = arms.into_iter().filter_map(|a| int_range(f, a)).collect();
        let (first, rest) = ranges.split_first()?;
        return rest.iter().try_fold(*first, |r, &o| r.meet(o));
    }
    f.leaf_range(e)
}

/// İfadenin doğal genişliği; aralığı yoksa kaba genişliği.
pub fn natural_width<'a, F: WidthFacts<'a>>(f: &mut F, e: Idx<Expr>) -> Option<Width> {
    match int_range(f, e) {
        Some(r) => Some(r.natural()),
        None => f.rough_width(e),
    }
}

/// Aritmetik ya da bit işleminin yapıldığı genişlik: işlenenlerin ortak
/// aralığının alt ucu ile bağlamın genişi; işaret ifadenin kendisinden
/// (ADR-0041).
pub fn operation_width<'a, F: WidthFacts<'a>>(
    f: &mut F,
    e: Idx<Expr>,
    ctx: Option<Width>,
) -> Option<Width> {
    let own = match int_range(f, e) {
        Some(r) => Some(Width {
            width: r.lo,
            signed: r.signed,
        }),
        None => f.rough_width(e),
    };
    match (own, ctx) {
        (Some(own), Some(c)) => Some(Width {
            width: own.width.max(c.width),
            signed: own.signed,
        }),
        (own, c) => own.or(c),
    }
}

/// Karşılaştırmanın yapıldığı genişlik (ADR-0106): iki yanın doğal
/// genişliği. Farklıysalar biri sabittir (E2031): geniş yan sabitse dar
/// yanınki (`r == LIMIT - 1`), dar yan sabitse geniş yanınki. Literal yan
/// karşısınınkine uyar (`a + b == 5` 9 bitte). `is_constant`, geniş yana
/// sorulur.
pub fn comparison_width<'a, F: WidthFacts<'a>>(
    f: &mut F,
    lhs: Idx<Expr>,
    rhs: Idx<Expr>,
    is_constant: impl FnOnce(&mut F, Idx<Expr>) -> bool,
) -> Option<Width> {
    let (l, r) = match (int_range(f, lhs), int_range(f, rhs)) {
        (Some(l), Some(r)) => (l, r),
        (l, r) => return l.or(r).map(WidthRange::natural),
    };
    if l.hi == r.hi {
        return Some(l.natural());
    }
    let (wide, wide_range, narrow_range) = if l.hi > r.hi {
        (lhs, l, r)
    } else {
        (rhs, r, l)
    };
    Some(if is_constant(f, wide) {
        narrow_range.natural()
    } else {
        wide_range.natural()
    })
}

/// Check kipinde itme (ADR-0041): hedefe yazılan aritmetik işlem hedefin
/// genişliğinde yapılır mı? Literal olmayan her işleneni hedefle aynı
/// işaretli ve doğal genişliği hedefe sığıyorsa. Literal hedefin tipini alır.
pub fn is_pushed<'a, F: WidthFacts<'a>>(
    f: &mut F,
    e: Idx<Expr>,
    target: Width,
    is_literal: impl Fn(&F, Idx<Expr>) -> bool,
) -> bool {
    let ExprKind::Binary { op, lhs, rhs } = f.ast().exprs[e].kind else {
        return false;
    };
    is_arith(op)
        && [lhs, rhs].into_iter().all(|o| {
            is_literal(f, o)
                || natural_width(f, o)
                    .is_some_and(|w| w.signed == target.signed && w.width <= target.width)
        })
}

/// `as`'ın işleneninin yazıldığı genişlik (#117): değeri genişliğe bağlı
/// işlenen doğal genişliğinde; bağlı olmayan kaba genişliğinde, boyut
/// dönüşümü bağlamı hedefe genişletir. Kaba genişlik hedefe eşitse doğal
/// genişlik: `(x + y) as i25` (x, y : i25) i26'dan daraltmadır. Bölme
/// işleneninin her bitini okur: kaba genişlik onu kesiyorsa işlenen doğal
/// genişliğindedir (`((a + b) / 3) as u7`, #792).
pub fn cast_source_width<'a, F: WidthFacts<'a>>(
    f: &mut F,
    operand: Idx<Expr>,
    natural: Option<Width>,
    target: Width,
) -> Option<Width> {
    match f.rough_width(operand) {
        Some(r) if keeps_rough_width(f, operand, r.width, target.width) => Some(r),
        _ => natural,
    }
}

/// [`cast_source_width`]'in seçimi: `rough` bitlik işlenen, `target` bitlik
/// `as`'ın altında kaba genişliğinde mi yazılıyor? Öyleyse boyut dönüşümü
/// onu ikisinin genişinde hesaplar; değilse doğal genişliğinde.
pub fn keeps_rough_width<'a, F: WidthFacts<'a>>(
    f: &mut F,
    operand: Idx<Expr>,
    rough: u32,
    target: u32,
) -> bool {
    rough != target
        && !tree_width_dependent(f, operand)
        && !cuts_a_dividend(f, operand, rough.max(target))
}

/// `width` bitte yazılan ağaçtaki bir bölmenin (`/`, `%`) işleneni, bölmenin
/// kendi genişliğinde tuttuğu bir biti yitiriyor mu (#792). Katlanan ifade
/// değeriyle yazılır, bölmesi yoktur; katlanma yalnız kesen bir bölmenin
/// üstünde sorulur.
fn cuts_a_dividend<'a, F: WidthFacts<'a>>(f: &mut F, e: Idx<Expr>, width: u32) -> bool {
    if is_literal_tree(f.ast(), e) {
        return has_division(f.ast(), e);
    }
    !f.is_written_as_literal(e) && division_loses_a_bit(f, e, width) && !f.is_folded(e)
}

fn division_loses_a_bit<'a, F: WidthFacts<'a>>(f: &mut F, e: Idx<Expr>, width: u32) -> bool {
    let ast = f.ast();
    let kind = &ast.exprs[e].kind;
    if let ExprKind::Binary { op, lhs, rhs } = kind {
        if !is_arith(*op) && !is_bitwise(*op) {
            return false;
        }
        if matches!(op, BinOp::Div | BinOp::Rem) {
            let (Some(own), Some(at)) = (int_range(f, e), operation_width(f, e, None)) else {
                return false;
            };
            // Öteki işlenene sığmayan literal ağacı doğal genişlikte sığar:
            // `((255 ^ 69999) % w) * w` (w : u12) 24 bittedir. Tek literalin
            // sığmayanı E2010 alır.
            if [*lhs, *rhs]
                .into_iter()
                .filter(|&o| !matches!(ast.exprs[o].kind, ExprKind::IntLit { .. }))
                .any(|o| is_literal_tree(ast, o))
            {
                return true;
            }
            let at = at.width.max(width);
            // Aralığı olmayan işlenen literaldir, bölmenin genişliğini alır.
            let read = [*lhs, *rhs]
                .into_iter()
                .map(|o| int_range(f, o).map_or(own.hi, |r| r.hi.min(own.hi)))
                .max();
            if read > Some(at) {
                return true;
            }
        }
        return cuts_a_dividend(f, *lhs, width) || cuts_a_dividend(f, *rhs, width);
    }
    if let ExprKind::Unary { operand, .. } = kind {
        return cuts_a_dividend(f, *operand, width);
    }
    value_arms(kind)
        .unwrap_or_default()
        .into_iter()
        .any(|a| cuts_a_dividend(f, a, width))
}

/// Soneksiz literallerden kurulan ağaç.
fn is_literal_tree(ast: &SourceFile, e: Idx<Expr>) -> bool {
    let kind = &ast.exprs[e].kind;
    if let ExprKind::Binary { op, lhs, rhs } = kind {
        let value = is_arith(*op) || is_bitwise(*op) || matches!(op, BinOp::Shl | BinOp::Shr);
        if !value {
            return false;
        }
        return [*lhs, *rhs].into_iter().all(|o| is_literal_tree(ast, o));
    }
    if let ExprKind::Unary { op, operand } = kind {
        if *op == UnOp::Not {
            return false;
        }
        return is_literal_tree(ast, *operand);
    }
    value_arms(kind).map_or(
        matches!(kind, ExprKind::IntLit { suffix: None, .. }),
        |arms| arms.into_iter().all(|a| is_literal_tree(ast, a)),
    )
}

/// Literal ağacında işlenenlerinin üst bitlerini okuyan bir işlem var mı.
fn has_division(ast: &SourceFile, e: Idx<Expr>) -> bool {
    let kind = &ast.exprs[e].kind;
    if let ExprKind::Binary { op, lhs, rhs } = kind {
        return matches!(op, BinOp::Div | BinOp::Rem | BinOp::Shr)
            || has_division(ast, *lhs)
            || has_division(ast, *rhs);
    }
    if let ExprKind::Unary { operand, .. } = kind {
        return has_division(ast, *operand);
    }
    value_arms(kind)
        .unwrap_or_default()
        .into_iter()
        .any(|a| has_division(ast, a))
}

/// Değeri hesaplandığı genişliğe bağlı mı (#117)? Daha geniş bir SV
/// bağlamında hesaplanınca doğal genişliğindeki değerinin genişletilmişi
/// olmayan işlem: kaydırma ve `~` (ADR-0106 §6), `Trit × iN` (iN'de sarar,
/// ADR-0145 Karar 8), işaretsiz çıkarma (borç doğal genişlikte sarar),
/// işlenenlerinin doğal genişliği farklı aritmetik ve bit işlemi (geniş
/// yan ortak genişliğe kesilir, ADR-0025). Yerel bakar: iç işlenenler
/// kendi bağlamlarında yalıtılır.
pub fn width_dependent<'a, F: WidthFacts<'a>>(f: &mut F, e: Idx<Expr>) -> bool {
    if f.is_written_as_literal(e) {
        return false;
    }
    let ast = f.ast();
    let kind = &ast.exprs[e].kind;
    let ExprKind::Binary { op, lhs, rhs } = kind else {
        return matches!(
            kind,
            ExprKind::Unary {
                op: UnOp::BitNot,
                ..
            }
        ) || value_arms(kind)
            .unwrap_or_default()
            .into_iter()
            .any(|a| width_dependent(f, a));
    };
    if matches!(op, BinOp::Shl | BinOp::Shr) || f.is_trit_product(e) {
        return true;
    }
    if *op == BinOp::Sub && natural_width(f, e).is_some_and(|w| !w.signed) && !f.is_folded(e) {
        return true;
    }
    if !matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul) && !is_bitwise(*op) {
        return false;
    }
    if f.adapts(*lhs) || f.adapts(*rhs) {
        return false;
    }
    match (natural_width(f, *lhs), natural_width(f, *rhs)) {
        (Some(l), Some(r)) => l.width != r.width,
        _ => false,
    }
}

/// [`width_dependent`], bağlamın içeri aktığı ağaç boyunca: aritmetik, bit
/// işlemi ve `-` işlenenlerinde, koşullu ifadenin kollarında; seçim,
/// dönüşüm ve karşılaştırma kendi sınırıdır.
pub fn tree_width_dependent<'a, F: WidthFacts<'a>>(f: &mut F, e: Idx<Expr>) -> bool {
    if f.is_written_as_literal(e) {
        return false;
    }
    if width_dependent(f, e) {
        return true;
    }
    let ast = f.ast();
    let kind = &ast.exprs[e].kind;
    if let ExprKind::Binary { op, lhs, rhs } = kind {
        return (is_arith(*op) || is_bitwise(*op))
            && (tree_width_dependent(f, *lhs) || tree_width_dependent(f, *rhs));
    }
    if let ExprKind::Unary {
        op: UnOp::Neg,
        operand,
    } = kind
    {
        return tree_width_dependent(f, *operand);
    }
    value_arms(kind)
        .unwrap_or_default()
        .into_iter()
        .any(|a| tree_width_dependent(f, a))
}

#[cfg(test)]
mod tests {
    use super::{result_width, Width, WidthRange};
    use crate::const_eval::MAX_WIDTH;
    use crate::BinOp;

    fn range(signed: bool, lo: u32, hi: u32) -> WidthRange {
        WidthRange { signed, lo, hi }
    }

    /// type-inference.md §3.3: `+ -` bir bit, `*` iki kat; ötekiler
    /// genişlemez.
    #[test]
    fn the_result_width_follows_the_operator() {
        for (op, width) in [
            (BinOp::Add, 9),
            (BinOp::Sub, 9),
            (BinOp::Mul, 16),
            (BinOp::Div, 8),
            (BinOp::Rem, 8),
            (BinOp::BitAnd, 8),
            (BinOp::BitOr, 8),
            (BinOp::BitXor, 8),
        ] {
            assert_eq!(result_width(op, 8), width, "{op:?}");
        }
        assert_eq!(result_width(BinOp::Mul, u32::MAX), MAX_WIDTH);
    }

    #[test]
    fn two_ranges_meet_in_their_common_widths() {
        let (sum, wide) = (range(false, 8, 9), range(false, 9, 16));
        assert_eq!(sum.meet(wide), Some(range(false, 9, 9)));
        assert_eq!(sum.meet(range(false, 10, 16)), None);
        assert_eq!(sum.meet(range(true, 8, 9)), None);
        assert_eq!(
            sum.natural(),
            Width {
                width: 9,
                signed: false
            }
        );
    }
}
