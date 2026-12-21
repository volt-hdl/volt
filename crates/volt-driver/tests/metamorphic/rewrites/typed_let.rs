//! A typed `let` and an intermediate typed `let` of the same type (#678).
//!
//! Source: type-inference.md §3.9 names the typed `let` a check-mode
//! position ("check mode (typed `let`, assignment target, port binding,
//! fn return, argument): the expected type is pushed into every arm, the
//! result has that type"); §4: check mode pushes the expected type into
//! the expression, into both branches of an `if` and into every arm of a
//! `match`, and pushed arithmetic is computed at the target's width (§5,
//! ADR-0041). ADR-0177 Decisions 1 and 3: in an arm of an `if` or `match`
//! expression written to a wider target, ordinary arithmetic is pushed to
//! the target, in both forms alike. So
//!
//! ```text
//! let y : T = e                 let y_mm : T = e
//!                               let y : T = y_mm
//! ```
//!
//! are one design (`typed-let-to-intermediate`): both push `T` into `e`.
//! And, when the value is an `if` or `match` expression,
//!
//! ```text
//! let y : T = if c { a } else { b }      let y_mm0 : T = a
//!                                        let y_mm1 : T = b
//!                                        let y : T = if c { y_mm0 } else { y_mm1 }
//! ```
//!
//! are one design (`arm-to-typed-let`): §4 pushes `T` into each arm, the
//! check a typed `let` of `T` makes. An `else if` chain is followed to its
//! last arm. The earlier form keeps the expression where it was: on
//! 0.1.17 both of its sides computed #667's arm at its natural width
//! (511); the second form alone moves the arm to another check-mode
//! position (#678).
//!
//! Exception (type-inference.md §3.3, ADR-0145 Decision 8, ADR-0177
//! Decision 2): a `Trit` product that is the arm wraps in its own `iN`,
//! while the whole value of a typed `let` is pushed to the target; there
//! the two forms differ on purpose. The rewrite cannot see types, so it
//! moves no arm with a `*` outside brackets (an ordinary product, too). A
//! `match` arm whose pattern may bind a name (a bracket, or a name that is
//! not part of a `::` path) is not moved either: its value may read the
//! binding. The intermediate `let` of an arm has the type without its
//! domain annotation: the arm's domain is inferred, and `y` joins it with
//! the condition as before (domain-inference.md K5). No arm of a `let`
//! whose type is `Delayed` is moved: such a `let` whose arms have
//! different delays is a retiming assertion that is not compared (§12),
//! while an intermediate `let` of one arm is compared with its delay.
//!
//! Scope: a `let` with a type, at the start of its line, at module level or inside
//! `comb` and `on` (at any depth there); not in a `fn`, a `test`, a
//! `pipeline` or a module-level `for`; not with a width expression in its
//! type (`uint<i + 1>`) inside a `for` of a process: the rewrite writes the
//! type more than once, and a width that reads the loop variable would
//! report its E2021 once for each copy (ADR-0172). The statement forms of `if` and
//! `match` are not related to the expression forms here: whether they
//! give one value is the open decision #668. The new names are fresh:
//! `y_mm`, `y_mm0`, ..., with a longer stem when the source holds it.
//!
//! The location map (ADR-0117 §2, §3): the name, the type and every moved
//! value are copies anchored to the original; the new names are the
//! rewrite's own text.

use crate::metamorphic::edit::{Builder, Edit};
use crate::metamorphic::lex::{self, Kind, Tok};
use crate::metamorphic::rewrites::annot_decl::{expr_end, is_module_body};
use crate::metamorphic::rewrites::if_match::if_expr;
use crate::metamorphic::rewrites::match_form::{body_open, expr_arms};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    Module,
    /// `comb` or `on`, and every block inside them.
    Process,
    /// A block of a process that is, or is inside, the body of a `for`.
    ProcessFor,
    Other,
}

/// For every token, the block it sits in directly.
fn blocks(src: &str, toks: &[Tok]) -> Vec<Block> {
    let mut stack: Vec<Block> = Vec::new();
    let mut out = Vec::with_capacity(toks.len());
    for (k, t) in toks.iter().enumerate() {
        let parent = stack.last().copied().unwrap_or(Block::Other);
        out.push(parent);
        match lex::text(src, t) {
            "{" => {
                let mut s = k;
                while s > 0 && !toks[s].line_start {
                    s -= 1;
                }
                let label = lex::text(src, &toks[s]);
                stack.push(if is_module_body(src, toks, k) {
                    Block::Module
                } else if parent == Block::ProcessFor
                    || (parent == Block::Process && label == "for")
                {
                    Block::ProcessFor
                } else if parent == Block::Process
                    || (parent == Block::Module && matches!(label, "comb" | "on"))
                {
                    Block::Process
                } else {
                    Block::Other
                });
            }
            "}" => {
                stack.pop();
            }
            _ => {}
        }
    }
    out
}

