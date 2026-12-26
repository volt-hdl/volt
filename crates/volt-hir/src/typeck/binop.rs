//! İkili operatörler (type-inference.md §3.3): aritmetik, bit düzeyi,
//! kaydırma, karşılaştırma, mantıksal.
//!
//! Aritmetik sonuçlar esnek genişlik aralığı taşır (`Ty::UIntFlex`/
//! `SIntFlex`, ADR-0025): `u8 + u8` doğal olarak `u9`'dur ama sayaç
//! deseni (`count <= count + 1`) taşma bitini atarak operand
//! genişliğine de uyarlanabilir.

use volt_ast::{BinOp, Expr, Idx};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

use super::reset_binding::ResetRead;
use super::width::{clamp_width, IntMeet};
use super::TypeChecker;
use crate::consteval::negative_shift_amount;
use crate::ty::{Ty, TypeId};

impl TypeChecker<'_, '_> {
    pub(super) fn synth_binary(
        &mut self,
        op: BinOp,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
        span: Span,
    ) -> TypeId {
        use BinOp::{
            Add, And, BitAnd, BitOr, BitXor, Div, Eq, Ge, Gt, Imp, Le, Lt, Mul, Ne, Or, Rem, Shl,
            Shr, Sub,
        };
        match op {
            Add | Sub | Mul | Div | Rem => self.synth_arith(op, lhs, rhs, span),
            BitAnd | BitOr | BitXor => self.synth_bitwise(lhs, rhs, span),
            Shl | Shr => self.synth_shift(op, lhs, rhs, span),
            Eq | Ne => self.synth_comparison(op, lhs, rhs, span),
            Lt | Gt | Le | Ge => self.synth_ordering(op, lhs, rhs, span),
            // a -> b ≡ !a || b: iki operand da Bool, sonuç Bool (ADR-0034).
            And | Or | Imp => self.synth_logical(lhs, rhs),
        }
    }

    /// Aritmetik (§3.3): taşma genişlemesi. Sonuç, operand genişliği ile
    /// genişlemiş doğal genişlik arasında esnektir (ADR-0025); sayaç
    /// deseni (`count <= count + 1`) böylece taşma bitini atabilir.
    fn synth_arith(&mut self, op: BinOp, lhs: Idx<Expr>, rhs: Idx<Expr>, span: Span) -> TypeId {
        let lt = self.synth(lhs);
        let rt = self.synth(rhs);
        self.arith_of(op, lhs, rhs, lt, rt, span)
    }

    /// Aritmetik sonuç, operand tipleri ZATEN sentezlenmişken — check
    /// modundaki genişleme yolu (`check_arith`) operandları bir kez
    /// sentezler; tanıların çiftlenmemesi için sentez burada tekrarlanmaz.
    pub(super) fn arith_of(
        &mut self,
        op: BinOp,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
        lt: TypeId,
        rt: TypeId,
        span: Span,
    ) -> TypeId {
        if self.types.is_error(lt) || self.types.is_error(rt) {
            return self.types.error();
        }
        // bits<N> aritmetiği her kombinasyonda yasak — literalden önce.
        if self.is_bits(lt) || self.is_bits(rt) {
            self.error(
                ErrorCode::E2004,
                span,
                lstr!(en: "cannot perform arithmetic on bits<N>"; tr: "bits<N> tipinde aritmetik yapılamaz"),
                lstr!(en: "bits is a raw bit vector, not a number"; tr: "bits ham bit vektörüdür, sayısal değil"),
                lstr!(en: "convert to a numeric type such as u8/i8"; tr: "u8/i8 gibi sayısal tipe dönüştürün"),
            );
            return self.types.error();
        }
        match (self.types.is_int_lit(lt), self.types.is_int_lit(rt)) {
            // Literal + literal → literal (§3.3); değeri check kipinde
            // katlanır (`check_literal_expr`). Sıfıra bölme burada: tipsiz
            // `let` gibi beklenen tipsiz konumda da açık hata (E2023).
            (true, true) => {
                self.check_literal_divisor(op, lhs, rhs, span);
                return self.types.int_lit();
            }
            // Literal somut tarafa uyarlanır (sınır denetimiyle).
            (true, false) => {
                if !self.adapt_literal_operand(lhs, rt) {
                    return self.err_arith_incompatible(lt, rt, span);
                }
                return self.arith_result(op, rt, rt, span);
            }
            (false, true) => {
                if !self.adapt_literal_operand(rhs, lt) {
                    return self.err_arith_incompatible(lt, rt, span);
                }
                return self.arith_result(op, lt, lt, span);
            }
            (false, false) => {}
        }
        if matches!(op, BinOp::Div | BinOp::Rem) {
            self.warn_cut_division_operands(op, lhs, rhs, lt, rt);
        } else {
            self.warn_cut_arith_operands(op, lhs, rhs, lt, rt);
        }
        self.arith_result(op, lt, rt, span)
    }

