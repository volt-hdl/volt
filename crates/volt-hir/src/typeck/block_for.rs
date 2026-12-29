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
//! İç içe döngülerden oluşan kümenin bileşim sayısı (yineleme sayılarının
//! çarpımı) en çok [`MAX_BLOCK_CHECKS`]'tir; aşan küme E2027 alır ve
//! gövdesi değerlerle denetlenmez, SV'ye gitmez (ADR-0174, #643, #645).
//! Kümenin başı (yineleme sayısı bilinen en dıştaki döngü) bunu gövdeyi
//! denetlemeden önce sayar.
//!
//! Üretici blok gövdesini tek tip tablosundan yazar: bir ifadenin ya da
//! bildirimin tipi yinelemeden yinelemeye değişemez. Genişliği değişen
//! aralık ve parça seçimi bugünkü E2008'ini alır; genişliği ya da uzunluğu
//! döngü değişkenini okuyan tip E2021 alır (bakımcı kararı, 2026-12-09).

use volt_ast::{
    Block, BlockStmt, ElseBranch, Expr, ForStmt, Idx, IfStmt, MatchArmBody, TypeRef, TypeRefKind,
};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, NoteKind, TaggedFolder};
use volt_span::Span;

use super::TypeChecker;
use crate::resolve::DefId;

/// Bir tanının geçtiği yineleme: dıştan içe (değişken, değer) çiftleri.
pub(super) use volt_diagnostics::IterationChain;

/// Blok içi döngünün en çok yineleme sayısı: üretici bu sınırın üstünü
/// açmaz (E2027, volt-sv-emit `generate.rs`; const-eval.md §8).
pub(super) const MAX_BLOCK_UNROLL: i128 = 4096;

/// İç içe blok içi döngülerden oluşan bir kümenin en çok bileşim sayısı
/// (yineleme sayılarının çarpımı): gövde her bileşim için denetlenir.
/// Modül düzeyi açılımın birim başına yineleme bütçesiyle aynı (u16
/// `Span.ctx`, volt-syntax `alloc_ctx`). Aşan küme E2027 alır (ADR-0174);
/// 0.1.16'da iç döngüsü değersiz denetleniyordu (#643).
pub(super) const MAX_BLOCK_CHECKS: i128 = u16::MAX as i128;

/// `[s, e)` aralıklı döngünün gövdesi yineleme başına denetlenir mi:
/// boş olmayan, en çok [`MAX_BLOCK_UNROLL`] yinelemeli döngü (ADR-0172).
/// `check_for` ve kümenin ön sayımı aynı yüklemi kullanır.
pub(super) fn per_value(s: i128, e: i128) -> bool {
    s < e && iterations(s, e) <= MAX_BLOCK_UNROLL
}

/// `[s, e)` aralığının yineleme sayısı (`s <= e`); i128'e sığmayan fark
/// doymuş değerdir, her sınırın üstündedir.
fn iterations(s: i128, e: i128) -> i128 {
    e.saturating_sub(s)
}

/// Bileşim sayısı bütçeyi aşan küme (ADR-0174).
pub(super) struct OverBudget {
    /// Bütçeyi aşan döngünün başlığı (`j in 0..16`).
    header: Span,
    /// Yineleme başına denetlenecek döngülerin kaynak adları, dıştan içe;
    /// sonuncusu bütçeyi aşan döngü.
    loops: Vec<String>,
    /// Bu döngülerin yineleme sayılarının çarpımı.
    combinations: i128,
}

impl TypeChecker<'_, '_> {
    /// Kümenin ön sayımı: gövdeyi denetlemeden iç döngülere iner ve dıştan
    /// içe her yoldaki yineleme sayılarının çarpımını bütçeyle
    /// karşılaştırır; bütçeyi ilk aşan döngüde durur. Yineleme sayısı
    /// bilinen her döngü çarpıma girer: değerlerle denetlenen ve açma
    /// sınırını aşan (değersiz denetlenen; literal aritmetiği aralığını
    /// gezer). Boş ve sınırı sabit olmayan döngünün gövdesi bir kez
    /// denetlenir, çarpıma girmez. İç döngünün sınırı dış döngünün değerine
    /// bağlı olabilir (`0..(2 - i)`): dış değer bağlıyken hesaplanır,
    /// denetimdeki gibi (`for_bounds`). Sayımın tanıları atılır: denetim
    /// onları yeniden verir. İş en çok bütçe kadar döngü girişidir.
    pub(super) fn nest_over_budget(
        &mut self,
        f: &ForStmt,
        var: Option<DefId>,
        s: i128,
        e: i128,
    ) -> Option<OverBudget> {
        let before = self.diagnostics.len();
        let ev_before = self.ev.diagnostics.len();
        let mut loops = Vec::new();
        let over = self.over_budget_in_for(f, var, (s, e), 1, &mut loops);
        self.settle_arith_cuts_from(before);
        self.diagnostics.truncate(before);
        self.ev.diagnostics.truncate(ev_before);
        over
    }