/// A typed `let`: token indices of its name, of its type (`first..end`)
/// and of its value (`first..end`).
struct TypedLet {
    name: usize,
    ty: (usize, usize),
    value: (usize, usize),
}

/// `let y : T = e` at `k`, at the start of its line, in a module body or a
/// process.
fn typed_let(src: &str, toks: &[Tok], block: &[Block], k: usize) -> Option<TypedLet> {
    let t = |m: usize| toks.get(m).map(|x| lex::text(src, x));
    if t(k)? != "let" || !toks[k].line_start || block[k] == Block::Other {
        return None;
    }
    let name = k + 1;
    if toks.get(name)?.kind != Kind::Ident || lex::is_keyword(t(name)?) || t(name + 1)? != ":" {
        return None;
    }
    let eq = (name + 2..toks.len())
        .take_while(|&m| !toks[m].line_start && !matches!(t(m), Some(";" | "{" | "}")))
        .find(|&m| t(m) == Some("="))?;
    let width = (name + 2..eq).any(|m| t(m) == Some("<"));
    if eq == name + 2 || (block[k] == Block::ProcessFor && width) {
        return None;
    }
    let end = expr_end(src, toks, eq + 1);
    (end > eq + 1).then_some(TypedLet {
        name,
        ty: (name + 2, eq),
        value: (eq + 1, end),
    })
}

/// `name_mm`, made longer until the source does not hold it; the names
/// the rewrite adds start with it.
fn fresh(src: &str, name: &str) -> String {
    let mut stem = format!("{name}_mm");
    while src.contains(&stem) {
        stem.push('m');
    }
    stem
}

fn bytes(toks: &[Tok], (first, end): (usize, usize)) -> (usize, usize) {
    (toks[first].start, toks[end - 1].end)
}

/// `let y : T = e` → `let y_mm : T = e` + `let y : T = y_mm`.
pub fn let_to_intermediate(src: &str) -> Vec<Edit> {
    let toks = lex::lex(src);
    let block = blocks(src, &toks);
    let mut edits = Vec::new();
    for k in 0..toks.len() {
        let Some(l) = typed_let(src, &toks, &block, k) else {
            continue;
        };
        let stem = fresh(src, lex::text(src, &toks[l.name]));
        let ind = lex::indent_of(src, toks[k].start);
        let name = bytes(&toks, (l.name, l.name + 1));
        let ty = bytes(&toks, l.ty);
        let value = bytes(&toks, l.value);
        let mut b = Builder::new(src);
        b.lit(&format!("let {stem} : "))
            .copy(ty.0, ty.1)
            .lit(" = ")
            .copy(value.0, value.1)
            .lit(&format!("\n{ind}let "))
            .copy(name.0, name.1)
            .lit(" : ")
            .copy(ty.0, ty.1)
            .lit(&format!(" = {stem}"));
        edits.push(b.finish(toks[k].start, value.1));
    }
    edits
}

/// The value tokens of the arms of the `if` chain at `k`, in order.
fn if_arms(src: &str, toks: &[Tok], k: usize, out: &mut Vec<(usize, usize)>) -> Option<usize> {
    let (open, close, e, last) = if_expr(src, toks, k)?;
    out.push((open + 1, close));
    if lex::text(src, &toks[e]) == "{" {
        out.push((e + 1, last));
    } else {
        if_arms(src, toks, e, out)?;
    }
    Some(last)
}

/// The tokens `first..end` with every pair of parentheses around all of
/// them removed.
fn unwrap_parens(src: &str, toks: &[Tok], (mut first, mut end): (usize, usize)) -> (usize, usize) {
    while end > first + 1
        && lex::text(src, &toks[first]) == "("
        && lex::closing(src, toks, first) == Some(end - 1)
    {
        first += 1;
        end -= 1;
    }
    (first, end)
}