    /// W2015 (ADR-0112, #173): `/` ya da `%` aralıkların kesişiminde
    /// yapılır (§3.3, ADR-0025); doğal genişliği bu genişlikten geniş
    /// (esnek) işlenen bölmeden önce kesilir. Kural v0.2.0'da değişecek
    /// (#150); o zamana kadar uyarı. İtilen bölme (check kipi, ADR-0041:
    /// işlenenler hedefe sığıyor) buraya gelmez, hiçbir şey kesilmez.
    fn warn_cut_division_operands(
        &mut self,
        op: BinOp,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
        lt: TypeId,
        rt: TypeId,
    ) {
        let IntMeet::Common { signed, hi, .. } = self.meet_int_ranges(lt, rt) else {
            return;
        };
        let sym = if op == BinOp::Div { "/" } else { "%" };
        let p = if signed { "i" } else { "u" };
        for (e, t) in [(lhs, lt), (rhs, rt)] {
            let Some((_, _, natural)) = self.types.int_range(t) else {
                continue;
            };
            if natural <= hi {
                continue;
            }
            // Bölme işlenenin yalnız alt `hi` bitini okur: içindeki en az
            // `hi` bitte yapılan kesme (W2016) görünmez, W2015 yerini
            // gösterir.
            self.read_low_bits(e, hi);
            let span = self.ast.exprs[e].span;
            self.warning(
                ErrorCode::W2015,
                span,
                lstr!(en: "this operand of '{sym}' is cut to {hi} bits before the division (its natural width is {natural}); the rule changes in v0.2.0 (#150)";
                      tr: "'{sym}' işleminin bu işleneni bölmeden önce {hi} bite kesiliyor (doğal genişliği {natural}); kural v0.2.0'da değişecek (#150)"),
                lstr!(en: "a {natural}-bit value, divided at {hi} bits";
                      tr: "{natural} bitlik değer, {hi} bitte bölünüyor"),
                lstr!(en: "write the width explicitly, e.g. '(a + b) as {p}{natural} / (n as {p}{natural})' divides at {natural} bits and keeps every bit";
                      tr: "genişliği açıkça yazın: ör. '(a + b) as {p}{natural} / (n as {p}{natural})' {natural} bitte böler, hiçbir bit kesilmez"),
            );
        }
    }

    pub(super) fn arith_result(&mut self, op: BinOp, lt: TypeId, rt: TypeId, span: Span) -> TypeId {
        let (signed, lo, hi) = match self.operand_range(lt, rt, span) {
            Ok(Some(range)) => range,
            Ok(None) => return self.trit_arith_result(op, lt, rt, span),
            Err(error) => return error,
        };
        // Toplama/çıkarma 1 bit, çarpma genişlik kadar genişler;
        // bölme/mod genişlemez. Sonuç MAX_WIDTH ile sınırlı.
        let natural = match op {
            BinOp::Add | BinOp::Sub => clamp_width(u32::from(hi) + 1),
            BinOp::Mul => clamp_width(u32::from(hi) * 2),
            BinOp::Div | BinOp::Rem => hi,
            BinOp::BitAnd
            | BinOp::BitOr
            | BinOp::BitXor
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::Eq
            | BinOp::Ne
            | BinOp::Lt
            | BinOp::Gt
            | BinOp::Le
            | BinOp::Ge
            | BinOp::And
            | BinOp::Or
            | BinOp::Imp => {
                unreachable!(
                    "arith_result yalnız aritmetik işleçlerle çağrılır (synth_arith/check_arith)"
                )
            }
        };
        self.flex(signed, lo, natural)
    }

