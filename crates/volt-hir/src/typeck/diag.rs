//! Tanı üretimi yardımcıları (type-inference.md §7, §8).
//!
//! Tip denetleyicinin birden çok modülünden çağrılan ortak tanılar
//! burada toplanır; yalnız tek bir kuralın ürettiği tanılar o kuralın
//! yanında kalır. `error`/`warning` beş parçalı tanı şablonunu (kod,
//! konum, açıklama, etiket, öneri) tek çağrıya indirir.

use volt_ast::{Expr, ExprKind};
use volt_diagnostics::{
    a_an, lstr, Applicability, Diagnostic, ErrorCode, LabeledSpan, NoteKind, Suggestion,
};
use volt_span::Span;

use super::width::uint_max;
use super::{TypeChecker, WidthTarget};
use crate::ty::{Ty, TypeId};

impl TypeChecker<'_, '_> {
    /// Tanılardaki tip gösterimi — enum (ADR-0074) ve struct (ADR-0077)
    /// adlarıyla: `'P' and 'Q'`, `'struct' and 'struct'` değil.
    pub(super) fn show(&self, ty: TypeId) -> String {
        self.types.display_named(ty, &self.res.defs)
    }

    /// Tek birincil konumlu hata tanısı ekler.
    pub(super) fn error(
        &mut self,
        code: ErrorCode,
        span: Span,
        message: String,
        label: String,
        help: String,
    ) {
        self.diagnostics.push(Diagnostic::error(
            code,
            message,
            LabeledSpan::primary(span, label),
            help,
        ));
    }

    /// Tek birincil konumlu uyarı tanısı ekler.
    pub(super) fn warning(
        &mut self,
        code: ErrorCode,
        span: Span,
        message: String,
        label: String,
        help: String,
    ) {
        self.diagnostics.push(Diagnostic::warning(
            code,
            message,
            LabeledSpan::primary(span, label),
            help,
        ));
    }

    /// `span`'ı kaplayan ifade (öneri biçimi için; yalnız hata yolunda
    /// aranır).
    fn expr_at(&self, span: Span) -> Option<&Expr> {
        self.ast.exprs.iter().find(|e| e.span == span)
    }

    /// İfadenin ardına sonek (`[3:0] as u4`, ` as u4`) eklenebilir mi:
    /// sonek almayan biçimler (ikili, tekli, dönüşüm...) önce paranteze
    /// alınır.
    pub(super) fn takes_suffix(&self, span: Span) -> bool {
        self.expr_at(span).is_some_and(|e| {
            matches!(
                e.kind,
                ExprKind::Path(_)
                    | ExprKind::Index { .. }
                    | ExprKind::Range { .. }
                    | ExprKind::PartSelect { .. }
                    | ExprKind::Field { .. }
                    | ExprKind::Call { .. }
            )
        })
    }

    /// `span`'daki ifadenin ardına `suffix` ekleyen öneri; gerekirse
    /// ifade paranteze alınır.
    pub(super) fn suffix_fix(&self, span: Span, suffix: &str) -> Suggestion {
        let end = Span {
            start: span.end,
            ..span
        };
        if self.takes_suffix(span) {
            // suggestion-helper: suffix_fix
            Suggestion::replace(end, suffix, Applicability::MaybeIncorrect)
        } else {
            let start = Span {
                end: span.start,
                ..span
            };
            // suggestion-helper: suffix_fix
            Suggestion::replace(start, "(", Applicability::MaybeIncorrect)
                .and_replace(end, format!("){suffix}"))
        }
    }

    /// `span`'daki ifadeyi `(ifade as tip)` biçimine sokan öneri.
    pub(super) fn cast_fix(&self, span: Span, ty: &str) -> Suggestion {
        let start = Span {
            end: span.start,
            ..span
        };
        let end = Span {
            start: span.end,
            ..span
        };
        // suggestion-helper: cast_fix
        Suggestion::replace(start, "(", Applicability::MaybeIncorrect)
            .and_replace(end, format!(" as {ty})"))
    }

    /// Son eklenen tanıya düzeltme önerisi (ADR-0091).
    pub(super) fn suggest_last(&mut self, suggestion: Suggestion) {
        if let Some(d) = self.diagnostics.last_mut() {
            d.suggestions.push(suggestion);
        }
    }

