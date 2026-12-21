//! W2017 (ADR-0192, #746): geçiş uyarısı (ADR-0119 İ3). Geniş bir hedefe
//! yazılan `if` ya da `match` ifadesinin kolu olan `Trit × iN` çarpımı
//! bugün kendi iN'inde sarar (ADR-0177 Karar 2, ADR-0145 Karar 8);
//! v0.2.0'dan başlayarak hedefe itilir (ADR-0187 K2). İki kural yalnız
//! Trit = -1, öteki işlenen = iN::MIN köşesinde ayrılır: bugün iN::MIN,
//! v0.2.0'da +2^(N-1). Uyarı kuralı değiştirmez, girdi reddetmez, SV
//! değişmez.
//!
//! Kapsam: `check` kipinde denetlenen her `if`/`match` ifadesi bir hedefe
//! yazılır (atama, `let`, register, port ve fn argümanı bağlama, fn
//! gövdesinin sonu, struct ve dizi yaprağı): üretici bu kolları hedefe
//! iter ve Trit çarpımını yalnız orada yalıtır (`emit_arm`). Sentez
//! kipinin birleştirmesi yalnız literal kolları `check` eder. `const`
//! öğesi tam değerle hesaplanır, sarmaz: uyarı almaz.

use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};

use super::TypeChecker;
use crate::ty::{Ty, TypeId};

impl TypeChecker<'_, '_> {
    /// `arm`, beklenen tipi `expected` olan bir `if`/`match` ifadesinin
    /// kolu; `check` onu denetledi. Kol hedeften dar bir `Trit × iN`
    /// çarpımıysa ve köşe derleme zamanında bilinen bir değerle
    /// dışlanmıyorsa W2017.
    pub(super) fn warn_trit_arm(&mut self, arm: Idx<Expr>, expected: TypeId) {
        if self.in_const_item {
            return;
        }
        let Ty::SInt { width: target } = *self.types.ty(expected) else {
            return;
        };
        let ExprKind::Binary {
            op: BinOp::Mul,
            lhs,
            rhs,
        } = self.ast.exprs[arm].kind
        else {
            return;
        };
        // Çarpımın tipi iN'dir (type-inference.md §3.3); hedef genişliğinde
        // tiplenen çarpım (`t * x`, x : i12, hedef i12) zaten itilir.
        let Some((true, _, width)) = self
            .expr_types
            .get(&arm)
            .and_then(|&t| self.types.int_range(t))
        else {
            return;
        };
        if width >= target {
            return;
        }
        let (trit, int) = match (self.is_trit_expr(lhs), self.is_trit_expr(rhs)) {
            (true, false) => (lhs, rhs),
            (false, true) => (rhs, lhs),
            (true, true) | (false, false) => return,
        };
        // Köşe: Trit -1 ve öteki işlenen iN::MIN. Değeri derleme zamanında
        // bilinen (sabit, generic parametre, döngü yinelemesi) bir işlenen
        // köşeyi dışlıyorsa değer değişmez.
        let half = 1i128 << (width - 1);
        if self.try_const_eval(trit).is_some_and(|v| v != -1)
            || self.try_const_eval(int).is_some_and(|v| v != -half)
        {
            return;
        }
        let span = self.ast.exprs[arm].span;
        let texts = self.short_text(trit).zip(self.short_text(int));
        let (keep, new) = match texts {
            Some((t, x)) if lhs == trit => (
                format!("({t} * {x}) as i{target}"),
                format!("{t} * ({x} as i{target})"),
            ),
            Some((t, x)) => (
                format!("({x} * {t}) as i{target}"),
                format!("({x} as i{target}) * {t}"),
            ),
            None => (format!("(…) as i{target}"), format!("… as i{target}")),
        };
        self.diagnostics.push(
            Diagnostic::warning(
                ErrorCode::W2017,
                lstr!(en: "this Trit product arm is computed in i{width} and gives -{half} when the Trit is -1 and the other operand is -{half}; from v0.2.0 it is computed at the {target} bits of the target and gives +{half}";
                      tr: "bu Trit çarpımı kolu i{width} genişliğinde hesaplanıyor ve Trit -1, öteki işlenen -{half} olduğunda -{half} veriyor; v0.2.0'dan başlayarak hedefin {target} bitinde hesaplanacak ve +{half} verecek"),
                LabeledSpan::primary(
                    span,
                    lstr!(en: "an i{width} product written to an i{target} target";
                          tr: "i{target} tipinde bir hedefe yazılan i{width} çarpım"),
                ),
                lstr!(en: "to keep today's value, convert the product: '{keep}'; to get the v0.2.0 value now, convert the other operand: '{new}'";
                      tr: "bugünkü değeri korumak için çarpımı dönüştürün: '{keep}'; v0.2.0'ın değerini bugünden almak için öteki işleneni dönüştürün: '{new}'"),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "an arm of an 'if' or 'match' expression is computed at the width of the target it is written to; today a Trit product arm is the one exception and keeps its own width, and v0.2.0 removes the exception (#668)";
                      tr: "hedefe yazılan bir 'if' ya da 'match' ifadesinin kolu hedefin genişliğinde hesaplanır; bugün Trit çarpımı kolu tek istisnadır ve kendi genişliğini korur, v0.2.0 bu istisnayı kaldırıyor (#668)"),
            ),
        );
        // Bugünkü değeri koruyan yol: `as`'ın işleneni olan çarpım kendi
        // iN'inde sarar (ADR-0145 Karar 8), K2 bunu değiştirmez.
        // suggestion: w2017_trit_arm
        let fix = self.suffix_fix(span, &format!(" as i{target}"));
        self.suggest_last(fix);
    }

    /// İfadenin tip denetimindeki tipi Trit mi.
    fn is_trit_expr(&self, e: Idx<Expr>) -> bool {
        self.expr_types
            .get(&e)
            .is_some_and(|&t| matches!(self.types.ty(t), Ty::Trit))
    }

    /// İşlenenin yardım metnindeki yazımı: ad yolu ya da onun eksisi
    /// (`t`, `-u`, `P::K`); başka biçimde `None` (yardım `…` yazar).
    fn short_text(&self, e: Idx<Expr>) -> Option<String> {
        match &self.ast.exprs[e].kind {
            ExprKind::Path(p) => Some(
                p.segments
                    .iter()
                    .map(|s| s.text.as_str())
                    .collect::<Vec<_>>()
                    .join("::"),
            ),
            ExprKind::Unary {
                op: UnOp::Neg,
                operand,
            } => Some(format!("-{}", self.short_text(*operand)?)),
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => None,
        }
    }
}