    /// Trit kuralları (§3.3): çarpım kapalı ({-1,0,1} içinde kalır),
    /// toplam/fark i3'e taşar, ternary MAC deseninde işaretli genişlik
    /// korunur; kalan kombinasyonlar E2003.
    fn trit_arith_result(&mut self, op: BinOp, lt: TypeId, rt: TypeId, span: Span) -> TypeId {
        let l_trit = matches!(self.types.ty(lt), Ty::Trit);
        let r_trit = matches!(self.types.ty(rt), Ty::Trit);
        match (l_trit, r_trit) {
            (true, true) => match op {
                BinOp::Mul => self.types.intern(Ty::Trit),
                // +1 + +1 = +2 kümeden çıkar → i3'e genişle.
                BinOp::Add | BinOp::Sub => self.types.intern(Ty::SInt { width: 3 }),
                BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::Shl
                | BinOp::Shr
                | BinOp::Eq
                | BinOp::Ne
                | BinOp::Lt
                | BinOp::Gt
                | BinOp::Le
                | BinOp::Ge
                | BinOp::And
                | BinOp::Or
                | BinOp::Imp => {
                    unreachable!(
                        "trit_arith_result yalnız aritmetik işleçlerle çağrılır (arith_result)"
                    )
                }
                BinOp::Div | BinOp::Rem => {
                    self.err_type_mismatch_msg(
                        span,
                        &lstr!(en: "this operator is not defined for Trit"; tr: "bu operatör Trit tipinde tanımlı değil"),
                        &lstr!(en: "Trit only supports *, + and -"; tr: "Trit yalnız *, + ve - destekler"),
                    );
                    self.types.error()
                }
            },
            (true, false) | (false, true) => {
                let other = if l_trit { rt } else { lt };
                if op == BinOp::Mul {
                    if let Some((true, _, _)) = self.types.int_range(other) {
                        return other;
                    }
                }
                let shown = self.show(other);
                self.err_type_mismatch_msg(
                    span,
                    &lstr!(en: "this operation is not defined between Trit and '{shown}'"; tr: "Trit ile '{shown}' arasında bu işlem tanımlı değil"),
                    &lstr!(en: "Trit can only be multiplied with a signed type (iN); convert with as if needed"; tr: "Trit yalnız işaretli tiple (iN) çarpılabilir; gerekirse as ile dönüştürün"),
                );
                self.types.error()
            }
            (false, false) => self.err_arith_incompatible(lt, rt, span),
        }
    }

    /// Bit düzeyi (§3.3): genişlemez; aynı genişlik zorunlu.
    fn synth_bitwise(&mut self, lhs: Idx<Expr>, rhs: Idx<Expr>, span: Span) -> TypeId {
        let lt = self.synth(lhs);
        let rt = self.synth(rhs);
        if self.types.is_error(lt) || self.types.is_error(rt) {
            return self.types.error();
        }
        match (self.types.is_int_lit(lt), self.types.is_int_lit(rt)) {
            (true, true) => return self.types.int_lit(),
            (true, false) => return self.bitwise_with_literal(lhs, rt, lt, rt, span),
            (false, true) => return self.bitwise_with_literal(rhs, lt, lt, rt, span),
            (false, false) => {}
        }
        match (self.types.ty(lt), self.types.ty(rt)) {
            (Ty::Bool, Ty::Bool) => self.types.bool_ty(),
            (&Ty::Bits { width: a }, &Ty::Bits { width: b }) => {
                if a == b {
                    return lt;
                }
                self.error(
                    ErrorCode::E2001,
                    span,
                    lstr!(en: "bit width mismatch: bits<{a}> and bits<{b}>"; tr: "bit genişliği uyumsuzluğu: bits<{a}> ve bits<{b}>"),
                    lstr!(en: "operand widths differ"; tr: "operand genişlikleri farklı"),
                    lstr!(en: "make the operand widths equal"; tr: "operand genişliklerini eşitleyin"),
                );
                self.types.error()
            }
            _ => match self.operand_range(lt, rt, span) {
                // GENİŞLEMEZ: ortak aralık aynen korunur.
                Ok(Some((signed, lo, hi))) => self.flex(signed, lo, hi),
                Ok(None) => self.err_bitwise_incompatible(lt, rt, span),
                Err(error) => error,
            },
        }
    }

