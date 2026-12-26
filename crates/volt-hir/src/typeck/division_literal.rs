//! `/` ve `%`'nin literal işleneni bölmenin yapıldığı genişliğe sığmalı
//! (#786, E2010).
//!
//! Aritmetik sonuç esnektir (ADR-0025): `(a + b) / 256` (u8) u8..u9'dur ve
//! u8 bir hedefte 8 bitte hesaplanır. Literal, işlenen tipine uyarlanırken
//! (§4) aralığın üst ucuna (u9) sığar; bölme 8 bitte yapılınca 256'nın üst
//! biti düşer ve bölen 0 olur. Genişliği bağlam belirler, bağlam da ancak
//! ifadenin tamamı tiplenince bilinir: denetim bu yüzden ifadenin kökünden
//! ayrı bir geçiştir.
//!
//! Bir **bölge**, bağlamı kökünden işlenenlerine akan ifadedir (aritmetik,
//! bit işlemi, `-`, `~`, `if`/`match` kolları). Kökün genişliği yazılan
//! hedeftir (`check`); karşılaştırmanın yanları, kaydırmanın iki yanı,
//! `as`'ın kaynağı, seçimin tabanı ve indeksi, `match`'in sınananı ve tipsiz
//! `let` kendi doğal genişliğinde yeni bir bölgedir (ADR-0025, ADR-0106).
//! Bölgenin içinde işlem `max(kesişimin alt ucu, bağlam)` bitte yapılır;
//! değeri genişliğe bağlı işlem doğal genişliğinde kalır (#117).
//!
//! `+ - * & | ^`'nin sığmayan literali reddedilmez: sonucun alt bitleri
//! düşen üst bitlere bağlı değildir. İki yanı da derleme zamanında bilinen
//! bölmede kesme ancak sonucu değiştiriyorsa hatadır (`(1 & 3) / 10`, u3:
//! 1 / 2 = 1 / 10 = 0).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use volt_ast::{BinOp, Expr, ExprKind, Idx, MatchArmBody, UnOp};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};

use super::literal_fold::literal_op;
use super::width::{sign_prefix, MAX_INT_WIDTH};
use super::TypeChecker;
use crate::resolve::DefKind;
use crate::ty::{Ty, TypeId};

/// Bir işlemin yapıldığı genişlik ve işaret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Context {
    signed: bool,
    width: u16,
}

/// Literal ağacının alabileceği değer sayısının üst sınırı (`if`/`match`
/// kollarının bileşimleri).
const MAX_VALUES: usize = 256;

impl Context {
    /// Bu genişlikte yazılabilen değerler; `i128`'in tuttuğu her değerin
    /// sığdığı genişlikte `None`.
    fn range(self) -> Option<(i128, i128)> {
        if self.width == 0 || self.width > 126 {
            return None;
        }
        Some(if self.signed {
            let half = 1i128 << (self.width - 1);
            (-half, half - 1)
        } else {
            (0, (1i128 << self.width) - 1)
        })
    }

    fn holds(self, value: i128) -> bool {
        self.range()
            .is_none_or(|(min, max)| (min..=max).contains(&value))
    }

    /// `value`'nun bu genişliğe kesilmişi.
    fn cut(self, value: i128) -> i128 {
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
}

impl TypeChecker<'_, '_> {
    /// Beklenen tipi `expected` olan ifade tiplendi: somut `uN`/`iN` hedef
    /// bölgenin bağlamıdır. `if` ve `match`'in kolları kendi `check`'lerinde
    /// denetlendi; `arm`: `expr` böyle bir kol.
    pub(super) fn check_division_literals(&mut self, expr: Idx<Expr>, expected: TypeId, arm: bool) {
        if matches!(
            self.ast.exprs[expr].kind,
            ExprKind::If { .. } | ExprKind::Match { .. }
        ) {
            return;
        }
        let ctx = if let Ty::UInt { width } = *self.types.ty(expected) {
            Context {
                signed: false,
                width,
            }
        } else if let Ty::SInt { width } = *self.types.ty(expected) {
            Context {
                signed: true,
                width,
            }
        } else {
            return;
        };
        // Hedefin kökündeki Trit çarpımı hedefin genişliğindedir, doğal
        // genişliğinden dar değil (ADR-0145 Karar 8).
        match self.trit_product(expr) {
            Some((side, own)) if !arm => {
                let width = own.width.max(ctx.width);
                self.division_region(side, Context { width, ..own });
            }
            _ => self.division_region(expr, ctx),
        }
    }