    /// E2003 — beklenen/bulunan tip çifti.
    pub(super) fn err_type_mismatch(&mut self, expected: TypeId, actual: TypeId, span: Span) {
        let exp = self.show(expected);
        let act = self.show(actual);
        self.err_type_mismatch_msg(
            span,
            &lstr!(en: "type mismatch: expected '{exp}', found '{act}'"; tr: "tip uyumsuzluğu: '{exp}' bekleniyor, '{act}' bulundu"),
            &lstr!(en: "adapt the value to the target type; use an explicit cast with 'as' if needed"; tr: "değeri hedef tipe uyarlayın; gerekiyorsa 'as' ile açık dönüşüm yapın"),
        );
    }

    /// E2003 — özel açıklama ve öneriyle.
    pub(super) fn err_type_mismatch_msg(&mut self, span: Span, msg: &str, help: &str) {
        self.error(
            ErrorCode::E2003,
            span,
            msg.to_string(),
            lstr!(en: "mismatched types"; tr: "uyumsuz tip"),
            help.to_string(),
        );
    }

    /// E2003 — seçim (bit/aralık/parça) uygun olmayan bir tipe uygulandı.
    pub(super) fn err_not_selectable(&mut self, span: Span, msg: &str) {
        self.err_type_mismatch_msg(
            span,
            msg,
            &lstr!(en: "convert the value to a suitable type first"; tr: "önce değeri uygun bir tipe dönüştürün"),
        );
    }

    /// E2002 — ikili operatörde işaretli/işaretsiz karışımı.
    pub(super) fn err_sign_mismatch(&mut self, span: Span) {
        self.error(
            ErrorCode::E2002,
            span,
            lstr!(en: "cannot mix signed and unsigned"; tr: "işaretli ve işaretsiz karıştırılamaz"),
            lstr!(en: "signs differ"; tr: "işaretler farklı"),
            lstr!(en: "use an explicit cast with as"; tr: "as ile açık dönüşüm yapın"),
        );
    }

