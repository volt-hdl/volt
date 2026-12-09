//! `comb` ve `on` içindeki `for`'un gövdesinin yineleme başına denetimi
//! (ADR-0172, #631).
//!
//! Blok içi `for` derleme zamanında açılır: gövde her yineleme için yazılır,
//! değişken o yinelemede soneksiz bir literaldir (const-eval.md §8,
//! sv-mapping §16). Gövde bir kez, değersiz denetlendiğinde değeri okuyan
//! kurallar (E2024, E2006, W2013) çalışmıyordu: `r[i] <= r[i - 1]` `i = 0`
//! için `r[-1]` yazıyor, tanı almıyordu. Gövde artık her değer için
//! denetlenir, generic modülün gövdesinin her argümanla ayrı denetlenmesi
//! gibi (ADR-0149 Karar 6). Aynı tanının yinelemelerdeki kopyaları
//! katlanır; not modül düzeyi açılımınkiyle aynıdır.
//!
//! Üretici blok gövdesini tek tip tablosundan yazar: bir ifadenin ya da
//! bildirimin tipi yinelemeden yinelemeye değişemez. Genişliği değişen
//! aralık ve parça seçimi bugünkü E2008'ini alır; genişliği ya da uzunluğu
//! döngü değişkenini okuyan tip E2021 alır (bakımcı kararı, 2026-12-09).

use volt_ast::{Expr, ForStmt, Idx, TypeRef, TypeRefKind};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, NoteKind, TaggedFolder};
use volt_span::Span;

use super::TypeChecker;
use crate::resolve::DefId;

/// Bir tanının geçtiği yineleme: dıştan içe (değişken, değer) çiftleri.
pub(super) type IterationChain = Vec<(String, i128)>;

/// Blok içi döngünün en çok yineleme sayısı: üretici bu sınırın üstünü
/// açmaz (E2027, volt-sv-emit `generate.rs`; const-eval.md §8).
pub(super) const MAX_BLOCK_UNROLL: i128 = 4096;

/// İç içe blok içi döngülerde gövdenin en çok kaç kez denetlendiği
/// (yineleme sayılarının çarpımı). Modül düzeyi açılımın birim başına
/// yineleme bütçesiyle aynı (u16 `Span.ctx`, volt-syntax `alloc_ctx`).
/// Üretici bu çarpımı sınırlamaz: bütçeyi aşan iç döngü bugünkü gibi bir
/// kez, değişkeni değersiz denetlenir, değeri okuyan kurallar o döngüde
/// çalışmaz (ADR-0172, Sınırlar).
pub(super) const MAX_BLOCK_CHECKS: i128 = u16::MAX as i128;

impl TypeChecker<'_, '_> {
    /// Gövdeyi `[s, e)` aralığının her değeri için denetler. Bir yinelemenin
    /// tanıları o yinelemenin (değişken, değer) zinciriyle etiketlenir; aynı
    /// tanının yinelemelerdeki kopyaları katlanır (ADR-0068). En dıştaki
    /// döngü tanıları modül düzeyi `for`'un notlarıyla yazar: "in the
    /// unrolled 'for' iteration i = 0" ya da "reported once; occurs in N
    /// unrolled 'for' iterations (i = 0..3)" (`crate::iteration_note`).
    pub(super) fn check_for_each_value(&mut self, f: &ForStmt, var: DefId, s: i128, e: i128) {
        let name = self
            .ast
            .generate
            .source_name(f.var.span, &f.var.text)
            .to_string();
        if self.block_for_depth == 0 {
            self.select_widths.clear();
        }
        let mut folder: TaggedFolder<IterationChain> = TaggedFolder::default();
        let outer_repeat = self.repeat_iteration;
        let outer_checks = self.block_for_checks;
        self.block_for_checks = outer_checks * (e - s);
        self.block_for_depth += 1;
        for value in s..e {
            self.repeat_iteration = outer_repeat || value != s;
            self.loop_values.insert(var, value);
            self.ev.bind_loop_var(var, value);
            let before = self.diagnostics.len();
            let nested = self.iteration_diags.len();
            self.check_block(f.body);
            self.settle_arith_cuts_from(before);
            let here = (name.clone(), value);
            // Bir yinelemede aynı tanı iki kez verilebilir (aynı tip iki
            // kez çözülür): yineleme bir kez sayılır.
            let mut once: TaggedFolder<()> = TaggedFolder::default();
            for d in self.diagnostics.split_off(before) {
                once.push(d, []);
            }
            for (d, _) in once.finish() {
                folder.push(d, [vec![here.clone()]]);
            }
            for (d, chains) in self.iteration_diags.split_off(nested) {
                let chains = chains.into_iter().map(|mut c| {
                    c.insert(0, here.clone());
                    c
                });
                folder.push(d, chains);
            }
            self.ev.unbind_loop_var(var);
            self.loop_values.remove(&var);
        }
        self.block_for_depth -= 1;
        self.block_for_checks = outer_checks;
        self.repeat_iteration = outer_repeat;
        let folded = folder.finish();
        if self.block_for_depth > 0 {
            self.iteration_diags.extend(folded);
            return;
        }
        let header = Span {
            end: self.ast.exprs[f.end].span.end,
            ..f.var.span
        };
        for (d, chains) in folded {
            let d = self.with_iteration_note(d, header, chains);
            self.diagnostics.push(d);
        }
    }