    /// `Trit * iN`'in iN yanı ve doğal genişliği.
    fn trit_product(&self, expr: Idx<Expr>) -> Option<(Idx<Expr>, Context)> {
        let ExprKind::Binary {
            op: BinOp::Mul,
            lhs,
            rhs,
        } = self.ast.exprs[expr].kind
        else {
            return None;
        };
        let side = match (self.is_trit(lhs), self.is_trit(rhs)) {
            (true, false) => rhs,
            (false, true) => lhs,
            _ => return None,
        };
        let (signed, _, width) = self.natural_range(side)?;
        Some((side, Context { signed, width }))
    }

    fn is_trit(&self, expr: Idx<Expr>) -> bool {
        self.expr_types
            .get(&expr)
            .is_some_and(|&t| matches!(self.types.ty(t), Ty::Trit))
    }

    /// `expr` doğal genişliğinde yeni bir bölgedir.
    pub(super) fn check_natural_region(&mut self, expr: Idx<Expr>) {
        if let Some((signed, _, width)) = self.natural_range(expr) {
            self.division_region(expr, Context { signed, width });
        }
    }

    /// `expr` tiplendi: işlenenleri bağlamını almayan biçimlerin
    /// işlenenleri kendi bölgeleridir.
    pub(super) fn check_inner_regions(&mut self, expr: Idx<Expr>) {
        let ast = self.ast;
        let kind = &ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if matches!(op, BinOp::Shl | BinOp::Shr) {
                self.check_natural_region(*lhs);
                self.check_natural_region(*rhs);
            } else if is_comparison(*op) {
                self.check_comparison_regions(*lhs, *rhs);
            }
        } else if let ExprKind::Cast { expr: inner, .. } = kind {
            self.check_natural_region(*inner);
        } else if let ExprKind::Index { base, index } = kind {
            self.check_natural_region(*base);
            self.check_natural_region(*index);
        } else if let ExprKind::Range { base, .. } = kind {
            self.check_natural_region(*base);
        } else if let ExprKind::PartSelect { base, start, .. } = kind {
            self.check_natural_region(*base);
            self.check_natural_region(*start);
        } else if let ExprKind::Call { callee, args } = kind {
            // Kullanıcı fonksiyonunun argümanı `check` ile, parametresinin
            // genişliğinde denetlendi.
            let user = self
                .res
                .resolutions
                .get(callee)
                .is_some_and(|&d| matches!(self.res.def_kind(d), DefKind::Function));
            if !user {
                for &arg in args {
                    self.check_natural_region(arg);
                }
            }
        }
    }

    /// Karşılaştırma iki yanın doğal genişliğinde yapılır; geniş yan
    /// sabitse dar yanınkinde (ADR-0106).
    fn check_comparison_regions(&mut self, lhs: Idx<Expr>, rhs: Idx<Expr>) {
        let sides = (self.natural_range(lhs), self.natural_range(rhs));
        let (signed, width) = match sides {
            (Some((signed, _, l)), Some((_, _, r))) => {
                let width = match l.cmp(&r) {
                    Ordering::Greater if self.is_constant_tree(lhs) => r,
                    Ordering::Less if self.is_constant_tree(rhs) => l,
                    Ordering::Less | Ordering::Equal | Ordering::Greater => l.max(r),
                };
                (signed, width)
            }
            (Some((signed, _, width)), None) | (None, Some((signed, _, width))) => (signed, width),
            (None, None) => return,
        };
        let ctx = Context { signed, width };
        self.division_region(lhs, ctx);
        self.division_region(rhs, ctx);
    }

    /// İfadenin itmeden (ADR-0041) önceki genişlik aralığı.
    fn natural_range(&self, expr: Idx<Expr>) -> Option<(bool, u16, u16)> {
        let ty = self
            .natural_types
            .get(&expr)
            .or_else(|| self.expr_types.get(&expr))?;
        self.types.int_range(*ty)
    }

