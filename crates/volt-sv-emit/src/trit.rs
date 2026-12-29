//! Trit SV eşlemesi (ADR-0003: 2 bit işaretli depolama).
//!
//! Kodlama ikiye tümleyen i2'dir: +1 = `2'sb01`, 0 = `2'sb00`,
//! -1 = `2'sb11` (`2'sb10` kullanılmaz; literal E2011, sayısal → Trit
//! dönüşümü E2009 ile dışlanır). Bu kodlamada `-t`, `t as iN` ve
//! `t + t` (i3) sıradan işaretli aritmetiktir; yalnız çarpma özeldir:
//! `Trit * x` çarpan yerine seçici üretir — +1 → x, -1 → -x, 0 → 0
//! (type-inference.md §3.3 "ternary MAC").

use volt_ast::op_width::{is_arith, is_bitwise, value_arms};
use volt_ast::trit_code;
use volt_ast::{BinOp, Expr, ExprKind, Idx, NumBase, TypeRef, TypeRefKind, UnOp};

use crate::expr::{sv_prec, Sig, PREC_UNARY};
use crate::Emitter;

/// Bir Trit kodunun SV literali (`2'sb01`); genişlik, işaret ve kod
/// kodlama katmanından (`volt_ast::trit_code`, #436).
fn sv_code(code: u32) -> String {
    let width = trit_code::WIDTH;
    let sign = if trit_code::SIGNED { "s" } else { "" };
    format!("{width}'{sign}b{code:0digits$b}", digits = width as usize)
}

impl Emitter<'_> {
    /// Tip `Trit` ya da `[Trit; N]` mi (dizi elemanı da Trit taşır).
    pub(crate) fn is_trit_typeref(&self, ty: Idx<TypeRef>) -> bool {
        match &self.ast.types[crate::alias::resolve(self.ast, ty)].kind {
            TypeRefKind::Trit => true,
            TypeRefKind::Array { elem, .. } => self.is_trit_typeref(*elem),
            TypeRefKind::Bool
            | TypeRefKind::Clock
            | TypeRefKind::Reset(_)
            | TypeRefKind::UInt(_)
            | TypeRefKind::SInt(_)
            | TypeRefKind::Bits(_)
            | TypeRefKind::UIntN(_)
            | TypeRefKind::SIntN(_)
            | TypeRefKind::Tuple(_)
            | TypeRefKind::Path { .. }
            | TypeRefKind::Error => false,
        }
    }

    /// Adı Trit sinyali olarak kaydeder (port/wire/reg/let).
    pub(crate) fn note_trit(&mut self, name: &str, ty: Idx<TypeRef>) {
        if self.is_trit_typeref(ty) {
            self.trits.insert(name.to_string());
        }
    }

    /// İfade Trit değer mi üretir (#467, ADR-0178). Cevap tip denetiminin
    /// tablosundandır: tablo ifadeyi tanıyorsa (kendisi ya da fn açılımının
    /// kopyasıysa kökeni) onun dediği olur, sözdizimi `true` dese de.
    /// Çarpımın seçici olarak basılması (ADR-0062) ve Trit aritmetiğinin
    /// genişliği (ADR-0145) bu tek cevaba bağlıdır. Tablonun tanımadığı
    /// düğümde (fn açılımının hijyenle kopyaladığı ad yolu, ADR-0185) cevap
    /// [`Emitter::is_trit_by_shape`]'tendir (trit_shape.rs).
    pub(crate) fn is_trit(&self, idx: Idx<Expr>) -> bool {
        match self.checked_value(idx) {
            Some(_) => self.checked_trit(idx),
            None => self.is_trit_by_shape(idx),
        }
    }

    /// `Trit × iN` çarpımının iN yanı (type-inference.md §3.3: çarpım
    /// iN'dir, ternary MAC). Değeri Trit olan çarpım (`t * u`, `t * 1`)
    /// ve öteki ifadeler `None`.
    pub(crate) fn trit_product_int_side(&self, idx: Idx<Expr>) -> Option<Idx<Expr>> {
        let ExprKind::Binary {
            op: BinOp::Mul,
            lhs,
            rhs,
        } = self.ast.exprs[idx].kind
        else {
            return None;
        };
        if self.is_trit(idx) {
            return None;
        }
        match (self.is_trit(lhs), self.is_trit(rhs)) {
            (true, false) => Some(rhs),
            (false, true) => Some(lhs),
            (true, true) | (false, false) => None,
        }
    }

    /// `idx`'in SV bölgesindeki Trit çarpımlarının en genişi: aritmetik ve bit
    /// işleminin işlenenleri, kaydırmanın sol işleneni, `~`/`-` ve
    /// `if`/`match` kolları boyunca. Çarpım iN'de hesaplanır (ADR-0145),
    /// esnek iN'in doğal genişliğinde; işlem o genişliği aşağı çekmez
    /// (#803). Çarpım yoksa `None`.
    pub(crate) fn trit_product_width(&mut self, idx: Idx<Expr>) -> Option<u32> {
        if self.trit_product_int_side(idx).is_some() {
            return self.natural_sig(idx).map(|s| s.width);
        }
        let kind = &self.ast.exprs[idx].kind;
        let parts = if let ExprKind::Binary { op, lhs, rhs } = kind {
            if is_arith(*op) || is_bitwise(*op) {
                vec![*lhs, *rhs]
            } else if matches!(op, BinOp::Shl | BinOp::Shr) {
                vec![*lhs]
            } else {
                Vec::new()
            }
        } else if let ExprKind::Unary {
            op: UnOp::BitNot | UnOp::Neg,
            operand,
        } = kind
        {
            vec![*operand]
        } else {
            value_arms(kind).unwrap_or_default()
        };
        parts
            .into_iter()
            .filter_map(|e| self.trit_product_width(e))
            .max()
    }

    /// `Trit ± Trit` → i3 (taşma: +1 + +1 = +2); diğer durumlarda `None`.
    pub(crate) fn trit_sum_sig(&self, op: BinOp, lhs: Idx<Expr>, rhs: Idx<Expr>) -> Option<Sig> {
        (matches!(op, BinOp::Add | BinOp::Sub) && self.is_trit(lhs) && self.is_trit(rhs)).then_some(
            Sig {
                width: 3,
                signed: true,
            },
        )
    }

    /// `Trit * x` seçicisi; operandlardan biri Trit değilse `None`.
    /// `ctx`: çarpımın etkin bağlamı (x ve sıfır bu genişlikte basılır).
    pub(crate) fn try_emit_trit_mul(
        &mut self,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
        ctx: Option<Sig>,
    ) -> Option<String> {
        let (t, x) = if self.is_trit(lhs) {
            (lhs, rhs)
        } else if self.is_trit(rhs) {
            (rhs, lhs)
        } else {
            return None;
        };
        let span = self.ast.exprs[x].span;
        let sel = self.emit_in_own_type_prec(t, None, sv_prec(BinOp::Eq) + 1);
        let val = self.emit_operand(x, ctx, PREC_UNARY, false);
        let zero = self.fmt_int(0, NumBase::Dec, ctx, span);
        let (pos, neg) = (sv_code(trit_code::POS), sv_code(trit_code::NEG));
        Some(format!(
            "{sel} == {pos} ? {val} : ({sel} == {neg} ? -({val}) : {zero})"
        ))
    }
}
