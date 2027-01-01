//! Bir ifadenin işlemlerinin hesaplandığı genişlik: kural SV üreticisiyle
//! ortaktır (`volt_ast::op_width`), burada tip denetiminin bildikleriyle
//! sorulur. Kendi hesabı yoktur (#794).

use volt_ast::op_width::{self, Width, WidthFacts, WidthRange};
use volt_ast::{BinOp, Expr, ExprKind, Idx, SourceFile, UnOp};

use super::literal_tree::Walk;
use super::TypeChecker;
use crate::ty::Ty;

/// Bir işlemin yapıldığı genişlik ve işaret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Context {
    pub(super) signed: bool,
    pub(super) width: u32,
}

impl From<Width> for Context {
    fn from(w: Width) -> Self {
        Context {
            signed: w.signed,
            width: w.width,
        }
    }
}

impl From<Context> for Width {
    fn from(c: Context) -> Self {
        Width {
            width: c.width,
            signed: c.signed,
        }
    }
}

impl Context {
    /// Bu genişlikte yazılabilen değerler; 127 bitin üstünde `None`
    /// (`i128`'in tuttuğu her değer sığar, işaretsizde negatif olmayanlar).
    pub(super) fn range(self) -> Option<(i128, i128)> {
        if self.width == 0 || self.width > 127 {
            return None;
        }
        Some(if self.signed {
            let max = i128::MAX >> (128 - self.width);
            (!max, max)
        } else {
            (0, i128::MAX >> (127 - self.width))
        })
    }

    /// İletide gösterilen aralık; 128 bitin üstü 128 bitinkiyle.
    pub(super) fn bounds(self) -> (i128, u128) {
        let unused = 128 - self.width.clamp(1, 128);
        if self.signed {
            (i128::MIN >> unused, i128::MAX.unsigned_abs() >> unused)
        } else {
            (0, u128::MAX >> unused)
        }
    }

    pub(super) fn holds(self, value: i128) -> bool {
        match self.range() {
            Some((min, max)) => (min..=max).contains(&value),
            None => self.signed || value >= 0,
        }
    }

    /// Aralık bu genişliğe sığıyorsa kendisi, sığmıyorsa (kesilir)
    /// genişliğin bütün aralığı.
    pub(super) fn kept(self, range: (i128, i128)) -> Option<(i128, i128)> {
        if self.holds(range.0) && self.holds(range.1) {
            Some(range)
        } else {
            self.range()
        }
    }

    /// `~value`: işaretsizde `2^N - 1 - value`, işaretlide `-1 - value`
    /// (ADR-0197 Karar 4). `i128`'in tutmadığı sonuç en büyük değeriyle.
    pub(super) fn inverted(self, value: i128) -> i128 {
        if self.signed {
            return !value;
        }
        self.range()
            .map_or(i128::MAX, |(_, max)| max.saturating_sub(value))
    }

    /// Sığmayan `value`'nun iletide gösterilen kesilmişi. 127 bitin üstünde
    /// `i128`'in sığmayan değeri negatiftir ([`Self::holds`]).
    pub(super) fn shown_cut(self, value: i128) -> String {
        if self.range().is_none() {
            return format!("2^{} - {}", self.width, value.unsigned_abs());
        }
        self.cut(value).to_string()
    }

    /// `value`'nun bu genişliğe kesilmişi.
    pub(super) fn cut(self, value: i128) -> i128 {
        let Some((min, max)) = self.range() else {
            return value;
        };
        // Önce kalan: `value` i128'in ucunda olabilir, `value - min` taşardı.
        let count = max - min + 1;
        let low = value.rem_euclid(count);
        if low > max {
            low - count
        } else {
            low
        }
    }

    pub(super) fn narrowed_to(self, width: u32) -> Self {
        Context {
            width: self.width.min(width),
            ..self
        }
    }
}

/// Tip denetiminin genişlik kuralına verdiği olgular.
struct Facts<'c, 'a, 'ev>(&'c TypeChecker<'a, 'ev>);