    /// E2001 — operand genişlikleri örtük birleştirilemez (§3.3, §8).
    /// Öneri: dar operand açıkça genişletilir (genişleme uyarı vermez).
    /// Öneri yalnız uygulanınca derlendiği bilinen bağlamda verilir
    /// (`width_target`, #170; ADR-0099 §2'nin gidiş-dönüşü); başka
    /// bağlamda help yolları yazar (bakımcı kararları, 2026-12-02):
    /// - değer geniş operanddan dar yazılı bir hedefe giriyor (C):
    ///   genişletilen ifade hedefte ikinci bir E2001 alır; help değerin alt
    ///   bitlerini açıkça seçmeyi ya da hedefi genişletmeyi yazar (ADR-0099
    ///   §2'nin iki E2001 biçimi);
    /// - değer bir `as`'ın işleneni (A1): genişletilen ifadenin doğal
    ///   genişliği dönüşüm hedefinden genişse W2010 alır; help alt bitleri
    ///   açıkça seçmeyi yazar;
    /// - değer bir karşılaştırmanın işleneni (B1): karşı yan başka
    ///   genişlikteyse E2003 ya da E2031 alır; help iki yanı aynı genişliğe
    ///   getirmeyi yazar.
    pub(super) fn operand_width_mismatch(&mut self, a: u16, b: u16, prefix: &str, span: Span) {
        let wide = a.max(b);
        let narrow = self.expr_at(span).and_then(|e| {
            if let ExprKind::Binary { lhs, rhs, .. } = e.kind {
                Some(self.ast.exprs[if a < b { lhs } else { rhs }].span)
            } else {
                None
            }
        });
        let widen = || lstr!(en: "widen the narrow operand: (expr as {prefix}{wide})"; tr: "dar operandı genişletin: (ifade as {prefix}{wide})");
        // (help, makine önerisi verilir mi)
        let (help, suggest) = match self.width_target {
            Some(WidthTarget::Written(target)) if target < wide => {
                let hi = target - 1;
                (
                    lstr!(en: "widen the narrow operand, (expr as {prefix}{wide}), and either keep the low {target} bits of the value explicitly, (value)[{hi}:0] as {prefix}{target}, or make the {target}-bit target at least {wide} bits wide";
                          tr: "dar operandı genişletin, (ifade as {prefix}{wide}); sonra ya değerin alt {target} bitini açıkça seçin, (değer)[{hi}:0] as {prefix}{target}, ya da {target} bitlik hedefi en az {wide} bit yapın"),
                    false,
                )
            }
            None | Some(WidthTarget::Written(_)) => (widen(), true),
            Some(WidthTarget::Cast(ty)) => {
                let dst = self.resolve_type_ref(ty);
                let help = if let Ty::UInt { width } | Ty::SInt { width } | Ty::Bits { width } =
                    *self.types.ty(dst)
                {
                    let hi = width.saturating_sub(1);
                    let shown = self.show(dst);
                    lstr!(en: "widen the narrow operand, (expr as {prefix}{wide}); if the value is wider than {width} bits, keep its low {width} bits explicitly: (value)[{hi}:0] as {shown}";
                          tr: "dar operandı genişletin, (ifade as {prefix}{wide}); değer {width} bitten genişse alt {width} bitini açıkça seçin: (değer)[{hi}:0] as {shown}")
                } else {
                    // Genişliği olmayan hedef (bool, enum, hata...): dönüşümün
                    // kendi kuralı ayrıca denetlenir.
                    widen()
                };
                (help, false)
            }
            Some(WidthTarget::Comparison) => (
                lstr!(en: "widen the narrow operand, (expr as {prefix}{wide}), and bring both sides of the comparison to the same width with as";
                      tr: "dar operandı genişletin, (ifade as {prefix}{wide}), ve karşılaştırmanın iki yanını as ile aynı genişliğe getirin"),
                false,
            ),
        };
        let mut diag = Diagnostic::error(
            ErrorCode::E2001,
            lstr!(en: "bit width mismatch: {prefix}{a} and {prefix}{b}"; tr: "bit genişliği uyumsuzluğu: {prefix}{a} ve {prefix}{b}"),
            LabeledSpan::primary(span, lstr!(en: "operand widths differ"; tr: "operand genişlikleri farklı")),
            help,
        )
        .with_note(
            NoteKind::Reason,
            lstr!(en: "different widths cannot be combined implicitly; widening requires extra wires and logic in hardware"; tr: "farklı genişlikler örtük birleştirilemez; genişletme donanımda ek tel ve mantık gerektirir"),
        );
        if let (Some(narrow), true) = (narrow, suggest) {
            // suggestion: e2001_operand_widths, e2001_operand_widths_in_chain
            diag = diag.with_suggestion(self.cast_fix(narrow, &format!("{prefix}{wide}")));
        }
        self.diagnostics.push(diag);
    }