    /// Ön sayımda yineleme sayısı bilinen bir döngü (`s < e`): `outer`
    /// dıştaki döngülerin çarpımı. Küme en az iki döngüdür: 65 535'i tek
    /// başına aşan döngü 4096'yı da aşar ve üreticinin döngü başına
    /// E2027'sini bugünkü metniyle alır; içindeki döngü kümeyi aşar.
    fn over_budget_in_for(
        &mut self,
        f: &ForStmt,
        var: Option<DefId>,
        (s, e): (i128, i128),
        outer: i128,
        loops: &mut Vec<String>,
    ) -> Option<OverBudget> {
        loops.push(
            self.ast
                .generate
                .source_name(f.var.span, &f.var.text)
                .to_string(),
        );
        let combinations = outer.saturating_mul(iterations(s, e));
        if combinations > MAX_BLOCK_CHECKS && loops.len() > 1 {
            return Some(OverBudget {
                header: self.for_header(f),
                loops: std::mem::take(loops),
                combinations,
            });
        }
        match var.filter(|_| per_value(s, e)) {
            Some(var) => {
                for value in s..e {
                    self.loop_values.insert(var, value);
                    self.ev.bind_loop_var(var, f.var.span, value);
                    let over = self.over_budget_in_block(f.body, combinations, loops);
                    self.ev.unbind_loop_var(var);
                    self.loop_values.remove(&var);
                    if over.is_some() {
                        return over;
                    }
                }
            }
            None => {
                let over = self.over_budget_in_block(f.body, combinations, loops);
                if over.is_some() {
                    return over;
                }
            }
        }
        loops.pop();
        None
    }

    /// Ön sayımda bir blok: deyim düzeyindeki `for`, `if` ve `match`
    /// gövdeleri (ifade kolu blok taşımaz, E0001). Boş ve sınırı sabit
    /// olmayan döngü çarpıma girmez, gövdesi aynı çarpımla sayılır.
    fn over_budget_in_block(
        &mut self,
        block: Idx<Block>,
        outer: i128,
        loops: &mut Vec<String>,
    ) -> Option<OverBudget> {
        let ast = self.ast;
        for stmt in &ast.blocks[block].stmts {
            let over = match stmt {
                BlockStmt::For(f) => match self.for_bounds(f) {
                    (var, Some((s, e))) if s < e => {
                        self.over_budget_in_for(f, var, (s, e), outer, loops)
                    }
                    _ => self.over_budget_in_block(f.body, outer, loops),
                },
                BlockStmt::If(i) => self.over_budget_in_if(i, outer, loops),
                BlockStmt::Match(m) => m.arms.iter().find_map(|arm| match arm.body {
                    MatchArmBody::Block(b) => self.over_budget_in_block(b, outer, loops),
                    MatchArmBody::Expr(_) => None,
                }),
                BlockStmt::NonBlockAssign { .. }
                | BlockStmt::BlockAssign { .. }
                | BlockStmt::Let(_)
                | BlockStmt::Error => None,
            };
            if over.is_some() {
                return over;
            }
        }
        None
    }

    fn over_budget_in_if(
        &mut self,
        i: &IfStmt,
        outer: i128,
        loops: &mut Vec<String>,
    ) -> Option<OverBudget> {
        self.over_budget_in_block(i.then_block, outer, loops)
            .or_else(|| match &i.else_branch {
                Some(ElseBranch::Block(b)) => self.over_budget_in_block(*b, outer, loops),
                Some(ElseBranch::If(nested)) => self.over_budget_in_if(nested, outer, loops),
                None => None,
            })
    }

