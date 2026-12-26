//! Sinyal olmayan atama hedefi (E2003, #781).
//!
//! Atama bir sinyali sürer: wire, register, çıkış portu
//! (type-inference.md §11). Sabitin, tipin, modülün, fonksiyonun, saat
//! alanının, generic parametrenin ve döngü değişkeninin sürücüsü olmaz.
//! 0.1.25 böyle bir hedefe tanı vermeden `assign K = a;` yazıyordu; ad
//! üretilen bir telin adına eşitse (`c_b`, `c` örneğinin `b` çıkışı) o tel
//! iki sürücü alıyordu.
//!
//! Kod, aynı adların değer yerindeki kodudur (`not_a_value`, #778). Örnek
//! portu (E4011), giriş portu ve `let` (E4001) kendi kodlarını korur.

use volt_ast::{Expr, Idx, ItemKind, LValue, LValueSuffix, Port, PortDir};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan};

use super::not_a_value::describe_valueless;
use super::TypeChecker;
use crate::resolve::{DefId, DefKind};

impl TypeChecker<'_, '_> {
    /// E2003 — hedefin adı bir sinyal değilse tanı verir ve atamanın geri
    /// kalanını (indeks, sağ taraf) hedefin tipi olmadan denetler. Hedef
    /// reddedildiyse `true`.
    pub(super) fn reject_target_without_signal(&mut self, lhs: &LValue, rhs: Idx<Expr>) -> bool {
        let Some(&def) = self.res.use_spans.get(&lhs.base.span) else {
            return false;
        };
        let Some(what) = describe_signalless(self.res.def_kind(def)) else {
            return false;
        };
        let name = self.ast.written_name(&lhs.base).into_owned();
        let help = self.target_help(def, &name);
        let mut diag = Diagnostic::error(
            ErrorCode::E2003,
            lstr!(en: "'{name}' is {what}, not a signal"; tr: "'{name}' {what}, sinyal değil"),
            LabeledSpan::primary(
                lhs.base.span,
                lstr!(en: "an assignment drives a signal"; tr: "atama bir sinyali sürer"),
            ),
            help,
        );
        // Yerleşiğin kaynakta bildirimi yoktur.
        if self.res.item_of_def.contains_key(&def) {
            diag = diag.with_secondary(
                self.res.defs[def.0 as usize].span,
                lstr!(en: "'{name}' is declared here"; tr: "'{name}' burada bildiriliyor"),
            );
        }
        self.diagnostics.push(diag);
        for suffix in &lhs.suffixes {
            match suffix {
                LValueSuffix::Index(e) => {
                    self.synth(*e);
                }
                LValueSuffix::Range { hi: a, lo: b }
                | LValueSuffix::PartSelect {
                    start: a, width: b, ..
                } => {
                    self.synth(*a);
                    self.synth(*b);
                }
                LValueSuffix::Field(_) => {}
            }
        }
        let unknown = self.types.error();
        self.check(rhs, unknown);
        true
    }

    fn target_help(&self, def: DefId, name: &str) -> String {
        let item = self
            .res
            .item_of_def
            .get(&def)
            .map(|&item| &self.ast.items_arena[item].kind);
        let ports: Option<&[Port]> = match item {
            Some(ItemKind::Module(m)) => Some(&m.ports),
            Some(ItemKind::Extern(x)) => Some(&x.ports),
            Some(ItemKind::Const(_)) => {
                return lstr!(en: "assign to a wire, a register or an output port; the value of '{name}' is the one in its declaration";
                             tr: "bir wire'a, register'a ya da çıkış portuna atayın; '{name}' değerini bildiriminden alır");
            }
            Some(
                ItemKind::Enum(_)
                | ItemKind::Struct(_)
                | ItemKind::TypeAlias(_)
                | ItemKind::Fn(_)
                | ItemKind::Domain(_)
                | ItemKind::Test(_)
                | ItemKind::Error,
            )
            | None => None,
        };
        // Düzleştirilmiş bundle alanının düz adı kaynakta yazılmaz.
        let input = ports.and_then(|ports| {
            ports
                .iter()
                .find(|p| p.direction == PortDir::In && p.bundle.is_none())
        });
        match input {
            Some(p) => {
                let port = &p.name.text;
                lstr!(en: "to drive an input of an instance, bind it where the instance is made: 'let u = {name} {{ {port}: ... }}'";
                      tr: "bir örneğin girişini sürmek için onu örneğin kurulduğu yerde bağlayın: 'let u = {name} {{ {port}: ... }}'")
            }
            None => lstr!(en: "assign to a wire, a register or an output port";
                          tr: "bir wire'a, register'a ya da çıkış portuna atayın"),
        }
    }
}

/// Bu türden bir ad sinyal değilse ne olduğu; sinyalde ve tanısı başka
/// yerde verilen türlerde `None`.
fn describe_signalless(kind: DefKind) -> Option<String> {
    match kind {
        DefKind::Const => Some(lstr!(en: "a constant"; tr: "bir sabit")),
        DefKind::GenericParam => {
            Some(lstr!(en: "a generic parameter"; tr: "bir generic parametre"))
        }
        DefKind::LoopVar => Some(lstr!(en: "a loop variable"; tr: "bir döngü değişkeni")),
        DefKind::Module
        | DefKind::ExternModule
        | DefKind::Domain
        | DefKind::Function
        | DefKind::Builtin(_)
        | DefKind::Struct
        | DefKind::Enum
        | DefKind::TypeAlias
        | DefKind::EnumVariant { .. }
        | DefKind::DomainParam
        | DefKind::Port { .. }
        | DefKind::Register
        | DefKind::Wire
        | DefKind::Instance
        | DefKind::LocalBinding
        | DefKind::PatternBinding
        | DefKind::Import
        | DefKind::Error => describe_valueless(kind),
    }
}