    fn division_region(&mut self, expr: Idx<Expr>, outer: Context) {
        // Üst düzey `const`'ın değerini const-eval kesin hesaplar; SV'ye
        // değer yazılır, bölme değil.
        if self.in_const_item {
            return;
        }
        if let Some((side, own)) = self.trit_product(expr) {
            self.division_region(side, own);
            return;
        }
        let ast = self.ast;
        let own = self.natural_range(expr);
        let ctx = match own {
            Some((signed, _, width)) if self.depends_on_width(expr) => Context {
                signed,
                width: width.min(outer.width),
            },
            _ => outer,
        };
        let kind = &ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if !is_arith(*op) && !is_bitwise(*op) {
                return;
            }
            let at = own.map_or(ctx, |(signed, lo, _)| Context {
                signed,
                width: lo.max(ctx.width),
            });
            if matches!(op, BinOp::Div | BinOp::Rem) {
                // Yalnız `+ - * / %` ve `-`'den kurulan literal ifadesi kesin
                // değerle katlanır (#144): bölme SV'ye yazılmaz.
                if self.is_literal_expr(expr) {
                    return;
                }
                self.check_division(*op, *lhs, *rhs, at);
            }
            self.division_region(*lhs, at);
            self.division_region(*rhs, at);
        } else if let ExprKind::Unary { op, operand } = kind {
            let inner = match (op, self.natural_range(*operand)) {
                (UnOp::Not, _) => return,
                // `~x` x'in genişliğindedir.
                (UnOp::BitNot, Some((signed, _, width))) => Context {
                    signed,
                    width: width.min(ctx.width),
                },
                (UnOp::BitNot | UnOp::Neg, _) => ctx,
            };
            self.division_region(*operand, inner);
        } else {
            for arm in self.value_arms(expr) {
                self.division_region(arm, ctx);
            }
        }
    }

    /// Daha geniş bir bağlamda hesaplanınca başka değer veren işlem doğal
    /// genişliğinde kalır (#117): Trit çarpımı, işaretsiz `-`, doğal
    /// genişlikleri farklı iki değişkenin işlemi.
    fn depends_on_width(&self, expr: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[expr].kind;
        let ExprKind::Binary { op, lhs, rhs } = kind else {
            return self
                .value_arms(expr)
                .into_iter()
                .any(|arm| self.depends_on_width(arm));
        };
        if !matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul) && !is_bitwise(*op) {
            return false;
        }
        if self.trit_product(expr).is_some() {
            return true;
        }
        let constant = (self.is_constant_tree(*lhs), self.is_constant_tree(*rhs));
        let unsigned = self.natural_range(expr).is_some_and(|(s, ..)| !s);
        if *op == BinOp::Sub && unsigned && !self.is_folded_value(expr) {
            return true;
        }
        if constant.0 || constant.1 {
            return false;
        }
        match (self.natural_range(*lhs), self.natural_range(*rhs)) {
            (Some(l), Some(r)) => l.2 != r.2,
            _ => false,
        }
    }

    /// `if` ve `match` ifadesinin değer kolları; başka biçimde boş.
    fn value_arms(&self, expr: Idx<Expr>) -> Vec<Idx<Expr>> {
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::If {
            then_expr,
            else_expr,
            ..
        } = kind
        {
            return vec![*then_expr, *else_expr];
        }
        if let ExprKind::Match { arms, .. } = kind {
            return arms
                .iter()
                .filter_map(|arm| match arm.body {
                    MatchArmBody::Expr(e) => Some(e),
                    MatchArmBody::Block(_) => None,
                })
                .collect();
        }
        Vec::new()
    }

    /// Yaprakları literal, döngü değişkeni ya da `const` olan ağaç.
    fn is_constant_tree(&self, expr: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Binary { lhs, rhs, .. } = kind {
            return self.is_constant_tree(*lhs) && self.is_constant_tree(*rhs);
        }
        if let ExprKind::Unary { operand, .. } = kind {
            return self.is_constant_tree(*operand);
        }
        matches!(kind, ExprKind::IntLit { .. })
            || self.is_const_path(expr)
            || self.loop_var_range(expr).is_some()
    }

    /// `lhs op rhs` (`/` ya da `%`) `at`'ta yapılıyor: sığmayan literal
    /// işlenende E2010.
    fn check_division(&mut self, op: BinOp, lhs: Idx<Expr>, rhs: Idx<Expr>, at: Context) {
        let (l, r) = (self.literal_values(lhs, at), self.literal_values(rhs, at));
        let fits =
            |v: &Option<BTreeSet<i128>>| v.as_ref().is_none_or(|v| v.iter().all(|&x| at.holds(x)));
        if fits(&l) && fits(&r) {
            return;
        }
        let known = (
            l.or_else(|| self.constant_value(lhs)),
            r.or_else(|| self.constant_value(rhs)),
        );
        if let (Some(l), Some(r)) = &known {
            if !cut_changes(op, l, r, at) {
                return;
            }
        }
        self.report_cut_literal(op, lhs, false, at, known.1.is_some());
        self.report_cut_literal(op, rhs, true, at, known.0.is_some());
    }

    /// Değeri bilinen `const` ağacının değeri.
    fn constant_value(&mut self, expr: Idx<Expr>) -> Option<BTreeSet<i128>> {
        if !self.is_constant_tree(expr) {
            return None;
        }
        self.const_eval_keeping(expr, &[])
            .map(|v| BTreeSet::from([v]))
    }

    /// Üretici `expr`'i derleme zamanında hesaplıyor mu: `~`'nin değeri
    /// genişliğe bağlıdır, hesaplanmaz. Yalnız biçime bakar: burada
    /// hesaplanan değer sabit tablosuna yazılırdı (ADR-0171).
    fn is_folded_value(&self, expr: Idx<Expr>) -> bool {
        let ast = self.ast;
        let mut inverts = false;
        volt_ast::visit::walk_expr(ast, expr, |e| {
            inverts |= matches!(
                ast.exprs[e].kind,
                ExprKind::Unary {
                    op: UnOp::BitNot,
                    ..
                }
            );
        });
        !inverts && self.is_constant_tree(expr)
    }

    /// Soneksiz literallerden kurulan ağacın `at`'ta alabileceği değerler:
    /// işlemler kesin, `~` bağlamın genişliğinde (§3.4), `if`/`match`'in her
    /// kolu. Literal ağacı değilse ya da değer hesaplanamıyorsa `None`.
    fn literal_values(&self, expr: Idx<Expr>, at: Context) -> Option<BTreeSet<i128>> {
        if let Some((negative, magnitude)) = self.literal_sign_mag(expr) {
            // 2^127 ve üstü i128'in en büyük değeriyle temsil edilir: ikisi
            // de 126 bit ve altında sığmaz.
            let v = i128::try_from(magnitude).unwrap_or(i128::MAX);
            return Some(BTreeSet::from([if negative { -v } else { v }]));
        }
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Unary { op, operand } = kind {
            let values = self.literal_values(*operand, at)?;
            return values
                .into_iter()
                .map(|v| match op {
                    UnOp::Neg => v.checked_neg(),
                    UnOp::BitNot if at.signed => Some(!v),
                    UnOp::BitNot => Some(at.cut(!v)),
                    UnOp::Not => None,
                })
                .collect();
        }
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            let l = self.literal_values(*lhs, at)?;
            let r = self.literal_values(*rhs, at)?;
            return l
                .iter()
                .flat_map(|&a| r.iter().map(move |&b| (a, b)))
                .map(|(a, b)| literal_tree_op(*op, a, b))
                .collect::<Option<BTreeSet<i128>>>()
                .filter(|v| v.len() <= MAX_VALUES);
        }
        let arms = self.value_arms(expr);
        if arms.is_empty() {
            return None;
        }
        let mut values = BTreeSet::new();
        for arm in arms {
            values.extend(self.literal_values(arm, at)?);
        }
        Some(values).filter(|v| v.len() <= MAX_VALUES)
    }

    /// Sığmayan literalin tanısı; `if`/`match`'te sığmayan kolun yerinde.
    /// `alone`: öteki işlenen de derleme zamanında biliniyor.
    fn report_cut_literal(
        &mut self,
        op: BinOp,
        operand: Idx<Expr>,
        divisor: bool,
        at: Context,
        alone: bool,
    ) {
        for arm in self.value_arms(operand) {
            self.report_cut_literal(op, arm, divisor, at, alone);
        }
        let ast = self.ast;
        if matches!(
            ast.exprs[operand].kind,
            ExprKind::If { .. } | ExprKind::Match { .. }
        ) {
            return;
        }
        let Some(value) = self
            .literal_values(operand, at)
            .and_then(|v| v.into_iter().find(|&x| !at.holds(x)))
        else {
            return;
        };
        let (Some((min, max)), span) = (at.range(), ast.exprs[operand].span) else {
            return;
        };
        // İletide literalin kendisi: 2^127 ve üstü i128'e sığmaz.
        let shown = match self.literal_sign_mag(operand) {
            Some((true, m)) => format!("-{m}"),
            Some((false, m)) => m.to_string(),
            None => value.to_string(),
        };
        let (width, sym, p) = (at.width, op.symbol(), sign_prefix(at.signed));
        let cut = at.cut(value);
        // `width` bite sığmayan değer daha dar olana da sığmaz.
        let wider = [8, 16, 32, 64].into_iter().find(|&w| {
            let wide = Context {
                signed: at.signed,
                width: w,
            };
            wide.holds(value)
        });
        let help = match wider {
            None => {
                lstr!(en: "no integer type holds this literal (the widest is {MAX_INT_WIDTH} bits); use a smaller one";
                      tr: "bu literali tutan bir tam sayı tipi yok (en genişi {MAX_INT_WIDTH} bit); daha küçüğünü kullanın")
            }
            Some(w) if alone => {
                lstr!(en: "compute it at a width that holds the literal: put the result of this '{sym}' in a 'let' with an explicit width, e.g. 'let v : {p}{w} = …'";
                      tr: "literali tutan bir genişlikte hesaplayın: bu '{sym}' işleminin sonucunu genişliği açık bir 'let'e alın, ör. 'let v : {p}{w} = …'")
            }
            Some(w) => {
                let sum = format!("(a as {p}{w} + b as {p}{w})");
                let form = if divisor {
                    format!("({sum} {sym} {shown}) as {p}{width}")
                } else {
                    format!("({shown} {sym} {sum}) as {p}{width}")
                };
                lstr!(en: "compute it at a width that holds the literal: widen the other operand and narrow the result, e.g. '{form}'";
                      tr: "literali tutan bir genişlikte hesaplayın: öteki işleneni genişletip sonucu daraltın, ör. '{form}'")
            }
        };
        let diag = Diagnostic::error(
            ErrorCode::E2010,
            lstr!(en: "literal {shown} does not fit in the {width} bits at which this '{sym}' is computed ({min}..={max})";
                  tr: "literal {shown}, bu '{sym}' işleminin yapıldığı {width} bite sığmıyor ({min}..={max})"),
            LabeledSpan::primary(
                span,
                lstr!(en: "cut to {width} bits, this would be {cut}"; tr: "{width} bite kesilince {cut} olurdu"),
            ),
            help,
        )
        .with_note(
            NoteKind::Reason,
            lstr!(en: "an operation is computed at the width of the value it is written to, and '{sym}' reads every bit of its operands";
                  tr: "işlem, yazıldığı değerin genişliğinde hesaplanır ve '{sym}' işlenenlerinin her bitini okur"),
        );
        self.push_once(diag);
    }
}