impl Facts<'_, '_, '_> {
    /// İfadenin tipinin aralığı, itmeden (ADR-0041) önceki tipiyle.
    fn typed_range(&self, e: Idx<Expr>) -> Option<WidthRange> {
        let checker = self.0;
        let ty = checker
            .natural_types
            .get(&e)
            .or_else(|| checker.expr_types.get(&e))?;
        let (signed, lo, hi) = checker.types.int_range(*ty)?;
        Some(WidthRange {
            signed,
            lo: u32::from(lo),
            hi: u32::from(hi),
        })
    }
}

impl<'a> WidthFacts<'a> for Facts<'_, 'a, '_> {
    fn ast(&self) -> &'a SourceFile {
        self.0.ast
    }

    fn given_range(&mut self, e: Idx<Expr>) -> Option<Option<WidthRange>> {
        // `Trit × iN` iN'de hesaplanır (ADR-0145): esnek iN'in doğal
        // genişliği, alt ucu değil (#794). Öteki Trit aritmetiği (`t + u`,
        // `-t`) tablodaki tiptedir.
        if let Some(side) = self.0.trit_product_side(e) {
            return Some(op_width::int_range(self, side).map(|r| WidthRange::exact(r.natural())));
        }
        self.0.is_trit_arith(e).then(|| self.typed_range(e))
    }

    fn leaf_range(&mut self, e: Idx<Expr>) -> Option<WidthRange> {
        // Bağlamdan tip alan literal genişlik vermez, karşı yana uyar.
        if matches!(
            self.0.ast.exprs[e].kind,
            ExprKind::IntLit { suffix: None, .. }
        ) || self.0.loop_var_range(e).is_some()
        {
            return None;
        }
        self.typed_range(e)
    }

    /// Kaba genişlik üreticinindir; tip denetiminde aralığı olmayan ifadenin
    /// genişliği sorulmaz.
    fn rough_width(&mut self, _: Idx<Expr>) -> Option<Width> {
        None
    }

    fn is_written_as_literal(&self, _: Idx<Expr>) -> bool {
        false
    }

    fn is_trit_product(&self, e: Idx<Expr>) -> bool {
        self.0.trit_product_side(e).is_some()
    }

    fn is_folded(&self, e: Idx<Expr>) -> bool {
        self.0.is_folded_value(e)
    }

    fn adapts(&self, e: Idx<Expr>) -> bool {
        // `S + 1` (S : Trit generic) literal değildir, i3'tür (#626); `~`
        // taşıyan sabit katlanmaz, kendi genişliğinde yazılır. Geçiş
        // uyarıları böyle okur, öteki tanılar bugünkü gibi kalır.
        let is_literal = self.0.walk == Walk::Trees || !self.0.keeps_its_width(e);
        is_literal && self.0.is_constant_tree(e)
    }
}

impl TypeChecker<'_, '_> {
    fn is_trit(&self, expr: Idx<Expr>) -> bool {
        self.expr_types
            .get(&expr)
            .is_some_and(|&t| matches!(self.types.ty(t), Ty::Trit))
    }

    /// Sabitlerden kurulduğu hâlde bağlamın genişliğini almayan ağaç.
    fn keeps_its_width(&self, expr: Idx<Expr>) -> bool {
        let mut found = false;
        volt_ast::visit::walk_expr(self.ast, expr, |e| {
            let inverts = matches!(
                self.ast.exprs[e].kind,
                ExprKind::Unary {
                    op: UnOp::BitNot,
                    ..
                }
            );
            found |= inverts || self.is_generic_trit(e);
        });
        found
    }