    /// Yineleme notu ve döngünün başlığına ikincil etiket (modül düzeyi
    /// açılımın biçimi, `crate::annotate_generate`). Modül düzeyi `for`'un
    /// gövdesi `comb`/`on` taşımaz: blok içi döngü o açılımın içinde
    /// değildir, zincir bu döngülerden kurulur.
    fn with_iteration_note(
        &self,
        d: Diagnostic,
        header: Span,
        chains: Vec<IterationChain>,
    ) -> Diagnostic {
        let d = d.with_note(NoteKind::Note, crate::iteration_note(&chains));
        d.with_secondary(
            header,
            lstr!(
                en: "'for' loop unrolled at compile time here";
                tr: "'for' döngüsü burada derleme zamanında açıldı"
            ),
        )
    }

    /// `expr`'in içinde bu yinelemede değeri bağlı bir döngü değişkeni
    /// varsa ilki ve konumu.
    pub(super) fn bound_loop_var_in(&self, expr: Idx<Expr>) -> Option<(DefId, Span)> {
        if self.loop_values.is_empty() {
            return None;
        }
        let mut found = None;
        volt_ast::visit::walk_expr(self.ast, expr, |e| {
            if found.is_some() {
                return;
            }
            if let Some(def) = self.res.resolutions.get(&e) {
                if self.loop_values.contains_key(def) {
                    found = Some((*def, self.ast.exprs[e].span));
                }
            }
        });
        found
    }

    /// Tipin bir genişliği ya da uzunluğu bağlı bir döngü değişkenini
    /// okuyorsa o değişken ve konumu (`uint<i + 1>`, `[u8; i]`).
    pub(super) fn loop_var_in_type(&self, ty: Idx<TypeRef>) -> Option<(DefId, Span)> {
        if self.loop_values.is_empty() {
            return None;
        }
        match &self.ast.types[ty].kind {
            TypeRefKind::Bits(e) | TypeRefKind::UIntN(e) | TypeRefKind::SIntN(e) => {
                self.bound_loop_var_in(*e)
            }
            TypeRefKind::Array { elem, len } => self
                .bound_loop_var_in(*len)
                .or_else(|| self.loop_var_in_type(*elem)),
            TypeRefKind::Tuple(items) => items.iter().find_map(|&t| self.loop_var_in_type(t)),
            // Adlı tipin generic argümanı blok içinde döngü değişkenini
            // okuyamaz (çözücü; argüman literal ya da sabittir).
            TypeRefKind::Bool
            | TypeRefKind::Clock
            | TypeRefKind::Reset(_)
            | TypeRefKind::UInt(_)
            | TypeRefKind::SInt(_)
            | TypeRefKind::Trit
            | TypeRefKind::Path { .. }
            | TypeRefKind::Error => None,
        }
    }

    /// E2021: blok içi döngünün gövdesindeki bir tipin genişliği ya da
    /// uzunluğu döngü değişkenini okuyor (bakımcı kararı, 2026-12-09).
    /// Üretici gövdeyi tek tip tablosundan yazar: `let t : uint<i + 1>`
    /// her yinelemede aynı tek yereldir (#631'in incelemesinde ölçülen
    /// sessiz yanlış: `t = 3'd2` 1 bitlik `t`'ye yazılıyordu).
    pub(super) fn loop_dependent_size(&mut self, def: DefId, at: Span) {
        let data = &self.res.defs[def.0 as usize];
        let var = self.ast.generate.source_name(data.span, &data.name);
        let d = Diagnostic::error(
            ErrorCode::E2021,
            lstr!(en: "expected a constant expression"; tr: "sabit ifade bekleniyor"),
            volt_diagnostics::LabeledSpan::primary(
                at,
                lstr!(en: "the loop variable '{var}' of a 'for' in a block changes from one iteration to the next";
                      tr: "blok içindeki 'for'un '{var}' değişkeni yinelemeden yinelemeye değişir"),
            ),
            lstr!(en: "use a width that does not depend on '{var}', or write the 'for' at module level, where each iteration declares its own signal";
                  tr: "'{var}'ye bağlı olmayan bir genişlik yazın ya da 'for'u modül düzeyine alın; orada her yineleme kendi sinyalini bildirir"),
        )
        .with_note(
            NoteKind::Reason,
            lstr!(en: "a type in the body of a 'for' inside 'comb' or 'on' has one width for every iteration";
                  tr: "'comb' ya da 'on' içindeki 'for'un gövdesindeki bir tipin her yinelemede tek genişliği vardır"),
        );
        self.diagnostics.push(d);
    }

    /// Aralık ya da parça seçiminin genişliği yinelemeden yinelemeye
    /// değişiyor mu (bakımcı kararı, 2026-12-09: değişen genişlik bugünkü
    /// E2008'ini alır; sabit genişlikli `x[i + 3 : i]` kabul edilir).
    /// `key` seçimin ilk sınır ya da genişlik ifadesidir; ilk görülen
    /// genişlik en dıştaki döngünün denetimi boyunca saklanır.
    pub(super) fn select_width_varies(&mut self, key: Idx<Expr>, width: i128) -> bool {
        if self.block_for_depth == 0 {
            return false;
        }
        *self.select_widths.entry(key).or_insert(width) != width
    }
}