/// Bölme kesilmiş işlenenlerle başka bir sonuç veriyor mu.
fn cut_changes(op: BinOp, l: &BTreeSet<i128>, r: &BTreeSet<i128>, at: Context) -> bool {
    l.iter().any(|&a| {
        r.iter().any(|&b| {
            let exact = literal_op(op, a, b).map(|v| at.cut(v));
            let written = literal_op(op, at.cut(a), at.cut(b)).map(|v| at.cut(v));
            // Bölen kaynakta 0 ise ikisi de `None`: kesme değil, sıfıra bölme.
            exact != written
        })
    })
}

/// Literal ağacının işlemi; kaydırma ve değeri sayı olmayan işlem `None`.
fn literal_tree_op(op: BinOp, l: i128, r: i128) -> Option<i128> {
    match op {
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => literal_op(op, l, r),
        BinOp::BitAnd => Some(l & r),
        BinOp::BitOr => Some(l | r),
        BinOp::BitXor => Some(l ^ r),
        BinOp::Shl
        | BinOp::Shr
        | BinOp::Eq
        | BinOp::Ne
        | BinOp::Lt
        | BinOp::Gt
        | BinOp::Le
        | BinOp::Ge
        | BinOp::And
        | BinOp::Or
        | BinOp::Imp => None,
    }
}

fn is_arith(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
    )
}

fn is_bitwise(op: BinOp) -> bool {
    matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor)
}

fn is_comparison(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge
    )
}