    /// Bit düzeyi işlemde literal operand: karşı taraf tam sayıysa ona
    /// uyarlanır (sınır denetimiyle), değilse E2003.
    fn bitwise_with_literal(
        &mut self,
        literal: Idx<Expr>,
        target: TypeId,
        lt: TypeId,
        rt: TypeId,
        span: Span,
    ) -> TypeId {
        if self.types.int_range(target).is_some() {
            self.check_operand(literal, target);
            target
        } else {
            self.err_bitwise_incompatible(lt, rt, span)
        }
    }

    /// Kaydırma (§3.3): sonuç sol operandın tipi, genişlemez. Sabit
    /// miktar sol genişliğe eşit ya da büyükse W2013; etiketi değeri söyler
    /// (ADR-0120): işaretli `>>` işaret bitiyle dolar, gerisi 0.
    fn synth_shift(&mut self, op: BinOp, lhs: Idx<Expr>, rhs: Idx<Expr>, span: Span) -> TypeId {
        let lt = self.synth(lhs);
        // #170: miktarın değeri hedefe girmez (`width_target`).
        let outer = self.width_target.take();
        let rt = self.synth(rhs);
        self.width_target = outer;
        if self.types.is_error(lt) {
            return self.types.error();
        }
        let lhs_ok = self.types.int_range(lt).is_some()
            || matches!(self.types.ty(lt), Ty::Bits { .. } | Ty::IntLit);
        if !lhs_ok {
            let shown = self.show(lt);
            self.err_type_mismatch_msg(
                span,
                &lstr!(en: "type '{shown}' cannot be shifted"; tr: "'{shown}' tipi kaydırılamaz"),
                &lstr!(en: "shifts are only defined for uN, iN and bits<N>"; tr: "kaydırma yalnız uN, iN ve bits<N> tiplerinde tanımlı"),
            );
            return self.types.error();
        }
        // Sabit değerlendirmenin 128 ve üstü miktara verdiği E2024 de
        // miktarı reddeder: W2013 ayrıca çıkmaz (#542; ADR-0149 Karar 2).
        if self.reject_shift_amount(op, lt, rhs, rt, span) || self.ev.rejected_shift(span) {
            // Spec: sonuç yine sol operandın tipidir.
            return lt;
        }
        if let (Some(width), Some(amount)) = (self.types.width_of(lt), self.try_const_eval(rhs)) {
            if amount >= i128::from(width) {
                let sign_fill =
                    op == BinOp::Shr && self.types.int_range(lt).is_some_and(|(signed, ..)| signed);
                let label = if sign_fill {
                    lstr!(en: "every bit becomes the sign bit: the result is 0 for a non-negative value, -1 for a negative one"; tr: "her bit işaret biti olur: sonuç negatif olmayan değerde 0, negatif değerde -1")
                } else {
                    lstr!(en: "all bits are shifted out, the result is always 0"; tr: "tüm bitler dışarı kayar, sonuç hep 0")
                };
                self.warning(
                    ErrorCode::W2013,
                    span,
                    lstr!(en: "shift amount {amount} exceeds the width of {width} bits"; tr: "kaydırma miktarı {amount}, {width} bit genişliği aşıyor"),
                    label,
                    lstr!(en: "keep the amount in the range 0..{width}"; tr: "miktarı 0..{width} aralığında tutun"),
                );
            }
        }
        lt
    }

