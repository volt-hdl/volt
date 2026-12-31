//! W2015: `/` ya da `%`'nin işleneni bölmeden önce kesiliyor (ADR-0112,
//! #173; literal işlenenli bölmede ADR-0196, #787).
//!
//! İki yanı da literal olmayan bölmenin genişliği aralıkların kesişimidir
//! ve işlenenler tiplenince bilinir. Literal ise öteki yana uyarlanır (§4):
//! `(a + b) / 2` (u8) u8..u9'dur ve genişliğini bağlamı seçer. Böyle bir
//! bölme kaydedilir; onu saran, genişliği işlenenlerine geçen her işlem ve
//! yazılı hedef kaydı kendi genişliğine daraltır. Bağlam bitince
//! (karşılaştırma, kaydırma, `as`, hedef...) işlenen daraltılan genişlikten
//! genişse uyarı verilir.

use volt_ast::{BinOp, Expr, ExprKind, Idx};
use volt_diagnostics::{lstr, ErrorCode};

use super::arm_cut::ArmRead;
use super::region::Context;
use super::TypeChecker;
use crate::ty::TypeId;

/// `/` ya da `%`'nin bir işleneni ve bölmenin yapıldığı genişlik.
pub(super) struct DivisionOperand {
    op: BinOp,
    operand: Idx<Expr>,
    signed: bool,
    natural: u16,
    width: u16,
}

impl TypeChecker<'_, '_> {
    /// `op`'un öteki işleneni literal: bölmenin genişliği henüz bilinmiyor.
    /// Üst düzey `const`'ın değeri kesin hesaplanır, hiçbir şey kesilmez.
    pub(super) fn note_literal_division(&mut self, op: BinOp, operand: Idx<Expr>, ty: TypeId) {
        if !matches!(op, BinOp::Div | BinOp::Rem) || self.in_const_item {
            return;
        }
        if let Some((signed, _, natural)) = self.types.int_range(ty) {
            self.literal_divisions.push(DivisionOperand {
                op,
                operand,
                signed,
                natural,
                width: natural,
            });
        }
    }

    /// `from`'dan sonra kaydedilen bölmelerin sonucu `ty`'ye giriyor.
    pub(super) fn narrow_literal_divisions(&mut self, from: usize, ty: TypeId) {
        if let Some((_, _, width)) = self.types.int_range(ty) {
            for d in &mut self.literal_divisions[from..] {
                d.width = d.width.min(width);
            }
        }
    }

    /// `from`'dan sonra kaydedilen bölmelerin bağlamı bitti.
    pub(super) fn report_literal_divisions(&mut self, from: usize) {
        for d in self.literal_divisions.split_off(from) {
            self.warn_cut_division_operand(&d);
        }
    }

    /// Sentezlenen `expr`: genişliği işlenenlerine geçiyorsa içindeki
    /// bölmeleri daraltır, geçmiyorsa onların bağlamını bitirir.
    pub(super) fn settle_literal_divisions(&mut self, from: usize, expr: Idx<Expr>, ty: TypeId) {
        let passes = matches!(
            self.ast.exprs[expr].kind,
            ExprKind::If { .. }
                | ExprKind::Match { .. }
                | ExprKind::Binary {
                    op: BinOp::Div | BinOp::Rem,
                    ..
                }
        );
        if passes || self.passes_arith_demand(expr) {
            self.narrow_literal_divisions(from, ty);
        } else {
            self.report_literal_divisions(from);
        }
    }

    /// İki yanı da literal olmayan bölme: genişliği aralıkların kesişiminin
    /// üst ucudur (`hi`). İtilen bölme (check kipi, ADR-0041: işlenenler
    /// hedefe sığıyor) buraya gelmez, hiçbir şey kesilmez.
    pub(super) fn warn_cut_division_operands(
        &mut self,
        op: BinOp,
        operands: [(Idx<Expr>, TypeId); 2],
        signed: bool,
        width: u16,
    ) {
        let fits = |&(_, ty): &(_, TypeId)| {
            let range = self.types.int_range(ty);
            range.is_some_and(|(_, _, natural)| natural <= width)
        };
        // İki yan da ortak genişlikte: kesen, bölmenin sonucunu okuyan dar
        // bağlamdır (ADR-0200).
        if operands.iter().all(fits) {
            for (operand, ty) in operands {
                self.note_literal_division(op, operand, ty);
            }
            return;
        }
        for (operand, ty) in operands {
            if let Some((_, _, natural)) = self.types.int_range(ty) {
                self.warn_cut_division_operand(&DivisionOperand {
                    op,
                    operand,
                    signed,
                    natural,
                    width,
                });
            }
        }
    }

    /// `at`'ta yapılan bölmenin işleneni daha genişse W2015 alır; bölme
    /// yalnız alt bitlerini okur, içindeki toplamın eldesini görmez.
    pub(super) fn read_cut_division_operand(
        &self,
        operand: Idx<Expr>,
        at: Context,
        read: ArmRead,
    ) -> ArmRead {
        if self
            .natural_context(operand)
            .is_some_and(|own| own.width > at.width)
        {
            return ArmRead::new(operand, at.width, false);
        }
        read
    }

    /// Kural v0.2.0'da değişecek (#150); o zamana kadar uyarı.
    fn warn_cut_division_operand(&mut self, d: &DivisionOperand) {
        let width = d.width;
        if d.natural <= width {
            return;
        }
        // İletideki genişlik v0.2.0'ınkidir: işlenenin içindeki kesmeler de
        // kalkar.
        let natural = self.uncut_width(d.operand).unwrap_or(d.natural.into());
        self.cut_places.insert(d.operand);
        // Bölme işlenenin yalnız alt `width` bitini okur: içindeki en az
        // `width` bitte yapılan kesme (W2016) görünmez, W2015 yerini
        // gösterir.
        self.read_low_bits(d.operand, width);
        let span = self.ast.exprs[d.operand].span;
        let sym = d.op.symbol();
        let p = if d.signed { "i" } else { "u" };
        self.warning(
            ErrorCode::W2015,
            span,
            lstr!(en: "this operand of '{sym}' is cut to {width} bits before the division (its natural width is {natural}); the rule changes in v0.2.0 (#150)";
                  tr: "'{sym}' işleminin bu işleneni bölmeden önce {width} bite kesiliyor (doğal genişliği {natural}); kural v0.2.0'da değişecek (#150)"),
            lstr!(en: "a {natural}-bit value, divided at {width} bits";
                  tr: "{natural} bitlik değer, {width} bitte bölünüyor"),
            lstr!(en: "write the width explicitly, e.g. '(a + b) as {p}{natural} / (n as {p}{natural})' divides at {natural} bits and keeps every bit";
                  tr: "genişliği açıkça yazın: ör. '(a + b) as {p}{natural} / (n as {p}{natural})' {natural} bitte böler, hiçbir bit kesilmez"),
        );
    }
}
