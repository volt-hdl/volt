//! Bağlamı genişlik vermeyen döngü değişkeninin E2005'i (#635).
//!
//! Döngü değişkeni her yinelemede soneksiz bir literaldir (const-eval.md
//! §8, sv-mapping §16): blok içi `for`'da üretici yolun yerine yinelemenin
//! değerini yazar, modül düzeyi `for`'da ayrıştırıcı literali koyar
//! (`GenerateInfo::loop_literals`). Bağlamı genişlik vermeyen soneksiz
//! literal E2005 alır (`i < 3`, `1 < 3` gibi); kural değişmez. Tanı
//! yinelemenin değerini değil değişkeni adlandırır: kopyalar özdeştir ve
//! bir kez raporlanır. Modül düzeyinde volt-hir'in toplayıcısı katlar ve
//! notu yazar (ADR-0068); blok içinde üretici, tip denetiminin yineleme
//! başına tanılarıyla aynı biçimde (ADR-0172 §4) burada katlar.

use std::collections::HashSet;

use volt_ast::local_names::written_name;
use volt_ast::{Expr, ExprKind, ForStmt, Idx, UnOp};
use volt_diagnostics::{
    iteration_note, lstr, unrolled_here_label, Diagnostic, ErrorCode, IterationChain, LabeledSpan,
    NoteKind, TaggedFolder,
};
use volt_span::Span;

use crate::expr::LitValue;
use crate::scope::Res;
use crate::Emitter;

/// Literalin değerini kuran döngü değişkenleri.
struct LoopOrigin {
    /// Kaynak adları, ilk görülme sırasıyla.
    vars: Vec<String>,
    /// Değişkenin kendisi (`i`) ya da onunla kurulan ifade (`i + 1`).
    bare: bool,
}

