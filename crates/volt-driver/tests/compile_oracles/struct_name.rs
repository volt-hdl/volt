//! Adı struct olmayan struct literali (#815).
//!
//! `const Q : P = ...` varken `Q { a: 5 }` tanısız kabul edilir; adı enum,
//! port, `let`, modül, fonksiyon ya da tip takma adı olan literal de. Tip
//! denetimi (`synth_struct_lit`) literalin tipini `<hata>` bırakır, üretilen
//! değer alanların verdiğidir. Reddetmek bugün kabul edilen girdiyi keseceği için düzeltme
//! v0.2.0'dadır; `ErrorType` kâhini o zamana dek aynı biçimi her gece
//! yeniden bulurdu.

use volt_ast::{Expr, ExprKind, Idx, SourceFile};
use volt_hir::resolve::DefKind;
use volt_hir::ResolveResult;

/// Kuralın beklediği issue. `scripts/ci/known_failures.py` bu satırı okur:
/// issue kapanınca ya da bir PR onu kapatınca denetim düşer ve kural (bu
/// dosya, `no_error_type`'taki çağrı, betikteki okuma) kaldırılır.
pub const SKIP_ISSUE: u32 = 815;

/// `e`, adı struct olmayan bir tanıma çözülen struct literali mi? Alanların
/// değerleri ve literali saran ifade kuralın dışındadır.
pub fn names_no_struct(ast: &SourceFile, resolve: &ResolveResult, e: Idx<Expr>) -> bool {
    matches!(ast.exprs[e].kind, ExprKind::StructLit { .. })
        && resolve
            .resolutions
            .get(&e)
            .is_some_and(|&d| resolve.def_kind(d) != DefKind::Struct)
}
