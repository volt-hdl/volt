//! Üreticinin sabit değerlendiricisinin (`volt_ast::const_eval`) henüz
//! katlayamadığı yapı: `as`, `~` ve fonksiyon çağrısı (`clog2`). Tip
//! denetimi bu sabitleri hesaplar (ADR-0167 Karar 2 ve 3); üretici kendi
//! değerlendiricisiyle katlar ve onları bilmez (ADR-0136). Kabul edilen
//! girdi kümesi değişmez: bu modül yalnız E2005 ve E0003'ün nedenini
//! bulur (#422). Kapatılması IR'nin işi (üretici değeri tip denetiminden
//! okur).

use volt_ast::const_eval::{Binding, Scope, MAX_CONST_DEPTH};
use volt_ast::{Expr, ExprKind, Idx, SourceFile, UnOp};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

use crate::Emitter;

/// Üreticinin değerini yazamadığı yer.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Target<'n> {
    /// Skaler `const` (kullanım yerinde literal olarak yazılır).
    Const(&'n str),
    /// `bits<N>`, `uint<N>`, `sint<N>` genişliği.
    Width,
    /// `[T; N]` uzunluğu.
    Length,
}

/// Katlanamayan yapı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Construct {
    /// `x as T`.
    Cast,
    /// `~x`.
    BitNot,
    /// `f(..)`; ad, çağrılan tek parçalı bir yolsa.
    Call(Option<String>),
}

/// Bulunan yapı ve onu içeren en içteki sabitin adı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unfoldable {
    pub(crate) construct: Construct,
    /// Yapının bulunduğu `const` (ad zinciri izlenir); ifadenin kendisinde
    /// ve `in_const` verilmemişse `None`.
    pub(crate) in_const: Option<String>,
}

impl Unfoldable {
    /// Okura dönük ad: `'as'`, `'~'`, `a call to 'clog2'`.
    pub(crate) fn what(&self) -> String {
        match &self.construct {
            Construct::Cast => "'as'".to_string(),
            Construct::BitNot => "'~'".to_string(),
            Construct::Call(Some(f)) => lstr!(
                en: "a call to '{f}'";
                tr: "'{f}' çağrısı"
            ),
            Construct::Call(None) => lstr!(
                en: "a function call";
                tr: "fonksiyon çağrısı"
            ),
        }
    }
}

/// `root`'un (ve adını verdiği sabitlerin) önce-kök sırasıyla ilk
/// katlanamayan yapısı. `in_const`: `root` bir sabitin değeriyse o
/// sabitin adı. Ortak değerlendiricinin sınırıyla aynı: kök 0. düzey,
/// [`MAX_CONST_DEPTH`]. düzeyden derindeki düğüme bakılmaz.
pub(crate) fn find(
    ast: &SourceFile,
    scope: &dyn Scope,
    root: Idx<Expr>,
    in_const: Option<&str>,
) -> Option<Unfoldable> {
    search(ast, scope, root, in_const, MAX_CONST_DEPTH + 1)
}

fn search(
    ast: &SourceFile,
    scope: &dyn Scope,
    e: Idx<Expr>,
    in_const: Option<&str>,
    budget: u32,
) -> Option<Unfoldable> {
    // Kalan düzey sayısı; biten bütçe derinlik sınırıdır.
    let budget = budget.checked_sub(1)?;
    let kind = &ast.exprs[e].kind;
    let construct = if let ExprKind::Cast { .. } = kind {
        Some(Construct::Cast)
    } else if let ExprKind::Unary {
        op: UnOp::BitNot, ..
    } = kind
    {
        Some(Construct::BitNot)
    } else if let ExprKind::Call { callee, .. } = kind {
        Some(Construct::Call(callee_name(ast, *callee)))
    } else {
        None
    };
    if let Some(construct) = construct {
        return Some(Unfoldable {
            construct,
            in_const: in_const.map(str::to_string),
        });
    }
    if let ExprKind::Path(p) = kind {
        let Binding::Const { value, .. } = scope.bind(e) else {
            return None;
        };
        let name = p.segments.last().map(|s| s.text.as_str());
        return search(ast, scope, value, name, budget);
    }
    volt_ast::visit::expr_children(kind)
        .into_iter()
        .find_map(|child| search(ast, scope, child, in_const, budget))
}

