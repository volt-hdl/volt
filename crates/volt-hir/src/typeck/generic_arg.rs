//! Generic Trit parametresinin argümanı değer kümesinde olmalı (#485,
//! ADR-0176).
//!
//! Bildirilen tipi `Trit` olan const generic parametrenin değeri {-1, 0, +1}
//! kümesindedir (type-inference.md §3.1: kümenin dışındaki argüman Trit
//! bağlamındaki literal gibi E2011 alır). Parametrenin literali gövdede
//! tiplendiği her yerde bu kuralla denetlenir (`synth_uncached`,
//! ADR-0148). Gövdenin tiplemediği parametre (kullanılmayan `S`) orada tanı
//! almaz: argümanın kendisi örneklemede E2011 alır. Gövdede tanı alan
//! parametrenin argümanı ikinci bir tanı almaz.

use volt_ast::{Expr, Idx, ModuleDecl};

use super::TypeChecker;

impl TypeChecker<'_, '_> {
    /// Gövde bir generic Trit parametresinin literalini tipledi: değeri
    /// orada denetlendi.
    pub(super) fn note_trit_param_use(&mut self, literal: Idx<Expr>) {
        if let Some(&ty) = self.ast.generate.generic_literals.get(&literal) {
            self.trit_params_used.insert(ty);
        }
    }

    /// Monomorfun gövdesi denetlendikten sonra: gövdenin tiplemediği Trit
    /// parametresinin kümenin dışındaki argümanı, monomorfu adlandıran her
    /// örneklemede E2011.
    pub(super) fn check_trit_args(&mut self, m: &ModuleDecl) {
        let ast = self.ast;
        let Some(params) = ast.generate.mono_params.get(&m.name.span) else {
            return;
        };
        for p in params {
            if p.magnitude <= 1
                || self.trit_params_used.contains(&p.ty)
                || !self.declared_trit(p.ty)
            {
                continue;
            }
            let sign = if p.negative { "-" } else { "" };
            let value = format!("{sign}{}", p.magnitude);
            for &span in &p.args {
                self.trit_out_of_set(&value, span);
            }
        }
    }
}
