//! W2019 (ADR-0199, #818): `& | ^` işleminin geniş işleneni dar yanın
//! genişliğine kesiliyor.
//!
//! Bit işlemi işlenenlerinin aralıklarının kesişimindedir
//! (type-inference.md §3.3); doğal genişliği kesişimin üst ucundan büyük
//! işlenen o genişliğe kesilir: `(a * b) | c` (u8) 8 bittir. v0.2.0'da
//! işlenen doğal genişliğinde girecek. O zamana kadar uyarı; girdi, tip ve
//! yazılan SV değişmez.
//!
//! Genişlik ve okuma W2018'inkidir: kesilen işlenen tiplenirken kaydedilir,
//! bölgesinin gezisi (`literal_tree::walk_region`) işlemin hesaplandığı
//! genişliği ve sonucun okunuşunu ([`ArmRead`]) getirir. Gezi ayrıdır:
//! W2018 ve E2010 kesilen işlenenlerden etkilenmez. Uyarının kuralı da
//! aynıdır (`arm_cut`): bağlam hesaplanandan çok bit okumuyorsa ya da
//! sonucun kesilmemiş değeri oraya sığıyorsa, ve okuyan genişliğe bağlı
//! değilse uyarı yoktur. Hiçbir gezinin uğramadığı işlem uyarı alır.
//!
//! W2015, W2016 ve W2018 ile aynı yerde çıkamaz: onlar aritmetiğin
//! işleneninde ve kolda durur, bir ifadenin tek ebeveyni vardır.

use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};
use volt_diagnostics::{a_an, lstr, Diagnostic, ErrorCode, LabeledSpan};

use super::arith_cut::combine;
use super::arm_cut::ArmRead;
use super::literal_tree::Walk;
use super::region::Context;
use super::width::{sign_prefix, IntMeet, MAX_INT_WIDTH};
use super::TypeChecker;
use crate::ty::TypeId;

/// Kesilen işlenen: v0.2.0'daki doğal genişliği en büyük olan.
#[derive(Clone, Copy)]
pub(super) struct CutOperand {
    operand: Idx<Expr>,
    /// Kesişimin üst ucu.
    common: Context,
    /// Kesişimin alt ucu: yanında daraltan bir dönüşüm olan Trit
    /// çarpımının kesildiği genişlik.
    least: u32,
    /// İşlenenin içindeki kesme de kalkınca değeri bugünkü tipine sığmıyor:
    /// `(a + b) + a` bugün 9, v0.2.0'da 10 bittir. Üretici böyle işleneni
    /// bugünkü tipinde hesaplar, bağlamın genişliği ona inmez.
    pub(super) outgrows: bool,
}

impl TypeChecker<'_, '_> {
    /// `op` (`& | ^`) `result` tipinde; v0.2.0'daki doğal genişliği ondan
    /// büyük işlenen kesiliyor.
    pub(super) fn note_cut_operand(
        &mut self,
        op: Idx<Expr>,
        operands: [(Idx<Expr>, TypeId); 2],
        result: TypeId,
    ) {
        // Üst düzey `const`'ın değerini const-eval kesin hesaplar.
        if self.in_const_item {
            return;
        }
        let Some((signed, least, common)) = self.types.int_range(result) else {
            return;
        };
        // v0.2.0'daki genişlik: içindeki kesmeler de kalkar, `(a + b) + a`
        // bugün 9, o gün 10 bittir.
        // Eşitse bugün de kesilen gösterilir.
        let [l, r] = operands.map(|(e, ty)| {
            let natural = self.types.int_range(ty).map_or(0, |(_, _, hi)| hi);
            ((self.uncut_width(e).unwrap_or(0), natural), e)
        });
        let ((width, _), operand) = if r.0 > l.0 { r } else { l };
        self.uncut_widths.insert(op, width);
        if width > u32::from(common) {
            let common = Context {
                signed,
                width: u32::from(common),
            };
            let cut = CutOperand {
                operand,
                common,
                least: u32::from(least),
                outgrows: self.outgrows_its_type(op),
            };
            self.cut_operands.insert(op, cut);
        }
    }

    /// İşlem `at`'ta hesaplanıyor: sonucu değiştirebilecek kesilen işleneni
    /// W2019 alır.
    pub(super) fn settle_cut_operand(&mut self, op: Idx<Expr>, at: Context, read: ArmRead) {
        let Walk::Operands(region) = self.walk else {
            return;
        };
        let Some(cut) = self.cut_operands.get(&op).copied() else {
            return;
        };
        let narrow = self.selects_a_product(cut.operand) || self.multiplies_a_product(op);
        let at = if cut.outgrows || narrow {
            at.narrowed_to(cut.common.width)
        } else if self.product_is_cut(op, cut.least) {
            at.narrowed_to(cut.least)
        } else {
            at
        };
        let harmless = !read.bound && (read.bits <= at.width || self.fits_uncut(op, at));
        self.cut_operands.remove(&op);
        if !harmless {
            // Trit çarpımı bölgesini kendi genişliğinde hesaplatabilir (#803),
            // `outgrows`'un işleneni kendi genişliğinde kalabilir; işlem ortak
            // genişlikten geniş hesaplanıyorsa o genişlikteki `let` öteki
            // işlenenle buluşmaz. Hiçbirinde bugünkü değeri koruyan yol
            // söylenmez.
            let keeps =
                at.width <= cut.common.width && !cut.outgrows && !self.holds_trit_product(region);
            self.warn_cut_operand(op, cut, at.width, keeps);
        }
    }

