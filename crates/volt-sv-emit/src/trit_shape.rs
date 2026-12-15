//! Trit'in sözdiziminden tanınması (#467, ADR-0178).
//!
//! Bir ifadenin Trit oluşu tip denetiminin tablosundan okunur
//! ([`Emitter::is_trit`], trit.rs). Bu dosyadaki tanıma yalnız tablonun
//! tanımadığı düğümler içindir: üreticinin kendi kurduğu kopyalar ve
//! tablosuz üretim. Kuralın ikinci kopyası olduğu için (ADR-0137 §1)
//! çağıranı izin listesindedir (`signal_class_callers_tests.rs`); ara
//! temsille (ADR-0136 Aşama 3) kalkar.

use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};

use crate::scope::Res;
use crate::Emitter;

impl Emitter<'_> {
    /// Sözdiziminden tanıma: yalnız tip denetiminin tablosunda olmayan
    /// düğümler için (çağıranı [`Emitter::is_trit`]'tir; izin listesi
    /// `signal_class_callers_tests.rs`, ADR-0137 §4). Bilinmeyen biçim
    /// `false` döner. Alt ifadeler yine [`Emitter::is_trit`]'e sorulur:
    /// tablodaki bir alt düğümün cevabı tablodandır.
    pub(crate) fn is_trit_by_shape(&self, idx: Idx<Expr>) -> bool {
        match &self.ast.exprs[idx].kind {
            ExprKind::Path(_) | ExprKind::Index { .. } => {
                let base = if let ExprKind::Index { base, .. } = &self.ast.exprs[idx].kind {
                    *base
                } else {
                    idx
                };
                // Ad kapsam zinciriyle çözülür (scope.rs).
                match self.resolve(base) {
                    Res::Module => self
                        .module_path(base)
                        .is_some_and(|n| self.trits.contains(n)),
                    Res::Const { ty, .. } => self.is_trit_typeref(ty),
                    // Süreç yereli (`comb`/`on` bloğunun `let`'i, #463).
                    Res::Local(i) => self.proc.locals[i].trit,
                    Res::Loop(_) | Res::Unbound => false,
                }
            }
            ExprKind::Unary {
                op: UnOp::Neg,
                operand,
            } => self.is_trit(*operand),
            // Trit çarpımı kapalıdır; soneksiz literal karşı yanın tipini
            // alır (type-inference.md §3.3, §4): `t * u`, `t * 1`, `(-1) * t`.
            ExprKind::Binary {
                op: BinOp::Mul,
                lhs,
                rhs,
            } => {
                let (l, r) = (self.is_trit(*lhs), self.is_trit(*rhs));
                (l && (r || self.is_unsized_literal(*rhs))) || (r && self.is_unsized_literal(*lhs))
            }
            // Kolları Trit olan `if` ve match ifadesi (`value_arms`; kol
            // listesi boş olmaz).
            kind @ (ExprKind::If { .. } | ExprKind::Match { .. }) => crate::expr::value_arms(kind)
                .unwrap_or_default()
                .into_iter()
                .all(|e| self.is_trit(e)),
            // Literalin tipini yalnız tip denetimi bilir (#468): tablonun
            // tanımadığı literal Trit sayılmaz.
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => false,
        }
    }
}
