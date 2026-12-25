//! Register'ın reset değeri bir çalışma zamanı değeri okumaz (ADR-0151;
//! ADR-0077 Karar 4'ün bütün tiplere genişlemesi, #209).
//!
//! Reset değeri reset etkinken yüklenir. Bir sinyal okusaydı alan (E3001)
//! ve güven (E3009) denetimlerini atlardı, asenkron reset'te de sentez
//! standart bir flop üretmezdi. Derleme zamanı adlarından kurulan bir değer
//! hiçbir saat alanına ve güven seviyesine ait değildir; `domain/walk.rs`'in
//! "init sabittir" varsayımı ve `trust.rs`'in reg bildirimini atlaması bu
//! kurala dayanır. Kural yapısaldır: ifade ağacındaki her adın türü ad
//! çözümlemesinden okunur (`names_a_compile_time_value`); sabit
//! değerlendiriciye dayanmaz, bu yüzden onun aralık ve seçim boşlukları
//! (i128, `K[3:0]`) kuralı etkilemez. Struct da öteki tipler de buradan
//! geçer.

use volt_ast::{ArrayLitKind, Expr, ExprKind, Idx, MatchArmBody, RegDecl};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};

use super::not_a_value::has_no_value;
use super::TypeChecker;
use crate::resolve::{BuiltinKind, DefKind};
use crate::ty::{Ty, TypeId};

impl TypeChecker<'_, '_> {
    /// E2021 — reset değeri bir çalışma zamanı değeri okuyor: port,
    /// register, `wire`, `let`, örnek çıkışı, döngü değişkeni, `prev()`,
    /// `sync()` ya da türü derleme zamanı adları listesinde olmayan
    /// herhangi bir ad (`names_a_compile_time_value`).
    pub(super) fn check_reset_value(&mut self, r: &RegDecl, ty: TypeId) {
        if !self.reads_runtime_value(r.init) {
            return;
        }
        let name = r.name.text.clone();
        // Struct'ta sabit bir değerin iki yazımı (ADR-0077 Karar 4).
        let constant = if let Ty::Struct(_) = self.types.ty(ty) {
            let shown = self.show(ty);
            lstr!(en: "a constant ({shown} {{ ... }} with constant fields, or a const {shown})";
                  tr: "bir sabite ({shown} {{ ... }} sabit alanlarla ya da bir const {shown})")
        } else {
            lstr!(en: "a constant"; tr: "bir sabite")
        };
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2021,
                lstr!(en: "the reset value of register '{name}' is not a compile-time constant";
                      tr: "'{name}' register'ının reset değeri derleme zamanı sabiti değil"),
                LabeledSpan::primary(
                    self.ast.exprs[r.init].span,
                    lstr!(en: "not a constant"; tr: "sabit değil"),
                ),
                lstr!(en: "reset '{name}' to {constant} and load the signal in an 'on' block; to load it once, one cycle after reset is released: reg started : bool = false; on clk {{ started <= true; if !started {{ {name} <= <signal> }} }}";
                      tr: "'{name}' register'ını {constant} resetleyin ve sinyali bir 'on' bloğunda yükleyin; reset bırakıldıktan bir çevrim sonra bir kez yüklemek için: reg started : bool = false; on clk {{ started <= true; if !started {{ {name} <= <sinyal> }} }}"),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "the reset value is loaded while reset is asserted; a signal there skips the clock domain and trust checks, and with an asynchronous reset synthesis does not produce a standard flip-flop";
                      tr: "reset değeri reset etkinken yüklenir; orada bir sinyal saat alanı ve güven denetimlerini atlar, asenkron reset'te de sentez standart bir flip-flop üretmez"),
            ),
        );
    }

    /// İfade ağacında türü derleme zamanı adı olmayan bir ad var mı?
    /// Çözümlemesi olmayan bir yol da okuma sayılır (bilinmeyen ad).
    fn reads_runtime_value(&self, e: Idx<Expr>) -> bool {
        let any = |es: &[Idx<Expr>]| es.iter().any(|&x| self.reads_runtime_value(x));
        match &self.ast.exprs[e].kind {
            // Değeri olmayan ad (`reg r : u8 = C`, C bir modül) çalışma
            // zamanı değeri okumaz: tanısı adın yerinde E2003 (#778).
            ExprKind::Path(_) => {
                self.reads_runtime_name(e)
                    && !self
                        .res
                        .resolutions
                        .get(&e)
                        .is_some_and(|&def| has_no_value(self.res.def_kind(def)))
            }
            ExprKind::Binary { lhs, rhs, .. } => any(&[*lhs, *rhs]),
            ExprKind::Unary { operand, .. } => self.reads_runtime_value(*operand),
            ExprKind::Index { base, index } => any(&[*base, *index]),
            ExprKind::Range { base, hi, lo } => any(&[*base, *hi, *lo]),
            ExprKind::PartSelect {
                base, start, width, ..
            } => any(&[*base, *start, *width]),
            ExprKind::Field { base, .. } => self.reads_runtime_value(*base),
            ExprKind::Call { callee, args } => {
                self.reads_runtime_name(*callee)
                    || args.iter().any(|&a| self.reads_runtime_value(a))
            }
            // Hedef tip (genişlik) derleme zamanıdır; E2005 denetler.
            ExprKind::Cast { expr, .. } => self.reads_runtime_value(*expr),
            ExprKind::If {
                cond,
                then_expr,
                else_expr,
            } => any(&[*cond, *then_expr, *else_expr]),
            // Örüntüler derleme zamanı değerleridir; bağlanan ad değerini
            // denetlenen sorgulanan ifadeden alır.
            ExprKind::Match { scrutinee, arms } => {
                self.reads_runtime_value(*scrutinee)
                    || arms.iter().any(|arm| {
                        arm.guard.is_some_and(|g| self.reads_runtime_value(g))
                            || match arm.body {
                                MatchArmBody::Expr(b) => self.reads_runtime_value(b),
                                // İfade bağlamında ayrıştırıcı blok kol
                                // kurmaz; kurulsaydı içeriği bilinmezdi.
                                MatchArmBody::Block(_) => true,
                            }
                    })
            }
            ExprKind::StructLit { fields, .. } => {
                fields.iter().any(|f| self.reads_runtime_value(f.value))
            }
            ExprKind::ArrayLit(ArrayLitKind::List(items)) | ExprKind::TupleLit(items) => any(items),
            ExprKind::ArrayLit(ArrayLitKind::Repeat { value, count }) => any(&[*value, *count]),
            ExprKind::Concat(items) => items.iter().any(|&(x, _)| self.reads_runtime_value(x)),
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => false,
        }
    }

    /// Ad (yol ya da çağrılan fonksiyonun adı) derleme zamanı adı değil mi?
    fn reads_runtime_name(&self, e: Idx<Expr>) -> bool {
        self.res
            .resolutions
            .get(&e)
            .is_none_or(|&def| !names_a_compile_time_value(self.res.def_kind(def)))
    }
}