    /// Doğal genişliği sorulamayan `region`'un her işleminin en az bu
    /// genişlikte yapıldığı kesindir: içindeki kesen işlemlerin ortak
    /// genişliklerinin en darı. Kesen işlem yoksa `None`.
    pub(super) fn least_cut_context(&self, region: Idx<Expr>) -> Option<Context> {
        let mut least: Option<Context> = None;
        volt_ast::visit::walk_expr(self.ast, region, |e| {
            if let Some(cut) = self.cut_operands.get(&e) {
                least = Some(least.map_or(cut.common, |l| l.narrowed_to(cut.common.width)));
            }
        });
        least
    }

    /// `op`'un içinde, v0.2.0'daki değeri bugünkü tipine sığmayan bir
    /// `+ - *` var mı.
    fn outgrows_its_type(&mut self, op: Idx<Expr>) -> bool {
        let ast = self.ast;
        let mut sums = Vec::new();
        volt_ast::visit::walk_expr(ast, op, |e| {
            if let ExprKind::Binary { op, lhs, rhs } = &ast.exprs[e].kind {
                if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul) {
                    sums.push((e, *op, *lhs, *rhs));
                }
            }
        });
        sums.into_iter().any(|(e, op, lhs, rhs)| {
            let Some(today) = self.natural_context(e) else {
                return false;
            };
            if self.uncut_width(e).is_none_or(|w| w <= today.width) {
                return false;
            }
            let value = self
                .uncut_bounds(lhs)
                .zip(self.uncut_bounds(rhs))
                .and_then(|(l, r)| combine(op, l, r));
            !value.is_some_and(|(lo, hi)| today.holds(lo) && today.holds(hi))
        })
    }

    /// İşlenenlerin tipleri buluşmuyor, işlemi `at`'a yazılması kabul
    /// ettiriyor (ADR-0041): v0.2.0'da `at`'tan geniş kalan işlenen ortak
    /// genişlik ister, E2001 olur. `-x` ile `x`'in farkı böyledir.
    pub(super) fn leans_on_the_target(&self, lhs: Idx<Expr>, rhs: Idx<Expr>, at: Context) -> bool {
        if !self.walk.sees_operands() {
            return false;
        }
        // Hedefe itilen işlenenin kayıtlı tipi hedeftir; kendi tipi ayrıdır.
        let own = |e: Idx<Expr>| self.natural_types.get(&e).or(self.expr_types.get(&e));
        let (Some(&l), Some(&r)) = (own(lhs), own(rhs)) else {
            return false;
        };
        matches!(self.meet_int_ranges(l, r), IntMeet::Disjoint { .. })
            && self.uncut_width(lhs).max(self.uncut_width(rhs)) > Some(at.width)
    }

    /// Trit çarpımlı kolu olan seçim: üretici onu işlemin tipine keser.
    fn selects_a_product(&self, operand: Idx<Expr>) -> bool {
        !self.value_arms(operand).is_empty() && self.holds_trit_product(operand)
    }

    /// `op`'un içinde, bir çarpanı Trit çarpımı taşıyan çarpma var mı: çarpma
    /// kendi genişliğinde değil çarpanlarınınkinde yapılır.
    fn multiplies_a_product(&self, op: Idx<Expr>) -> bool {
        self.product_factors_width(op).is_some()
    }

    /// Öyle çarpmaların yapıldığı genişliklerin en darı.
    pub(super) fn product_factors_width(&self, op: Idx<Expr>) -> Option<u32> {
        let mut least: Option<u32> = None;
        // Literalin kendi genişliği yok: öteki çarpanınki geçerlidir.
        let typed = |e| {
            let range = self.types.int_range(*self.expr_types.get(&e)?)?;
            Some(u32::from(range.2))
        };
        volt_ast::visit::walk_expr(self.ast, op, |e| {
            if let ExprKind::Binary {
                op: BinOp::Mul,
                lhs,
                rhs,
            } = self.ast.exprs[e].kind
            {
                let multiplied = self.trit_product_side(e).is_none()
                    && (self.holds_trit_product(lhs) || self.holds_trit_product(rhs));
                if multiplied {
                    let width = typed(lhs).max(typed(rhs));
                    least = least.into_iter().chain(width).min();
                }
            }
        });
        least
    }

    /// Hiçbir gezinin uğramadığı kesilen işlenenler, yazıldıkları sırayla.
    pub(super) fn report_unread_operands(&mut self) {
        let mut left: Vec<(Idx<Expr>, CutOperand)> = self.cut_operands.drain().collect();
        left.sort_by_key(|&(e, _)| self.ast.exprs[e].span.start);
        for (op, cut) in left {
            self.warn_cut_operand(op, cut, cut.common.width, false);
        }
    }

    /// Bir Trit çarpımı, içinde durduğu işlemi kendi genişliğinde
    /// hesaplatır; işlemin tipine ancak yanında daraltan bir dönüşüm varsa
    /// kesilir (üreticinin `cut_garbling_operand`'ı, #604).
    fn product_is_cut(&self, op: Idx<Expr>, least: u32) -> bool {
        let ExprKind::Binary { lhs, rhs, .. } = self.ast.exprs[op].kind else {
            return false;
        };
        self.natural_context(op).is_none()
            && [lhs, rhs]
                .into_iter()
                .any(|e| self.narrows_inside(e, least))
    }

    /// `e`'nin bölgesinde `width` bitten geniş bir değeri kesen boyut
    /// dönüşümü olabilir mi: `as`, ya da kendi genişliğini taşıyan ifade
    /// (kaydırma, `~`, tipsiz `let`'in adı).
    fn narrows_inside(&self, e: Idx<Expr>, width: u32) -> bool {
        let wide = |e: Idx<Expr>| self.natural_context(e).is_none_or(|c| c.width > width);
        let kind = &self.ast.exprs[e].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if matches!(op, BinOp::Shl | BinOp::Shr) {
                return wide(e) || self.narrows_inside(*lhs, width);
            }
            return self.narrows_inside(*lhs, width) || self.narrows_inside(*rhs, width);
        }
        if let ExprKind::Unary { op, operand } = kind {
            return (*op == UnOp::BitNot && wide(e)) || self.narrows_inside(*operand, width);
        }
        if let ExprKind::Cast { expr, .. } = kind {
            return wide(*expr) || self.narrows_inside(*expr, width);
        }
        let arms = self.value_arms(e);
        if arms.is_empty() {
            return self.natural_context(e).is_some_and(|c| c.width > width);
        }
        arms.into_iter().any(|a| self.narrows_inside(a, width))
    }

    /// `at` bitte hesaplanan `op`'un kesilen işleneni; `keeps`: o
    /// genişlikteki `let`'in bugünkü değeri koruduğu biliniyor.
    fn warn_cut_operand(&mut self, op: Idx<Expr>, cut: CutOperand, at: u32, keeps: bool) {
        let CutOperand {
            operand, common, ..
        } = cut;
        let ast = self.ast;
        let ExprKind::Binary { op: symbol, .. } = &ast.exprs[op].kind else {
            return;
        };
        let (sym, p, shared) = (symbol.symbol(), sign_prefix(common.signed), common.width);
        let natural = self.uncut_width(operand).unwrap_or(shared);
        let message = if at > shared {
            // İşlenen burada kesilmiyor; değişen, işlemin genişliği.
            lstr!(en: "this '{sym}' is {shared} bits wide, the width that its operands share, and this operand is {natural} bits wide; from v0.2.0 the '{sym}' is as wide as its widest operand (#818)";
                  tr: "bu '{sym}' {shared} bit genişliğinde, işlenenlerinin ortak genişliği; bu işlenen ise {natural} bit; v0.2.0'dan başlayarak '{sym}' en geniş işleneni kadar geniş olacak (#818)")
        } else {
            lstr!(en: "this operand of '{sym}' is cut to {at} bits before the operation (its natural width is {natural}); from v0.2.0 it keeps its natural width (#818)";
                  tr: "'{sym}' işleminin bu işleneni işlemden önce {at} bite kesiliyor (doğal genişliği {natural}); v0.2.0'dan başlayarak doğal genişliğini koruyacak (#818)")
        };
        let help = if natural > MAX_INT_WIDTH {
            lstr!(en: "no integer type is {natural} bits wide yet (the widest is {MAX_INT_WIDTH}), so the cut cannot be avoided until the rule changes in v0.2.0; see issue #818";
                  tr: "henüz {natural} bit genişliğinde tam sayı tipi yok (en genişi {MAX_INT_WIDTH}); kesme, kural v0.2.0'da değişene kadar önlenemiyor; bkz. issue #818")
        } else {
            let mut help = lstr!(en: "put this operand in a 'let' with an explicit width: 'let v : {p}{natural} = …' with 'as {p}{natural}' on the other operand gives the v0.2.0 value now";
                                 tr: "bu işleneni genişliği açık bir 'let'e alın: 'let v : {p}{natural} = …' ve öteki işlenende 'as {p}{natural}' v0.2.0'ın değerini bugünden verir");
            if keeps {
                help.push_str(&lstr!(en: ", 'let v : {p}{at} = …' keeps today's value";
                                     tr: ", 'let v : {p}{at} = …' bugünkü değeri korur"));
            }
            help
        };
        let mut label = lstr!(en: "{} {natural}-bit value", a_an(u64::from(natural));
                              tr: "{natural} bitlik değer");
        if at <= shared {
            label.push_str(&lstr!(en: ", cut to {at} bits"; tr: ", {at} bite kesiliyor"));
        }
        self.cut_places.insert(operand);
        self.push_once(Diagnostic::warning(
            ErrorCode::W2019,
            message,
            LabeledSpan::primary(ast.exprs[operand].span, label),
            help,
        ));
    }
}
