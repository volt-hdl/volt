//! Kenarsız saate ham reset zinciri (#521, ADR-0156 R1).
//!
//! Ham reset portu beslediği her saat için, zinciri bir şeyi sıfırlıyorsa,
//! o saatte iki flop'luk bir bırakma zinciri alır (ADR-0065 §2, ADR-0072).
//! `clock = none` alanının saati flop zamanlayamaz (E3016, ADR-0098); sv-emit
//! böyle bir zinciri üretmeye kalkınca çöküyordu. Zinciri tüketen her yer
//! burada sayılmaz: `on`, `sync()`, yerleşik primitif ve kontratlar kenarsız
//! saatte zaten alan çıkarımından E3016 alır (`domain/edgeless.rs`). Geriye
//! kalan tüketici bir çocuğun otomatik reset'li saat portuna bağlamadır
//! (zincir çıkışı o porta gider): onun tanısı burada.

use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};

use super::facts::declared_reset;
use super::Rdc;

impl Rdc<'_> {
    /// Kenarsız, ham portla beslenen ve zinciri bir çocuğun otomatik
    /// reset'ine giden saat: E3016.
    pub(super) fn check_edgeless_chains(&mut self, m: usize, feeds: &[Option<usize>]) {
        let facts = self.facts;
        let module = &facts.modules[m];
        for (clock, fed) in module.clocks.iter().zip(feeds) {
            let Some(ri) = *fed else {
                continue;
            };
            // Kenarsız alan yalnız bir `domain` bildirimidir (örtük alanın
            // kenarı vardır).
            let (true, Some(decl)) = (clock.edgeless, clock.decl) else {
                continue;
            };
            let Some((inst, binding)) = self.child_auto_reset_binding(module, clock.def) else {
                continue;
            };
            let raw = &module.raws[ri].port.name.text;
            let clk = &clock.port.name.text;
            let domain = &self.res.defs[decl.0 as usize].name;
            // Beslenen saatin reset'i vardır: yazılmış bir `reset` alanı
            // `none` olamaz.
            let written = declared_reset(facts.ast, self.res, decl).is_some();
            let (inst, port) = (&inst.name.text, &binding.port_name.text);
            let cure = lstr!(
                en: "a clock without an edge clocks no register, so it needs no reset; if the \
                     domain should clock registers, give it an edge instead: clock = posedge";
                tr: "kenarı olmayan saat hiçbir register'ı zamanlamaz, reset'e ihtiyacı yoktur; \
                     alan register zamanlamalıysa ona bir kenar verin: clock = posedge"
            );
            let help = if written {
                lstr!(
                    en: "set 'reset = none' in domain {domain}, in place of its reset setting: {cure}";
                    tr: "{domain} alanının reset ayarının yerine 'reset = none' yazın: {cure}"
                )
            } else {
                lstr!(
                    en: "add 'reset = none' to domain {domain}: {cure}";
                    tr: "{domain} alanına 'reset = none' ekleyin: {cure}"
                )
            };
            let diag = Diagnostic::error(
                ErrorCode::E3016,
                lstr!(
                    en: "raw reset '{raw}' would be released on clock '{clk}' of domain '{domain}', \
                         which has no clock edge";
                    tr: "'{raw}' ham reset'i saat kenarı olmayan '{domain}' alanının '{clk}' \
                         saatinde bırakılacaktı"
                ),
                LabeledSpan::primary(
                    binding.span,
                    lstr!(
                        en: "'{clk}' carries the reset of '{raw}' to the automatic reset of \
                             '{port}' in '{inst}'";
                        tr: "'{clk}', '{raw}' reset'ini '{inst}' örneğinde '{port}' saatinin \
                             otomatik reset'ine taşıyor"
                    ),
                ),
                help,
            )
            .with_secondary(
                clock.reset_span,
                lstr!(
                    en: "@{domain} has a reset and 'clock = none'";
                    tr: "@{domain} reset'li ve 'clock = none'"
                ),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(
                    en: "a raw reset is released through two flip-flops on each clock whose \
                         registers it resets; 'clock = none' declares a domain without a clock \
                         edge, so there is no edge to release the reset on";
                    tr: "ham reset, sıfırladığı register'ların her saatinde iki flop'luk bir \
                         zincirle bırakılır; 'clock = none' saat kenarı olmayan bir alan \
                         bildirir, reset'i bırakacak bir kenar yoktur"
                ),
            );
            self.diagnostics.push(diag);
        }
    }
}
