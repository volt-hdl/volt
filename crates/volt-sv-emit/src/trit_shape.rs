//! Trit'in sözdiziminden tanınması (#467, ADR-0178).
//!
//! Bir ifadenin Trit oluşu tip denetiminin tablosundan okunur
//! ([`Emitter::is_trit`], trit.rs). Bu dosyadaki tanıma yalnız tablonun
//! tanımadığı düğüm içindir. Üretici her zaman tabloyla koşar; tablonun
//! tanımadığı tek düğüm fn açılımının hijyen için yeniden yazdığı ad
//! yoludur (ADR-0185). Çarpım, eksi, `if` ve match biçimleri tablolu yoldan
//! buraya gelmez (fn kopyaları kökenini taşır, struct indirgemesi bu
//! biçimleri kurmaz, generic örnekleme ayrıştırıcıdadır); gelirlerse
//! üretici iç hataya düşer, sessizce `false` demez. Kuralın ikinci kopyası
//! olduğu için (ADR-0137 §1) çağıranı izin listesindedir
//! (`signal_class_callers_tests.rs`); ara temsille (ADR-0136 Aşama 3)
//! tümden kalkar.

use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};

use crate::scope::Res;
use crate::Emitter;

impl Emitter<'_> {
    /// Sözdiziminden tanıma: yalnız tip denetiminin tablosunda olmayan
    /// düğüm için (çağıranı [`Emitter::is_trit`]'tir; izin listesi
    /// `signal_class_callers_tests.rs`, ADR-0137 §4). Ad yolu kendi
    /// bildiriminden tanınır. Çarpım, eksi, `if` ve match iç hatadır
    /// (ADR-0185); öteki biçimler `false` döner.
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
            // ADR-0185: tablolu yoldan ulaşılmaz. fn açılımının kopyası
            // kökenini taşır ve tablo onu kökeninden cevaplar; struct
            // indirgemesi bu biçimleri kurmaz; generic örnekleme
            // ayrıştırıcıdadır. Buraya gelen düğüm tablonun eksik
            // olduğunu gösterir: tahmin yerine iç hata.
            ExprKind::Unary { op: UnOp::Neg, .. }
            | ExprKind::Binary { op: BinOp::Mul, .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. } => unreachable!(
                "is_trit_by_shape: tip denetiminin tablosunun tanımadığı çarpım, eksi, \
                 if ya da match (ADR-0185)"
            ),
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