/// Tek kaynak (ADR-0151 Karar 1): bu türden bir ad derleme zamanında
/// bilinen bir değeri mi adlandırır? Pozitif liste; listede olmayan her
/// tür (yeni eklenecekler dahil) reset değerinde E2021 alır.
fn names_a_compile_time_value(kind: DefKind) -> bool {
    match kind {
        // Sabitler, generic const parametresi (örneklemede literale
        // dönüşür, ADR-0041), enum varyantı, tip ve struct adları.
        DefKind::Const
        | DefKind::GenericParam
        | DefKind::EnumVariant { .. }
        | DefKind::Struct
        | DefKind::Enum
        | DefKind::TypeAlias => true,
        // Fonksiyon modül sinyallerini göremez: değeri argümanlarından
        // gelir, argümanlar ayrıca denetlenir (`f(3)` main'de kabul).
        DefKind::Function => true,
        // Örüntü bağlaması değerini denetlenen sorgulanan ifadeden alır.
        DefKind::PatternBinding => true,
        // Hata kurtarma: ad zaten tanılandı (E1001), her kullanımla uyumlu.
        DefKind::Error => true,
        DefKind::Builtin(b) => builtin_is_pure(b),
        DefKind::Port { .. }
        | DefKind::Register
        | DefKind::Wire
        | DefKind::Instance
        | DefKind::LocalBinding
        | DefKind::LoopVar
        | DefKind::DomainParam
        | DefKind::Import
        | DefKind::Module
        | DefKind::Domain
        | DefKind::ExternModule => false,
    }
}

/// Yerleşik yalnız argümanlarının fonksiyonu mu? `prev()` ve `sync()`
/// bir sinyalin geçmiş ya da senkronlanmış değerini okur.
fn builtin_is_pure(b: BuiltinKind) -> bool {
    match b {
        BuiltinKind::Zext
        | BuiltinKind::Sext
        | BuiltinKind::Trunc
        | BuiltinKind::Concat
        | BuiltinKind::Replicate
        | BuiltinKind::PopCount
        | BuiltinKind::Clog2 => true,
        BuiltinKind::Prev | BuiltinKind::Sync | BuiltinKind::Sync3 => false,
    }
}