    /// E2027: kümenin bileşim sayısı bütçeyi aşıyor (ADR-0174). Tanı bir
    /// kez, bütçeyi aşan döngünün başlığında; modül düzeyi açılımın
    /// E2027'si de sınırı aştığı döngüde verilir. Gövde bir kez, değişkenler
    /// değersiz denetlenir: sürücü kayıtları kümenin dışındaki sinyalleri
    /// sürülmemiş göstermesin (E4002, E4012 kaskadı yok). Bu denetimin
    /// tanıları atılır (değeri olmayan değişkenin E2008'i gibi gürültü
    /// olurlardı), literal aritmetiği bileşim gezmez (#645); küme SV'ye
    /// gitmez, tanıları bütçenin içine inen kümede verilir.
    pub(super) fn reject_nest(&mut self, f: &ForStmt, over: &OverBudget) {
        let d = self.nest_over_budget_error(over);
        self.diagnostics.push(d);
        let before = self.diagnostics.len();
        let ev_before = self.ev.diagnostics.len();
        let outer = std::mem::replace(&mut self.rejected_nest, true);
        self.check_block(f.body);
        self.rejected_nest = outer;
        self.settle_arith_cuts_from(before);
        self.diagnostics.truncate(before);
        self.ev.diagnostics.truncate(ev_before);
    }

    /// E2027'nin metni: ne oldu (döngüler ve bileşim sayısı), neden (her
    /// bileşim denetlenir; sınır modül düzeyi açılımın bütçesi), ne
    /// yapılabilir (ADR-0125).
    fn nest_over_budget_error(&self, over: &OverBudget) -> Diagnostic {
        let loops = over
            .loops
            .iter()
            .map(|v| format!("'for {v}'"))
            .collect::<Vec<_>>()
            .join(", ");
        let n = over.combinations;
        Diagnostic::error(
            ErrorCode::E2027,
            lstr!(en: "the nested loops {loops} unroll {n} combinations, the limit is {MAX_BLOCK_CHECKS}";
                  tr: "iç içe {loops} döngüleri {n} bileşime açılıyor, sınır {MAX_BLOCK_CHECKS}"),
            volt_diagnostics::LabeledSpan::primary(
                over.header,
                lstr!(en: "too many combinations"; tr: "çok fazla bileşim"),
            ),
            lstr!(en: "narrow the ranges, split the loop into smaller loops, or split the design into smaller modules";
                  tr: "aralıkları daraltın, döngüyü daha küçük döngülere bölün ya da tasarımı daha küçük modüllere bölün"),
        )
        .with_note(
            NoteKind::Reason,
            lstr!(en: "the body of a 'for' inside 'comb' or 'on' is checked once for each combination of loop values, up to the unrolling budget of a module-level 'for'";
                  tr: "'comb' ya da 'on' içindeki 'for'un gövdesi döngü değerlerinin her bileşimi için bir kez denetlenir; sınır modül düzeyi 'for' açılımının bütçesidir"),
        )
    }