    /// Kaydırma miktarının kuralı, tek yerde (ADR-0137, ADR-0149), bu
    /// sırayla: miktar sayısal olmalı (§3.3; Trit, `bits<N>`, `bool` E2003);
    /// işaretsiz olmalı (#480): tipi işaretli tamsayı (`iN`, esnek `iN`) olan
    /// miktar E2003, kural tipe bakar; değeri derleme zamanında bilinen
    /// miktar negatif olamaz (#488, ADR-0149 Karar 6): E2024. SV miktarı
    /// işaretsiz okur; negatif bir değer büyük bir miktar kadar kaydırırdı.
    /// Değer kuralı tipe bakmaz (ADR-0167 Karar 5, #490): `const K : u8 =
    /// 3` ile `x >> (K - 4)` -1'dir, üretici onu çıplak -1 yazardı (2^32 -
    /// 1 bit). `as` ve `~` değeri tipin genişliğinde verir (ADR-0167 Karar
    /// 2 ve 3): `x >> (S as u8)` (S : i8 = -1) 255, `x >> ~B` (B : u8 = 5)
    /// 250'dir.
    /// Değeri i128'e sığmayan literal tipli miktar (`x >> (1 << 127)`)
    /// derleme zamanı taşmasıdır: sabit değerlendirmenin E2022'si bildirilir
    /// (ADR-0167 Karar 4, #422). Tipli miktarın taşması bildirilmez: tip
    /// kuralı onu kendi genişliğinde hesaplar (`A << 127`, A : u8, 0'dır;
    /// W2013 iç kaydırmada). Üst düzey `const`'ta negatif miktarı ve
    /// taşmayı const-eval bildirir (E2024, E2022, `in_const_item`).
    /// Reddederse `true`.
    fn reject_shift_amount(
        &mut self,
        op: BinOp,
        lt: TypeId,
        rhs: Idx<Expr>,
        rt: TypeId,
        span: Span,
    ) -> bool {
        if self.types.is_error(rt) {
            return false;
        }
        let literal = self.types.is_int_lit(rt);
        if !literal {
            let Some((_, _, width)) = self.types.int_range(rt) else {
                let shown = self.show(rt);
                self.err_type_mismatch_msg(
                    span,
                    &lstr!(en: "shift amount must be numeric, found '{shown}'"; tr: "kaydırma miktarı sayısal olmalı, '{shown}' bulundu"),
                    &lstr!(en: "provide the amount as uN/iN or as a constant"; tr: "miktarı uN/iN tipinde ya da sabit olarak verin"),
                );
                return true;
            };
            if self.types.is_signed(rt) {
                self.signed_shift_amount_error(op, lt, rhs, rt, u32::from(width));
                // Üst düzey `const`'ta sabit değerlendirme aynı miktara
                // E2024 vermiş olabilir (negatif ya da 128 ve üstü); tek
                // hataya tek tanı (#542, ADR-0149 Karar 6'nın sırası).
                let amount = self.ast.exprs[rhs].span;
                self.ev.withdraw_shift_amount_error(span, amount);
                return true;
            }
        }
        if self.in_const_item {
            return false;
        }
        let value = if literal {
            self.const_eval_keeping_overflow(rhs)
        } else {
            self.try_const_eval(rhs)
        };
        match value {
            Some(value) if value < 0 => {
                // Negatif sabit miktarın E2024'ü (#488, ADR-0149 Karar 6);
                // metin sabit değerlendirmeyle ortak, tek yerde (#491).
                let amount = self.ast.exprs[rhs].span;
                self.diagnostics
                    .push(negative_shift_amount(op, value, amount));
                true
            }
            _ => false,
        }
    }

