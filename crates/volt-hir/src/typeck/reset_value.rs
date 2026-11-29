//! Register'ın reset değeri derleme zamanı sabitidir (ADR-0151; ADR-0077
//! Karar 4'ün bütün tiplere genişlemesi, #209).
//!
//! Reset değeri reset etkinken yüklenir. Bir sinyal olsaydı alan (E3001)
//! ve güven (E3009) denetimlerini atlardı, asenkron reset'te de sentez
//! standart bir flop üretmezdi. Sabit bir değer hiçbir saat alanına ve
//! güven seviyesine ait değildir; `domain/walk.rs`'in "init sabittir"
//! varsayımı ve `trust.rs`'in reg bildirimini atlaması bu kurala dayanır.
//! Kural tek yerdedir: struct da öteki tipler de buradan geçer.

use volt_ast::{Expr, ExprKind, Idx, RegDecl};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};

use super::TypeChecker;
use crate::ty::{Ty, TypeId};
use crate::ConstValue;

impl TypeChecker<'_, '_> {
    /// E2021 — reset değeri tip denetiminin sabit değerlendiricisiyle bir
    /// değer vermiyorsa (`const`, enum varyantı, sabitlerden kurulan
    /// literal ve ifadeler değer verir; port, `let`, register, `wire`,
    /// örnek çıkışı vermez; sabitten bit ya da aralık seçimi de bugün
    /// vermez, ADR-0151 Sınırlar).
    ///
    /// Hiç örneklenmemiş generic şablonda kural uygulanmaz: parametrelerin
    /// değeri yoktur, şablondan SV üretilmez (W1006); her örnek yerine
    /// koymadan sonra denetlenir.
    pub(super) fn check_reset_value(&mut self, r: &RegDecl, ty: TypeId) {
        if self.in_template {
            return;
        }
        let before = self.ev.diagnostics.len();
        let value = self.ev.const_eval(r.init);
        self.ev.diagnostics.truncate(before);
        if !matches!(value, ConstValue::Error) {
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
        let help = if self.selects_from_constant(r.init) {
            lstr!(en: "a bit or range selection of a constant is not evaluated at compile time yet: write its value directly (for example = 0x5); to load a signal instead, reset '{name}' to {constant} and load the signal in an 'on' block";
                  tr: "bir sabitten bit ya da aralık seçimi derleme zamanında henüz değerlendirilmiyor: değeri doğrudan yazın (örneğin = 0x5); bunun yerine bir sinyal yüklemek için '{name}' register'ını {constant} resetleyin ve sinyali bir 'on' bloğunda yükleyin")
        } else {
            lstr!(en: "reset '{name}' to {constant} and load the signal in an 'on' block; to load it once, one cycle after reset is released: reg started : bool = false; on clk {{ started <= true; if !started {{ {name} <= <signal> }} }}";
                  tr: "'{name}' register'ını {constant} resetleyin ve sinyali bir 'on' bloğunda yükleyin; reset bırakıldıktan bir çevrim sonra bir kez yüklemek için: reg started : bool = false; on clk {{ started <= true; if !started {{ {name} <= <sinyal> }} }}")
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
                help,
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "the reset value is loaded while reset is asserted; a signal there skips the clock domain and trust checks, and with an asynchronous reset synthesis does not produce a standard flip-flop";
                      tr: "reset değeri reset etkinken yüklenir; orada bir sinyal saat alanı ve güven denetimlerini atlar, asenkron reset'te de sentez standart bir flip-flop üretmez"),
            ),
        );
    }

    /// Reset değerinde tabanı bir tamsayı sabiti olan bit, aralık ya da
    /// parça seçimi var mı (`K[0]`, `K[3:0]`, `K[2 +: 4]`)? Sabit
    /// değerlendirici bu seçimleri bugün değerlendirmez (ADR-0151
    /// Sınırlar); help değeri doğrudan yazmayı söyler.
    fn selects_from_constant(&mut self, init: Idx<Expr>) -> bool {
        let ast = self.ast;
        let outer = ast.exprs[init].span;
        ast.exprs.iter().any(|e| {
            let inside =
                e.span.file == outer.file && outer.start <= e.span.start && e.span.end <= outer.end;
            let (ExprKind::Index { base, .. }
            | ExprKind::Range { base, .. }
            | ExprKind::PartSelect { base, .. }) = e.kind
            else {
                return false;
            };
            inside && self.try_const_eval(base).is_some()
        })
    }
}