/// Does the arm hold a `*` outside brackets? Its top operation may then
/// be a `Trit` product (ADR-0177 Decision 2), which the rewrite does not
/// move.
pub(super) fn may_be_product(src: &str, toks: &[Tok], arm: (usize, usize)) -> bool {
    let (first, end) = unwrap_parens(src, toks, arm);
    lex::top_level(src, toks, first, end)
        .into_iter()
        .any(|m| lex::text(src, &toks[m]) == "*")
}

/// Does a `match` pattern bind no name? Literals, `true`, `false`, `_`,
/// ranges, `|` and `::` paths bind none; a bracket or another name may.
/// A guard (`if ...` after the pattern) is not looked at.
fn binds_nothing(src: &str, toks: &[Tok], (first, end): (usize, usize)) -> bool {
    let t = |m: usize| lex::text(src, &toks[m]);
    for (m, tok) in toks.iter().enumerate().take(end).skip(first) {
        match t(m) {
            "if" => return true,
            "(" | "[" | "{" => return false,
            "true" | "false" | "_" => {}
            s if tok.kind == Kind::Ident => {
                let path = (m > first && t(m - 1) == "::") || (m + 1 < end && t(m + 1) == "::");
                if lex::is_keyword(s) || !path {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

/// The token range `first..end` that covers bytes `start..stop`.
fn tokens_of(toks: &[Tok], (start, stop): (usize, usize)) -> Option<(usize, usize)> {
    let first = toks.iter().position(|x| x.start == start)?;
    let last = toks.iter().position(|x| x.end == stop)?;
    (last >= first).then_some((first, last + 1))
}

/// The arms the rewrite moves when the value `first..end` is a whole
/// `if` or `match` expression.
fn movable_arms(src: &str, toks: &[Tok], (first, end): (usize, usize)) -> Vec<(usize, usize)> {
    let arms = (|| match lex::text(src, &toks[first]) {
        "if" => {
            let mut arms = Vec::new();
            let last = if_arms(src, toks, first, &mut arms)?;
            (last + 1 == end).then_some(arms)
        }
        "match" => {
            let open = body_open(src, toks, first)?;
            let close = lex::closing(src, toks, open)?;
            if close + 1 != end {
                return None;
            }
            let mut arms = Vec::new();
            for (pat, value) in expr_arms(src, toks, open, close)? {
                if binds_nothing(src, toks, tokens_of(toks, pat)?) {
                    arms.push(tokens_of(toks, value)?);
                }
            }
            Some(arms)
        }
        _ => None,
    })()
    .unwrap_or_default();
    arms.into_iter()
        .filter(|&a| !may_be_product(src, toks, a))
        .collect()
}

/// `let y : T = if c { a } else { b }` → `let y_mm0 : T = a`,
/// `let y_mm1 : T = b`, `let y : T = if c { y_mm0 } else { y_mm1 }`; a
/// `match` expression alike, arm by arm.
pub fn arm_to_let(src: &str) -> Vec<Edit> {
    let toks = lex::lex(src);
    let block = blocks(src, &toks);
    let mut edits = Vec::new();
    for k in 0..toks.len() {
        let Some(l) = typed_let(src, &toks, &block, k) else {
            continue;
        };
        let arms = movable_arms(src, &toks, l.value);
        // The type without its domain annotation.
        let ty_end = lex::top_level(src, &toks, l.ty.0, l.ty.1)
            .into_iter()
            .find(|&m| lex::text(src, &toks[m]) == "@")
            .unwrap_or(l.ty.1);
        let delayed = (l.ty.0..l.ty.1).any(|m| lex::text(src, &toks[m]) == "Delayed");
        if arms.is_empty() || ty_end == l.ty.0 || delayed {
            continue;
        }
        let stem = fresh(src, lex::text(src, &toks[l.name]));
        let ind = lex::indent_of(src, toks[k].start);
        let ty = bytes(&toks, (l.ty.0, ty_end));
        let mut b = Builder::new(src);
        for (i, &arm) in arms.iter().enumerate() {
            let v = bytes(&toks, arm);
            b.lit(&format!("let {stem}{i} : "))
                .copy(ty.0, ty.1)
                .lit(" = ")
                .copy(v.0, v.1)
                .lit(&format!("\n{ind}"));
        }
        let mut at = toks[k].start;
        for (i, &arm) in arms.iter().enumerate() {
            let v = bytes(&toks, arm);
            b.copy(at, v.0).lit(&format!("{stem}{i}"));
            at = v.1;
        }
        let end = toks[l.value.1 - 1].end;
        b.copy(at, end);
        edits.push(b.finish(toks[k].start, end));
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metamorphic::edit::apply;

    #[test]
    fn let_becomes_intermediate() {
        let src = "module M {\n    let s : u9 = a + b\n    comb {\n        if go {\n            let d : u8 @Fast = a ^ b\n        }\n    }\n    on clk {\n        let e : u9 = r + 1\n    }\n}\n";
        let r = apply(src, let_to_intermediate(src));
        assert_eq!(
            r.text,
            "module M {\n    let s_mm : u9 = a + b\n    let s : u9 = s_mm\n    comb {\n        if go {\n            let d_mm : u8 @Fast = a ^ b\n            let d : u8 @Fast = d_mm\n        }\n    }\n    on clk {\n        let e_mm : u9 = r + 1\n        let e : u9 = e_mm\n    }\n}\n"
        );
        assert_eq!(r.edits(), 3);
        // In a `for` of a process, a type without a width expression.
        let src = "module M {\n    comb {\n        for i in 0..3 {\n            let t : u8 = if c { a } else { 0 }\n        }\n    }\n}\n";
        assert_eq!(let_to_intermediate(src).len(), 1);
        assert_eq!(arm_to_let(src).len(), 1);
    }

    /// #667's shape: on 0.1.17 the arm `a - b` of an `if` written to a
    /// `u12` was computed at 9 bits (511 for a = 0, b = 1), and at 12 bits
    /// (4095) once moved to a typed `let` of its own. The rewritten text is
    /// the one measured with the 0.1.17 release (#678).
    #[test]
    fn the_arms_of_667_move_to_typed_lets() {
        let src = "module M {\n    let t : u12 = if sel { a - b } else { 0 }\n    y = t\n}\n";
        let r = apply(src, arm_to_let(src));
        assert_eq!(
            r.text,
            "module M {\n    let t_mm0 : u12 = a - b\n    let t_mm1 : u12 = 0\n    let t : u12 = if sel { t_mm0 } else { t_mm1 }\n    y = t\n}\n"
        );
        // The issue's form alone keeps `a - b` where it was.
        let whole = apply(src, let_to_intermediate(src));
        assert!(whole
            .text
            .contains("let t_mm : u12 = if sel { a - b } else { 0 }\n"));
    }

    #[test]
    fn match_arms_and_else_if_chains_move() {
        let src = "module M {\n    comb {\n        let m : u12 @D = match s { 0 => a - b, E::B | 2 => a + b, _ => 0 }\n    }\n    on clk {\n        let n : u10 = if p { a } else if q { b + 1 } else { c }\n    }\n}\n";
        let r = apply(src, arm_to_let(src));
        assert_eq!(
            r.text,
            "module M {\n    comb {\n        let m_mm0 : u12 = a - b\n        let m_mm1 : u12 = a + b\n        let m_mm2 : u12 = 0\n        let m : u12 @D = match s { 0 => m_mm0, E::B | 2 => m_mm1, _ => m_mm2 }\n    }\n    on clk {\n        let n_mm0 : u10 = a\n        let n_mm1 : u10 = b + 1\n        let n_mm2 : u10 = c\n        let n : u10 = if p { n_mm0 } else if q { n_mm1 } else { n_mm2 }\n    }\n}\n"
        );
    }

    /// #685: the value of `wr_pending` in `examples/soc/bus.volt` goes on
    /// with `else` at the start of a line.
    #[test]
    fn a_value_over_several_lines_moves_whole() {
        let src = "module M {\n    let p : bool = if s == 0 { a }\n                   else if s == 1 { b }\n                   else { c }\n    let q : bool = p\n                   && a\n    y = q\n}\n";
        assert_eq!(
            apply(src, let_to_intermediate(src)).text,
            "module M {\n    let p_mm : bool = if s == 0 { a }\n                   else if s == 1 { b }\n                   else { c }\n    let p : bool = p_mm\n    let q_mm : bool = p\n                   && a\n    let q : bool = q_mm\n    y = q\n}\n"
        );
        assert_eq!(
            apply(src, arm_to_let(src)).text,
            "module M {\n    let p_mm0 : bool = a\n    let p_mm1 : bool = b\n    let p_mm2 : bool = c\n    let p : bool = if s == 0 { p_mm0 }\n                   else if s == 1 { p_mm1 }\n                   else { p_mm2 }\n    let q : bool = p\n                   && a\n    y = q\n}\n"
        );
    }

    /// ADR-0177 Decision 2: an arm that is a `Trit` product wraps in its own
    /// `iN`, the whole value of a typed `let` is pushed; the rewrite cannot
    /// see the types and moves no arm with a `*` outside brackets.
    #[test]
    fn a_product_arm_stays() {
        let src = "module M {\n    let p : i12 = if sel { t * w } else { 0 }\n    let q : i12 = match sel { true => -t * w, _ => (t * w) }\n    let u : i12 = if sel { (t * w) + 1 } else { (t * w) as i12 }\n}\n";
        let r = apply(src, arm_to_let(src));
        assert_eq!(
            r.text,
            "module M {\n    let p_mm0 : i12 = 0\n    let p : i12 = if sel { t * w } else { p_mm0 }\n    let q : i12 = match sel { true => -t * w, _ => (t * w) }\n    let u_mm0 : i12 = (t * w) + 1\n    let u_mm1 : i12 = (t * w) as i12\n    let u : i12 = if sel { u_mm0 } else { u_mm1 }\n}\n"
        );
    }

    #[test]
    fn an_arm_that_may_read_a_binding_stays() {
        let src = "module M {\n    let v : u9 = match o { Opt::Some(x) => x + 1, IDLE => a, Opt::None if go => b, _ => 0 }\n}\n";
        let r = apply(src, arm_to_let(src));
        assert_eq!(
            r.text,
            "module M {\n    let v_mm0 : u9 = b\n    let v_mm1 : u9 = 0\n    let v : u9 = match o { Opt::Some(x) => x + 1, IDLE => a, Opt::None if go => v_mm0, _ => v_mm1 }\n}\n"
        );
    }

    #[test]
    fn names_are_fresh() {
        let src =
            "module M {\n    let t_mm : u8 = a\n    let t : u9 = if c { a + b } else { b }\n}\n";
        let r = apply(src, let_to_intermediate(src));
        assert!(r.text.contains("let t_mmm : u9 = if c"));
        assert!(r.text.contains("let t_mm_mm : u8 = a\n"));
        let r = apply(src, arm_to_let(src));
        assert!(r.text.contains("let t_mmm0 : u9 = a + b\n"));
    }

    #[test]
    fn not_sites() {
        for src in [
            // No type, a let that is not at the start of its line.
            "module M {\n    let c = Child { x }\n    comb { let y : u8 = a }\n}\n",
            // A fn, a test, a pipeline, a module-level for.
            "fn f(x: u8) -> u9 {\n    let y : u9 = x + 1\n    y\n}\n",
            "test \"t\" {\n    let y : u9 = if c { 1 } else { 2 }\n}\n",
            "module M {\n    pipeline P {\n        stage s {\n            let y : u9 = a + b\n        }\n    }\n}\n",
            "module M {\n    for i in 0..2 {\n        let y : u9 = a + b\n    }\n}\n",
            // A width expression in a `for` of a process (ADR-0172).
            "module M {\n    comb {\n        for i in 0..3 {\n            if go {\n                let t : uint<i + 1> = if c { i } else { 0 }\n            }\n        }\n    }\n}\n",
        ] {
            assert!(let_to_intermediate(src).is_empty(), "{src}");
            assert!(arm_to_let(src).is_empty(), "{src}");
        }
        for src in [
            // The if or match is not the whole value; a statement form.
            "module M {\n    let y : u9 = (if c { a } else { b }) + 1\n}\n",
            "comb {\n    if c { y = a - b } else { y = 0 }\n}\n",
            // Every arm may be a product.
            "module M {\n    let y : i12 = if c { t * w } else { w * t }\n}\n",
            // A retiming assertion (type-inference.md §12).
            "module M {\n    let y : Delayed<u32, 1> = if s2 != 0 { s2 } else { s1 }\n}\n",
        ] {
            assert!(arm_to_let(src).is_empty(), "{src}");
        }
    }

    #[test]
    fn map_back_to_the_original() {
        let src = "module M {\n    let t : u12 = if sel { a - bb } else { 0 }\n}\n";
        for edits in [let_to_intermediate(src), arm_to_let(src)] {
            let r = apply(src, edits);
            // The moved value maps back to itself, wherever it now stands.
            let new = r.text.find("bb").unwrap();
            let old = src.find("bb").unwrap();
            assert_eq!(r.to_orig(new), (old, old));
            // The name of the original `let` too.
            let new = r.text.find("let t ").unwrap() + 4;
            let old = src.find("let t ").unwrap() + 4;
            assert_eq!(r.to_orig(new), (old, old));
        }
    }
}