fn callee_name(ast: &SourceFile, callee: Idx<Expr>) -> Option<String> {
    let ExprKind::Path(p) = &ast.exprs[callee].kind else {
        return None;
    };
    let [seg] = p.segments.as_slice() else {
        return None;
    };
    Some(seg.text.clone())
}

impl Emitter<'_> {
    /// Üreticinin katlayamadığı sabitin tanısı (#422; #498'in kalıbı,
    /// ADR-0125): ileti ne olduğunu, reason notu nedenini (tip denetimi
    /// değeri bilir, üretici `as`/`~`/çağrıyı katlayamaz), help değeri
    /// yazmayı söyler. Kod (E2005, E0003) ve kabul edilen girdi aynı kalır.
    pub(crate) fn refuse_unfoldable(
        &mut self,
        code: ErrorCode,
        message: String,
        span: Span,
        found: &Unfoldable,
        target: Target<'_>,
    ) {
        let what = found.what();
        let code_text = code.as_str();
        let reason = match target {
            Target::Const(name) => lstr!(
                en: "the type checker computes this value, but the SystemVerilog emitter folds constants on its own and cannot fold {what} yet; without the value it cannot write '{name}' into the SystemVerilog";
                tr: "tip denetimi bu değeri hesaplıyor, ama SystemVerilog üreticisi sabitleri kendisi katlar ve {what} içeren bir sabiti henüz katlayamaz; değer olmadan '{name}' sabitini SystemVerilog'a yazamaz"
            ),
            Target::Width => lstr!(
                en: "the type checker computes this value, but the SystemVerilog emitter folds constants on its own and cannot fold {what} yet; without the value it cannot write the width into the SystemVerilog";
                tr: "tip denetimi bu değeri hesaplıyor, ama SystemVerilog üreticisi sabitleri kendisi katlar ve {what} içeren bir sabiti henüz katlayamaz; değer olmadan genişliği SystemVerilog'a yazamaz"
            ),
            Target::Length => lstr!(
                en: "the type checker computes this value, but the SystemVerilog emitter folds constants on its own and cannot fold {what} yet; without the value it cannot write the length into the SystemVerilog";
                tr: "tip denetimi bu değeri hesaplıyor, ama SystemVerilog üreticisi sabitleri kendisi katlar ve {what} içeren bir sabiti henüz katlayamaz; değer olmadan uzunluğu SystemVerilog'a yazamaz"
            ),
        };
        let help = match (found.in_const.as_deref(), target) {
            (Some(c), _) | (None, Target::Const(c)) => lstr!(
                en: "write the value of '{c}' as an integer literal in its declaration (see volt explain {code_text})";
                tr: "'{c}' sabitinin değerini bildiriminde tamsayı literali olarak yazın (bkz. volt explain {code_text})"
            ),
            (None, Target::Length) => lstr!(
                en: "write the length N of [T; N] as an integer literal (see volt explain {code_text})";
                tr: "[T; N]'deki N uzunluğunu tamsayı literali olarak yazın (bkz. volt explain {code_text})"
            ),
            (None, Target::Width) => lstr!(
                en: "write the width N of bits<N> as an integer literal (see volt explain {code_text})";
                tr: "bits<N>'deki N genişliğini tamsayı literali olarak yazın (bkz. volt explain {code_text})"
            ),
        };
        let diag = Diagnostic::error(code, message, LabeledSpan::primary(span, ""), help)
            .with_note(NoteKind::Reason, reason);
        if !self.diagnostics.contains(&diag) {
            self.diagnostics.push(diag);
        }
    }
}