    /// İşaretli miktarın E2003'ü (#480, ADR-0149). Yardım miktarı aynı
    /// genişlikte (`natural`, esnek tipte doğal genişlik) işaretsize
    /// çevirir: bitler aynı kalır, bugünkü SV okuması kaynakta yazılı olur.
    /// Yazılı tamsayı tipi en çok 64 bittir; daha geniş miktar `u64`'e
    /// çevrilir. Genişlik kadar ya da daha fazla kaydırmanın sonucu
    /// ADR-0120'dendir.
    fn signed_shift_amount_error(
        &mut self,
        op: BinOp,
        lt: TypeId,
        rhs: Idx<Expr>,
        rt: TypeId,
        natural: u32,
    ) {
        let shown = self.show(rt);
        let width = natural.min(64);
        let max = u64::MAX >> (64 - width);
        let sym = op.symbol();
        let sign_fill = op == BinOp::Shr && self.types.is_signed(lt);
        let result = if sign_fill {
            lstr!(en: "fills every bit with the sign bit"; tr: "her biti işaret biti yapar")
        } else {
            lstr!(en: "gives 0"; tr: "0 verir")
        };
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2003,
                lstr!(en: "a shift amount must be unsigned, found '{shown}'"; tr: "kaydırma miktarı işaretsiz olmalı, bulunan '{shown}'"),
                LabeledSpan::primary(
                    self.ast.exprs[rhs].span,
                    lstr!(en: "a negative value of this amount would shift by a large amount"; tr: "bu miktarın negatif bir değeri büyük bir miktar kadar kaydırırdı"),
                ),
                lstr!(en: "convert the amount explicitly to an unsigned number of the same width: x {sym} (i as u{width}) for i : {shown}; -1 as u{width} is {max}, and a shift by the width of x or more {result}";
                      tr: "miktarı açıkça aynı genişlikte işaretsiz bir sayıya çevirin: i : {shown} için x {sym} (i as u{width}); -1 as u{width} = {max}, ve x'in genişliği kadar ya da daha fazla kaydırma {result}"),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "SystemVerilog reads a shift amount as an unsigned number, so a negative value shifts by a large amount without a diagnostic";
                      tr: "SystemVerilog kaydırma miktarını işaretsiz bir sayı olarak okur; bu yüzden negatif bir değer tanısız olarak büyük bir miktar kadar kaydırır"),
            ),
        );
    }

    /// Karşılaştırma (§3.3): sonuç her zaman Bool; operandlar aynı tipe
    /// birleştirilmeli, uyumsuzluk E2003.
    fn synth_comparison(
        &mut self,
        op: BinOp,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
        span: Span,
    ) -> TypeId {
        let lt = self.synth(lhs);
        let rt = self.synth(rhs);
        self.unify_for_comparison(op, lhs, rhs, lt, rt, span);
        self.types.bool_ty()
    }

    /// Sıralama (§3.3) — enum değerleri sıralanamaz (ADR-0074 Karar 3):
    /// sıra kodlamaya bağlıdır, açık değerli enum'da bildirim sırasından
    /// ayrışır. Açık yazım `s as u4 < 8`.
    fn synth_ordering(&mut self, op: BinOp, lhs: Idx<Expr>, rhs: Idx<Expr>, span: Span) -> TypeId {
        let lt = self.synth(lhs);
        let rt = self.synth(rhs);
        let struct_side = [lt, rt]
            .into_iter()
            .find(|&t| matches!(self.types.ty(t), Ty::Struct(_)));
        let enum_side = [lt, rt]
            .into_iter()
            .find(|&t| matches!(self.types.ty(t), Ty::Enum(_)));
        if let Some(t) = struct_side {
            // ADR-0077 Karar 4: struct sıralamasının anlamı tanımsız.
            let shown = self.show(t);
            let sym = op.symbol();
            self.err_type_mismatch_msg(
                span,
                &lstr!(en: "struct '{shown}' values cannot be ordered with '{sym}'"; tr: "'{shown}' struct değerleri '{sym}' ile sıralanamaz"),
                &lstr!(en: "compare structs with == / !=, compare a field (p.a {sym} ...), or convert explicitly: (p as uN) {sym} ..."; tr: "struct'ları == / != ile karşılaştırın, bir alanı karşılaştırın (p.a {sym} ...) ya da açıkça dönüştürün: (p as uN) {sym} ..."),
            );
        } else if let Some(t) = enum_side {
            let shown = self.show(t);
            let sym = op.symbol();
            self.err_type_mismatch_msg(
                span,
                &lstr!(en: "enum '{shown}' values cannot be ordered with '{sym}'"; tr: "'{shown}' enum değerleri '{sym}' ile sıralanamaz"),
                &lstr!(en: "compare variants with == / !=, or compare the codes explicitly: (x as uN) {sym} ..."; tr: "varyantları == / != ile karşılaştırın ya da kodları açıkça karşılaştırın: (x as uN) {sym} ..."),
            );
        } else {
            self.unify_for_comparison(op, lhs, rhs, lt, rt, span);
        }
        self.types.bool_ty()
    }

    fn unify_for_comparison(
        &mut self,
        op: BinOp,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
        lt: TypeId,
        rt: TypeId,
        span: Span,
    ) {
        // ADR-0065 R3 (#356): reset karşılaştırılamaz; `rst == rst` aynı
        // tipte olduğundan aşağıdaki birleştirmeden geçerdi. Tek tanı.
        if self.reject_reset_as_data(lhs, lt, ResetRead::Comparison)
            || self.reject_reset_as_data(rhs, rt, ResetRead::Comparison)
        {
            return;
        }
        if lt == rt || self.types.is_error(lt) || self.types.is_error(rt) {
            return;
        }
        // Literal karşı tarafın tipine uyarlanır.
        if self.types.is_int_lit(lt) && self.is_literal_adaptable(rt) {
            self.check_operand(lhs, rt);
            return;
        }
        if self.types.is_int_lit(rt) && self.is_literal_adaptable(lt) {
            self.check_operand(rhs, lt);
            return;
        }
        if let IntMeet::Common { signed, .. } = self.meet_int_ranges(lt, rt) {
            self.check_comparison_widths(op, lhs, rhs, lt, rt, signed, span);
            return;
        }
        let l = self.show(lt);
        let r = self.show(rt);
        self.err_type_mismatch_msg(
            span,
            &lstr!(en: "comparison operands must have the same type: '{l}' and '{r}'"; tr: "karşılaştırma operandları aynı tipte olmalı: '{l}' ile '{r}'"),
            &lstr!(en: "convert the operands to the same type with as"; tr: "operandları as ile aynı tipe getirin"),
        );
    }

    /// Mantıksal (§3.3): iki operand da Bool, sonuç Bool.
    fn synth_logical(&mut self, lhs: Idx<Expr>, rhs: Idx<Expr>) -> TypeId {
        let bool_ty = self.types.bool_ty();
        self.check(lhs, bool_ty);
        self.check(rhs, bool_ty);
        bool_ty
    }

    // ═══ İkili operatör yardımcıları ══════════════════════════════

    /// Literal operandı somut sayısal tipe uyarlar; hedef sayısal
    /// değilse false döner (çağıran uyumsuzluk hatası verir).
    fn adapt_literal_operand(&mut self, expr: Idx<Expr>, target: TypeId) -> bool {
        let ok = self.is_literal_adaptable(target);
        if ok {
            self.check_operand(expr, target);
        }
        ok
    }

    fn err_arith_incompatible(&mut self, lt: TypeId, rt: TypeId, span: Span) -> TypeId {
        let l = self.show(lt);
        let r = self.show(rt);
        self.err_type_mismatch_msg(
            span,
            &lstr!(en: "incompatible arithmetic operands: '{l}' and '{r}'"; tr: "aritmetik operandları uyumsuz: '{l}' ile '{r}'"),
            &lstr!(en: "convert the operands to the same numeric type"; tr: "operandları aynı sayısal tipe getirin"),
        );
        self.types.error()
    }

    fn err_bitwise_incompatible(&mut self, lt: TypeId, rt: TypeId, span: Span) -> TypeId {
        let l = self.show(lt);
        let r = self.show(rt);
        self.err_type_mismatch_msg(
            span,
            &lstr!(en: "bitwise operator is not defined for '{l}' and '{r}'"; tr: "bit düzeyi operatör '{l}' ile '{r}' tipinde tanımlı değil"),
            &lstr!(en: "bitwise operations require bool, uN, iN or bits<N>"; tr: "bit düzeyi işlemler bool, uN, iN ve bits<N> ister"),
        );
        self.types.error()
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{codes, def_ty};

    const PORTS: &str =
        "    in  a : u8\n    in  b : u8\n    in  s : i8\n    in  w : bits<8>\n    out y : u8\n";

    fn module(body: &str) -> String {
        format!("module M {{\n{PORTS}\n{body}\n    y = a\n}}\n")
    }

    #[test]
    fn addition_widens_by_one_bit_and_multiplication_doubles() {
        let src = module("    let _sum = a + b\n    let _prod = a * b");
        assert_eq!(def_ty(&src, "_sum"), "u9");
        assert_eq!(def_ty(&src, "_prod"), "u16");
    }

    #[test]
    fn bitwise_keeps_operand_width() {
        assert_eq!(def_ty(&module("    let _and = a & b"), "_and"), "u8");
    }

    #[test]
    fn mixed_signs_are_e2002_in_arithmetic_and_bitwise() {
        assert!(codes(&module("    let _x = a + s")).contains(&"E2002"));
        assert!(codes(&module("    let _x = a | s")).contains(&"E2002"));
    }

    #[test]
    fn arithmetic_on_bits_is_e2004() {
        assert!(codes(&module("    let _x = w + w")).contains(&"E2004"));
    }

    #[test]
    fn shift_keeps_left_type_and_warns_when_amount_exceeds_width() {
        let src = module("    let _sh = a << 9");
        assert_eq!(def_ty(&src, "_sh"), "u8");
        assert!(codes(&src).contains(&"W2013"));
    }

    #[test]
    fn comparison_is_bool_and_rejects_unrelated_types() {
        assert_eq!(def_ty(&module("    let _c = a < b"), "_c"), "bool");
        assert!(codes(&module("    let _c = a == w")).contains(&"E2003"));
    }
}
