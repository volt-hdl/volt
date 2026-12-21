//! Generic `@mmio` modülünün sürücüsü henüz üretilmez (#516).
//!
//! Generic bir modülün her örneği ayrı bir modüldür (`Pwm<8>` → `Pwm_8`),
//! register haritası ise şablonun adını taşır (`Pwm`). Örnek başına sürücü
//! (`pwm_8.h`) henüz yok. 0.1.23'te:
//! - örneklenen şablonun haritası çıktı süzgecinde düşüyordu;
//!   `--emit=c,rust,regmap` hiçbir şey yazmadan "no @mmio module in the
//!   unit" diyordu;
//! - örneklenmemiş şablonda SV'si olmayan donanımın sürücüsü yazılıyordu.
//!
//! Bakımcının kararı (#516, seçenek C): sürücü istendiğinde (`--emit=c`,
//! `rust`, `regmap`, `regmap-md`, `--check-regmap`) generic `@mmio`
//! modülü olan birim E0003 ile durur. `volt check`, `volt build` ve
//! `--emit=sva` bugünkü gibi geçer. Emsal: yalnız `--emit=sva`'da verilen
//! E0003. İlke ADR-0160: istenen çıktı üretilemezse başarı yoktur.

use volt_ast::ItemKind;
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};

use crate::Compiled;

/// Birimdeki her generic `@mmio` modülü için bir E0003. Çıktı süzgecinden
/// (`retain_reachable`) önce çağrılır: süzgeç örneklenen şablonun
/// haritasını atar.
pub(crate) fn driver_errors(compiled: &Compiled) -> Vec<Diagnostic> {
    let ast = &compiled.ast;
    let mut out = Vec::new();
    for map in &compiled.regmaps {
        let template = ast.items_arena.iter().find_map(|item| match &item.kind {
            ItemKind::Module(m) if m.name.text == map.module && !m.generics.is_empty() => {
                Some((item, m))
            }
            _ => None,
        });
        let Some((item, module)) = template else {
            continue;
        };
        let span = item
            .attrs
            .iter()
            .find(|a| a.name.text == "mmio")
            .map_or(module.name.span, |a| a.span);
        let name = &map.module;
        out.push(
            Diagnostic::error(
                ErrorCode::E0003,
                lstr!(
                    en: "no driver is generated yet for the generic @mmio module '{name}' (#516)";
                    tr: "generic @mmio modülü '{name}' için sürücü henüz üretilmiyor (#516)"
                ),
                LabeledSpan::primary(
                    span,
                    lstr!(
                        en: "'{name}' has generic parameters";
                        tr: "'{name}' generic parametreli"
                    ),
                ),
                lstr!(
                    en: "put @mmio on a module without generic parameters that instantiates the generic logic, as examples/pwm/ does; without --emit=c, rust, regmap, regmap-md and --check-regmap, volt build writes the SystemVerilog of '{name}'";
                    tr: "@mmio'yu generic parametresi olmayan ve generic mantığı örnekleyen bir modüle yazın (examples/pwm/ gibi); --emit=c, rust, regmap, regmap-md ve --check-regmap olmadan volt build '{name}'in SystemVerilog'unu yazar"
                ),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(
                    en: "each instance of a generic module is a module of its own (for example '{name}<8>' is '{name}_8'), and Volt does not yet write a driver per instance";
                    tr: "generic modülün her örneği ayrı bir modüldür (örneğin '{name}<8>', '{name}_8' olur) ve Volt henüz örnek başına sürücü yazmıyor"
                ),
            ),
        );
    }
    out
}