    /// E2001 — örtük daraltma: `a` bitlik değer `b` bitlik hedefe
    /// sığmaz; kesme açık dönüşümle görünür kılınmalı (§5; ADR-0041:
    /// genişleme hedef tip yazılmışsa örtük, daraltma asla). Öneri alt
    /// bitleri seçip dönüştürür: `(ifade)[b-1:0] as uB` — `ifade as uB`
    /// daraltan dönüşüm olarak W2010 verirdi.
    pub(super) fn width_mismatch(&mut self, a: u16, b: u16, prefix: &str, span: Span) {
        let hi = b.saturating_sub(1);
        let (art_a, art_b) = (a_an(u64::from(a)), a_an(u64::from(b)));
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2001,
                lstr!(en: "{art_a} {a}-bit value does not fit in {art_b} {b}-bit target"; tr: "{a} bit değer {b} bit hedefe sığmaz"),
                LabeledSpan::primary(
                    span,
                    lstr!(en: "implicit narrowing is not allowed"; tr: "örtük daraltma yasak"),
                ),
                lstr!(en: "keep the low {b} bits explicitly: (expr)[{hi}:0] as {prefix}{b}"; tr: "alt {b} biti açıkça seçin: (ifade)[{hi}:0] as {prefix}{b}"),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "narrowing drops the upper bits; in hardware that truncation must be visible"; tr: "daraltma üst bitleri düşürür; donanımda bu kesme görünür olmalı"),
            )
            // suggestion: e2001_narrowing, e2001_narrowing_name, e2001_shorthand_field
            .with_suggestion(self.suffix_fix(span, &format!("[{hi}:0] as {prefix}{b}"))),
        );
    }

    /// E2006 — sabit indeks taban genişliğinin dışında.
    pub(super) fn index_out_of_bounds(&mut self, index: i128, width: u64, span: Span) {
        self.error(
            ErrorCode::E2006,
            span,
            lstr!(en: "index {index} out of bounds (width {width})"; tr: "indeks {index} sınır dışı (genişlik {width})"),
            lstr!(en: "invalid bit index"; tr: "geçersiz bit indeksi"),
            lstr!(en: "valid range: 0..{}", width.saturating_sub(1); tr: "geçerli aralık: 0..{}", width.saturating_sub(1)),
        );
    }

    /// E2010 — literal hedef tipin aralığına sığmıyor.
    pub(super) fn literal_overflow(&mut self, value: u128, ty: TypeId, span: Span) {
        let shown = self.show(ty);
        let max = match *self.types.ty(ty) {
            Ty::UInt { width } | Ty::UIntFlex { hi: width, .. } if width < 128 => {
                (1u128 << width) - 1
            }
            Ty::SInt { width } | Ty::SIntFlex { hi: width, .. } if width > 0 && width <= 128 => {
                (1u128 << (width - 1)) - 1
            }
            // `bits<N>` deseni 0..2^N − 1, `bool` deseni 0..=1 aralığındadır
            // (ADR-0173).
            Ty::Bits { width } => uint_max(width),
            Ty::Bool => 1,
            // Aralık dışı genişlik ya da tamsayı olmayan tip: üst sınır yok.
            Ty::UInt { .. }
            | Ty::SInt { .. }
            | Ty::Trit
            | Ty::Clock
            | Ty::Reset { .. }
            | Ty::Array { .. }
            | Ty::Tuple(_)
            | Ty::Struct(_)
            | Ty::Enum(_)
            | Ty::Instance(_)
            | Ty::Builtin { .. }
            | Ty::Delayed { .. }
            | Ty::IntLit
            | Ty::UIntFlex { .. }
            | Ty::SIntFlex { .. }
            | Ty::Error => u128::MAX,
        };
        self.error(
            ErrorCode::E2010,
            span,
            lstr!(en: "literal {value} does not fit in type {shown} (maximum {max})"; tr: "literal {value}, {shown} tipine sığmıyor (maksimum {max})"),
            lstr!(en: "value is outside the type's range"; tr: "değer tip aralığının dışında"),
            lstr!(en: "use a wider type or reduce the value"; tr: "daha geniş bir tip kullanın veya değeri küçültün"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{codes, diagnostics};

    #[test]
    fn type_mismatch_reports_both_types_and_five_parts() {
        let diags = diagnostics("module M {\n    in  a : bool\n    out y : u8\n\n    y = a\n}\n");
        let d = diags
            .iter()
            .find(|d| d.code.as_str() == "E2003")
            .expect("E2003 beklenir");
        assert!(
            d.message.contains("u8") && d.message.contains("bool"),
            "{}",
            d.message
        );
        assert!(d.help.as_deref().is_some_and(|h| !h.is_empty()));
        assert!(d.primary_span().is_some_and(|s| !s.label.is_empty()));
    }

    #[test]
    fn narrowing_carries_reason_note() {
        let diags = diagnostics("module M {\n    in  a : u16\n    out y : u8\n\n    y = a\n}\n");
        let d = diags
            .iter()
            .find(|d| d.code.as_str() == "E2001")
            .expect("E2001 beklenir");
        assert!(!d.notes.is_empty(), "gerekçe notu beklenir");
    }

    #[test]
    fn literal_overflow_is_e2010() {
        let c = codes(
            "module M {\n    in  a : u8\n    out y : u8\n\n    let _x = 300u8\n\n    y = a\n}\n",
        );
        assert!(c.contains(&"E2010"), "{c:?}");
    }
}