    /// Bir işleneni Trit olan aritmetik.
    pub(super) fn is_trit_arith(&self, expr: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            return matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul)
                && (self.is_trit(*lhs) || self.is_trit(*rhs));
        }
        matches!(kind, ExprKind::Unary { op: UnOp::Neg, operand } if self.is_trit(*operand))
    }

    /// `Trit * iN`'in iN yanı.
    pub(super) fn trit_product_side(&self, expr: Idx<Expr>) -> Option<Idx<Expr>> {
        let ExprKind::Binary {
            op: BinOp::Mul,
            lhs,
            rhs,
        } = self.ast.exprs[expr].kind
        else {
            return None;
        };
        match (self.is_trit(lhs), self.is_trit(rhs)) {
            (true, false) => Some(rhs),
            (false, true) => Some(lhs),
            _ => None,
        }
    }

    /// `Trit * iN`'in iN yanı ve çarpımın yapıldığı genişlik.
    pub(super) fn trit_product(&self, expr: Idx<Expr>) -> Option<(Idx<Expr>, Context)> {
        Some((self.trit_product_side(expr)?, self.natural_context(expr)?))
    }

    /// `target` bitlik bir `as`'ın kaynağı `natural` bitlik `e`'yi üretici
    /// kaç bitte yazıyor (`op_width::cast_source_width`)? Üreticinin kaba
    /// genişliği burada aralığın alt ucudur.
    pub(super) fn cast_source_bits(&self, e: Idx<Expr>, natural: u32, target: u32) -> u32 {
        op_width::int_range(&mut Facts(self), e)
            .map(|r| r.lo)
            .filter(|&lo| op_width::keeps_rough_width(&mut Facts(self), e, lo, target))
            .map_or(natural, |lo| lo.max(target))
    }

    /// İfadenin doğal genişliği; tam sayı değilse `None`.
    pub(super) fn natural_context(&self, expr: Idx<Expr>) -> Option<Context> {
        op_width::int_range(&mut Facts(self), expr).map(|r| r.natural().into())
    }

    /// `expr` `outer` bağlamına giriyor: değeri genişliğe bağlı işlem doğal
    /// genişliğinde yalıtılır (#117), öteki bağlamı alır.
    pub(super) fn isolated(&self, expr: Idx<Expr>, outer: Context) -> Context {
        match self.natural_context(expr) {
            Some(own) if op_width::width_dependent(&mut Facts(self), expr) => {
                own.narrowed_to(outer.width)
            }
            _ => outer,
        }
    }

    /// `ctx` bağlamındaki aritmetik ya da bit işleminin yapıldığı genişlik.
    pub(super) fn operation_context(&self, expr: Idx<Expr>, ctx: Context) -> Context {
        op_width::operation_width(&mut Facts(self), expr, Some(ctx.into())).map_or(ctx, Into::into)
    }

    /// `~x` x'in genişliğindedir.
    pub(super) fn inverted_context(&self, operand: Idx<Expr>, ctx: Context) -> Context {
        self.natural_context(operand)
            .map_or(ctx, |own| own.narrowed_to(ctx.width))
    }

    /// Karşılaştırmanın iki yanının hesaplandığı genişlik (ADR-0106).
    pub(super) fn comparison_context(&self, lhs: Idx<Expr>, rhs: Idx<Expr>) -> Option<Context> {
        op_width::comparison_width(&mut Facts(self), lhs, rhs, |f, wide| {
            f.0.is_constant_tree(wide)
        })
        .map(Into::into)
    }

    /// `target` genişliğine `as` ile dönüştürülen `operand`'ın hesaplandığı
    /// genişlik: boyut dönüşümü, değeri genişliğe bağlı olmayan işleneni
    /// hedefin genişliğine çıkarır.
    pub(super) fn cast_operand_context(
        &self,
        operand: Idx<Expr>,
        target: Context,
    ) -> Option<Context> {
        let own = Width::from(self.natural_context(operand)?);
        let dependent = op_width::tree_width_dependent(&mut Facts(self), operand);
        if dependent || own.width >= target.width {
            return Some(own.into());
        }
        Some(Context {
            signed: own.signed,
            width: target.width,
        })
    }

    /// Hedefe yazılan `expr`'in işlemi hedefin genişliğinde mi yapılıyor
    /// (ADR-0041): aritmetiğin literal olmayan her işleneni hedefle aynı
    /// işaretli ve ona sığıyor.
    pub(super) fn is_pushed(&self, expr: Idx<Expr>, target: Context) -> bool {
        op_width::is_pushed(&mut Facts(self), expr, target.into(), |f, e| {
            f.0.is_literal_tree(e)
        })
    }
}