impl Emitter<'_> {
    /// Soneksiz literal biçimlemesi ([`Emitter::fmt_int`]); bağlam genişlik
    /// vermiyorsa ve değer döngü değişkeninden geliyorsa E2005 değişkeni
    /// adlandırır. Yazılan metin `fmt_int`'inkiyle aynıdır.
    pub(crate) fn fmt_int_of(
        &mut self,
        idx: Idx<Expr>,
        value: impl Into<LitValue>,
        base: volt_ast::NumBase,
        sig: Option<crate::expr::Sig>,
        span: Span,
    ) -> String {
        let value = value.into();
        if sig.is_none() {
            if let Some(origin) = self.loop_origin(idx) {
                self.refuse_loop_width(&origin, span);
                return value.to_string();
            }
        }
        self.fmt_int(value, base, sig, span)
    }

    /// `idx`'in değerini bir döngü değişkeni kuruyor mu (`i`, `-i`, `i + 1`;
    /// literal olup olmadığını `literal_value` söyler). `as`'ın işleneni
    /// böyleyse her yinelemede soneksiz literaldir (#652).
    pub(crate) fn is_loop_literal(&self, idx: Idx<Expr>) -> bool {
        let mut vars = Vec::new();
        self.collect_loop_vars(idx, &mut vars);
        !vars.is_empty()
    }

    /// `idx`'in değerini döngü değişkenleri kuruyorsa onlar.
    fn loop_origin(&self, idx: Idx<Expr>) -> Option<LoopOrigin> {
        let bare = match self.ast.generate.loop_literals.get(&idx) {
            Some(lit) => lit.bare,
            None => matches!(self.ast.exprs[idx].kind, ExprKind::Path(_)),
        };
        let mut vars = Vec::new();
        self.collect_loop_vars(idx, &mut vars);
        (!vars.is_empty()).then_some(LoopOrigin { vars, bare })
    }

    /// Literal aritmetiğinin ağacındaki (`fold_literal_arith`) döngü
    /// değişkenleri: blok içinde değişkene bağlanan yol, modül düzeyinde
    /// açılımın literali.
    fn collect_loop_vars(&self, idx: Idx<Expr>, out: &mut Vec<String>) {
        let mut push = |v: &str| {
            if !out.iter().any(|o| o == v) {
                out.push(v.to_string());
            }
        };
        if let Some(lit) = self.ast.generate.loop_literals.get(&idx) {
            lit.vars.iter().for_each(|v| push(v));
            return;
        }
        let kind = &self.ast.exprs[idx].kind;
        if let ExprKind::Path(_) = kind {
            if let (Res::Loop(_), Some(name)) =
                (self.resolve(idx), crate::path_single(self.ast, idx))
            {
                push(written_name(name));
            }
        } else if let ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } = kind
        {
            self.collect_loop_vars(*operand, out);
        } else if let ExprKind::Binary { op, lhs, rhs } = kind {
            if crate::expr::is_arith(*op) {
                self.collect_loop_vars(*lhs, out);
                self.collect_loop_vars(*rhs, out);
            }
        }
    }

    /// E2005: döngü değişkeninden gelen literalin genişliği belirlenemiyor.
    /// Blok içi döngüde tanı yinelemenin zinciriyle bekler, en dıştaki
    /// döngünün sonunda katlanır ([`Emitter::flush_loop_width`]).
    fn refuse_loop_width(&mut self, origin: &LoopOrigin, span: Span) {
        let first = &origin.vars[0];
        let (message, label) = if origin.bare {
            (
                lstr!(
                    en: "cannot determine the width of the loop variable '{first}'";
                    tr: "'{first}' döngü değişkeninin genişliği belirlenemiyor"
                ),
                lstr!(
                    en: "'{first}' is an unsuffixed literal in each iteration";
                    tr: "'{first}' her yinelemede soneksiz bir literal"
                ),
            )
        } else {
            let names = origin
                .vars
                .iter()
                .map(|v| format!("'{v}'"))
                .collect::<Vec<_>>()
                .join(", ");
            let message = if origin.vars.len() == 1 {
                lstr!(
                    en: "cannot determine the width of an expression built from the loop variable {names}";
                    tr: "{names} döngü değişkeniyle kurulan ifadenin genişliği belirlenemiyor"
                )
            } else {
                lstr!(
                    en: "cannot determine the width of an expression built from the loop variables {names}";
                    tr: "{names} döngü değişkenleriyle kurulan ifadenin genişliği belirlenemiyor"
                )
            };
            (
                message,
                lstr!(
                    en: "computed from {names} in each iteration";
                    tr: "her yinelemede {names} ile hesaplanıyor"
                ),
            )
        };
        let d = Diagnostic::error(
            ErrorCode::E2005,
            message,
            LabeledSpan::primary(span, label),
            lstr!(
                en: "give the other operand a width (e.g. 3u8 instead of 3), cast the loop variable (e.g. ({first} as u8) instead of {first}), or assign the loop variable to a typed let and use the let (e.g. let k : u8 = {first})";
                tr: "öteki işlenene bir genişlik verin (ör. 3 yerine 3u8), döngü değişkenine tip dönüşümü uygulayın (ör. {first} yerine ({first} as u8)) ya da döngü değişkenini tipli bir let'e atayıp let'i kullanın (ör. let k : u8 = {first})"
            ),
        )
        .with_note(
            NoteKind::Reason,
            lstr!(
                en: "in each iteration a loop variable is an unsuffixed integer literal, and an unsuffixed literal takes its width from the operand or target it is used with; here nothing gives it one";
                tr: "döngü değişkeni her yinelemede soneksiz bir tamsayı literalidir; soneksiz literal genişliğini birlikte kullanıldığı işlenenden ya da hedeften alır, burada genişlik veren bir şey yok"
            ),
        );
        if self.loop_vars.is_empty() {
            // Modül düzeyi açılım: kopyaları volt-hir'in toplayıcısı katlar
            // ve yineleme notunu yazar (`annotate_generate`).
            if !self.diagnostics.contains(&d) {
                self.diagnostics.push(d);
            }
            return;
        }
        let chain: IterationChain = self
            .loop_vars
            .iter()
            .map(|l| (written_name(&l.name).to_string(), l.value))
            .collect();
        let at = self.diagnostics.len();
        self.loop_width.push((d, chain, at));
    }

    /// En dıştaki blok içi döngünün sonunda: aynı tanının yinelemelerdeki
    /// kopyaları bir kez, notu ve döngünün başlığındaki ikincil etiketiyle
    /// (tip denetiminin yineleme başına tanılarıyla aynı biçim, ADR-0172 §4).
    /// Tanı ilk kopyasının verildiği yere girer: öteki tanılarla sırası
    /// #635 öncesindeki gibidir.
    pub(crate) fn flush_loop_width(&mut self, f: &ForStmt) {
        let header = Span {
            end: self.ast.exprs[f.end].span.end,
            ..f.var.span
        };
        let mut folder: TaggedFolder<(IterationChain, usize)> = TaggedFolder::default();
        for (d, chain, at) in std::mem::take(&mut self.loop_width) {
            folder.push(d, [(chain, at)]);
        }
        // Katlanan tanılar ilk görülme sırasıyla gelir, yerleri azalmaz;
        // her ekleme sonrakilerin yerini bir kaydırır.
        let mut inserted = 0;
        for (d, tags) in folder.finish() {
            let at = tags.first().map_or(0, |t| t.1);
            // Aynı yinelemede iki kez yazılan ifade yinelemeyi bir kez sayar.
            let mut seen = HashSet::new();
            let chains: Vec<IterationChain> = tags
                .into_iter()
                .map(|t| t.0)
                .filter(|c| seen.insert(c.clone()))
                .collect();
            let d = d
                .with_note(NoteKind::Note, iteration_note(&chains))
                .with_secondary(header, unrolled_here_label());
            if !self.diagnostics.contains(&d) {
                let at = (at + inserted).min(self.diagnostics.len());
                self.diagnostics.insert(at, d);
                inserted += 1;
            }
        }
    }
}