    /// Döngünün başlığı (`i in 0..4`): yineleme notunun ikincil etiketi
    /// ve E2027'nin konumu.
    fn for_header(&self, f: &ForStmt) -> Span {
        Span {
            end: self.ast.exprs[f.end].span.end,
            ..f.var.span
        }
    }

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
        self.block_for_depth += 1;
        for value in s..e {
            self.repeat_iteration = outer_repeat || value != s;
            self.loop_values.insert(var, value);
            self.ev.bind_loop_var(var, f.var.span, value);
            let before = self.diagnostics.len();
            let nested = self.iteration_diags.len();
            self.check_block(f.body);
            self.report_unread_trees();
            self.report_unread_arms();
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
        self.repeat_iteration = outer_repeat;
        let folded = folder.finish();
        if self.block_for_depth > 0 {
            self.iteration_diags.extend(folded);
            return;
        }
        let header = self.for_header(f);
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
        d.with_secondary(header, volt_diagnostics::unrolled_here_label())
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

#[cfg(test)]
mod tests {
    use volt_diagnostics::{Diagnostic, NoteKind};

    use super::super::testutil::{codes, diagnostics};

    fn module(body: &str) -> String {
        format!("module M {{\n    in  x : u32\n    in  r : [u8; 300]\n    out y : u32\n    out a : u8\n    comb {{\n        y = 0\n        a = 0\n{body}\n    }}\n}}\n")
    }

    /// İç içe döngüler: `(değişken, aralık)` dıştan içe, en içte `stmt`.
    fn nest(loops: &[(&str, &str)], stmt: &str) -> String {
        let mut body = String::new();
        for (v, range) in loops {
            body.push_str(&format!("for {v} in {range} {{\n"));
        }
        body.push_str(stmt);
        body.push('\n');
        body.push_str(&"}\n".repeat(loops.len()));
        module(&body)
    }

    fn e2027(d: &[Diagnostic]) -> Vec<&Diagnostic> {
        d.iter().filter(|d| d.code.as_str() == "E2027").collect()
    }

    /// Bütçenin sınırı: 3 × 5 × 17 × 257 = 65 535 bileşim her değerle
    /// denetlenir (`r[l - 1]` l = 0'da E2006); bir yineleme fazlası
    /// (65 536) E2027 alır ve gövde değerlerle denetlenmez.
    #[test]
    fn a_nest_of_65535_combinations_is_checked_and_65536_is_rejected() {
        let at = nest(
            &[
                ("i", "0..3"),
                ("j", "0..5"),
                ("k", "0..17"),
                ("l", "0..257"),
            ],
            "a = r[l - 1]",
        );
        assert_eq!(codes(&at), ["E2006"]);
        let past = nest(&[("i", "0..4096"), ("j", "0..16")], "a = r[j - 1]");
        assert_eq!(codes(&past), ["E2027"]);
        let past = nest(&[("i", "0..256"), ("j", "0..256")], "a = r[j - 1]");
        assert_eq!(codes(&past), ["E2027"]);
    }

    /// Tanı bir kez, bütçeyi aşan döngünün başlığında; ileti kümenin
    /// döngülerini ve bileşim sayısını adlandırır, gerekçe ve yardım
    /// ADR-0125'in üç parçasıdır.
    #[test]
    fn the_e2027_names_the_loops_and_points_at_the_loop_past_the_limit() {
        let src = nest(&[("i", "0..4096"), ("j", "0..16")], "y = x >> (j - 1)");
        let d = diagnostics(&src);
        let e = e2027(&d);
        assert_eq!(e.len(), 1, "{d:#?}");
        assert_eq!(
            e[0].message,
            "the nested loops 'for i', 'for j' unroll 65536 combinations, the limit is 65535"
        );
        let span = e[0].primary_span().expect("birincil etiket");
        assert_eq!(
            &src[span.span.start as usize..span.span.end as usize],
            "j in 0..16"
        );
        assert_eq!(span.label.to_string(), "too many combinations");
        assert_eq!(
            e[0].help.as_deref(),
            Some("narrow the ranges, split the loop into smaller loops, or split the design into smaller modules")
        );
        let reasons: Vec<String> = e[0]
            .notes
            .iter()
            .filter(|n| n.kind == NoteKind::Reason)
            .map(|n| n.text.clone())
            .collect();
        assert_eq!(
            reasons,
            ["the body of a 'for' inside 'comb' or 'on' is checked once for each combination of loop values, up to the unrolling budget of a module-level 'for'"]
        );
    }

    /// Bütçe kümeye göredir: dıştan içe bir yoldaki yineleme sayılarının
    /// çarpımı. Aynı dış döngünün iki iç döngüsü (256 × 200 = 51 200 her
    /// biri, toplam 102 400) ve art arda iki küme (4096 × 15 = 61 440 her
    /// biri) bütçenin içindedir, her değerle denetlenir.
    #[test]
    fn the_budget_is_per_nest_and_path_not_a_total() {
        let siblings = module(
            "for i in 0..256 {\nfor j in 0..200 { a = r[j] }\nfor k in 0..200 { a = r[k - 1] }\n}",
        );
        assert_eq!(codes(&siblings), ["E2006"]);
        let two = module(
            "for i in 0..4096 {\nfor j in 0..15 { a = r[j] }\n}\nfor i in 0..4096 {\nfor j in 0..15 { a = r[j - 1] }\n}",
        );
        assert_eq!(codes(&two), ["E2006"]);
    }

    /// İç döngünün sınırı dış değere bağlıysa çarpım o değerle hesaplanır:
    /// `for i in 0..300 { for j in 0..i }` i = 219'da 300 × 219 = 65 700
    /// (i = 218'de 65 400 bütçenin içinde).
    #[test]
    fn an_inner_bound_that_reads_the_outer_value_is_counted_with_that_value() {
        let d = diagnostics(&nest(&[("i", "0..300"), ("j", "0..i")], "a = r[j]"));
        let e = e2027(&d);
        assert_eq!(e.len(), 1, "{d:#?}");
        assert!(
            e[0].message.contains("unroll 65700 combinations"),
            "{}",
            e[0].message
        );
        let d = diagnostics(&nest(&[("i", "0..300"), ("j", "0..(i - 82)")], "a = r[j]"));
        assert!(e2027(&d).is_empty(), "300 × 217: {d:#?}");
    }

    /// Ön sayım `if`, `else if`, `else` ve `match` kollarının içindeki
    /// döngüleri de sayar: denetim de onları değerlerle denetler.
    #[test]
    fn loops_inside_if_and_match_arms_are_counted() {
        for body in [
            "if x == 0 { for j in 0..16 { a = r[j] } }",
            "if x == 0 { a = 1 } else if x == 1 { for j in 0..16 { a = r[j] } }",
            "if x == 0 { a = 1 } else { for j in 0..16 { a = r[j] } }",
            "match x { 0 => { for j in 0..16 { a = r[j] } }, _ => { a = 1 } }",
        ] {
            let src = module(&format!("for i in 0..4096 {{\n{body}\n}}"));
            assert_eq!(codes(&src), ["E2027"], "{body}");
        }
    }

    /// Yineleme sayısı bilinen her döngü çarpıma girer, açma sınırını
    /// (4096) aşan da: 16 × 5000 = 80 000. Sınırı sabit olmayan ve boş
    /// döngünün gövdesi bir kez denetlenir, çarpıma girmez: içinde başlayan
    /// küme (256 × 256) kendi başından sayılır.
    #[test]
    fn a_loop_past_4096_counts_and_an_empty_or_unbounded_one_does_not() {
        let d = diagnostics(&nest(
            &[("i", "0..16"), ("j", "0..5000"), ("k", "0..4096")],
            "a = r[0]",
        ));
        let e = e2027(&d);
        assert_eq!(e.len(), 1, "{d:#?}");
        assert_eq!(
            e[0].message,
            "the nested loops 'for i', 'for j' unroll 80000 combinations, the limit is 65535"
        );
        for outer in ["0..x", "0..0"] {
            let d = diagnostics(&nest(
                &[("i", outer), ("j", "0..256"), ("k", "0..256")],
                "a = r[0]",
            ));
            let e = e2027(&d);
            assert_eq!(e.len(), 1, "{outer}: {d:#?}");
            assert_eq!(
                e[0].message,
                "the nested loops 'for j', 'for k' unroll 65536 combinations, the limit is 65535",
                "{outer}"
            );
        }
    }

    /// Küme en az iki döngüdür: tek başına 65 535'i aşan döngü tip
    /// denetiminden E2027 almaz (4096'yı da aşar, üretici döngü başına
    /// E2027'sini bugünkü metniyle verir); içindeki döngü kümeyi aşar.
    #[test]
    fn a_single_loop_past_the_budget_is_left_to_the_per_loop_limit() {
        assert_eq!(
            codes(&nest(&[("i", "0..100000")], "a = r[0]")),
            Vec::<&str>::new()
        );
        let d = diagnostics(&nest(&[("i", "0..100000"), ("j", "0..1")], "a = r[0]"));
        let e = e2027(&d);
        assert_eq!(e.len(), 1, "{d:#?}");
        assert_eq!(
            e[0].message,
            "the nested loops 'for i', 'for j' unroll 100000 combinations, the limit is 65535"
        );
    }

    /// Reddedilen kümenin gövdesi değerlerle denetlenmez ve tanısı
    /// verilmez (E2001 de: küme bütçenin içine inince verilir); sürücü
    /// kayıtları tutulur: yalnız kümede sürülen `a` ve `ys` sürülmemiş
    /// görünmez (E4002, E4012 kaskadı yok).
    #[test]
    fn a_rejected_nest_reports_e2027_alone_and_keeps_its_drivers() {
        let src = "module M {\n    in  w : u16\n    out a : u8\n    out ys : [u8; 16]\n    comb {\n        for i in 0..4096 {\n            for j in 0..16 {\n                a = w\n                ys[j] = 0\n            }\n        }\n    }\n}\n";
        assert_eq!(codes(src), ["E2027"]);
    }

    /// Kümenin dışındaki tanılar kalır, kümeden önce ve sonra.
    #[test]
    fn diagnostics_outside_the_rejected_nest_are_kept() {
        let src = module(
            "a = r[300]\nfor i in 0..4096 {\nfor j in 0..16 { a = r[j - 1] }\n}\nfor k in 0..1 { a = r[k - 1] }",
        );
        assert_eq!(codes(&src), ["E2006", "E2027", "E2006"]);
    }
}
