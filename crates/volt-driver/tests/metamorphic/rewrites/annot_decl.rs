//! A domain (and trust) annotation on a `wire` and on a `let` (#211).
//!
//! Source: ADR-0088 and domain-inference.md K1: a `wire`, a module `let`
//! and a `reg` may carry `@D`; "the annotation in a declaration FIXES the
//! signal's domain and is CHECKED: a driver or a value in another domain
//! is E3001"; ADR-0088's table gives `wire x : T @A` ("the wire is in A;
//! its drivers are checked by K6") and `let x : T @A = e` ("e's domain
//! must be A") the same check. K11 (ADR-0052): "a signal's level is its
//! domain's level: a `@D` declaration whose domain has a trust_level
//! takes that level", for both. type-inference.md §3.9 lists the typed
//! `let` and the assignment target as the same check context; and
//! sv-mapping.md §5.2 and §16.3 lower both to a declared net driven by a
//! continuous assignment. So, at module level,
//!
//! ```text
//! wire w : T @D          let w : T @D = e
//! w = e
//! ```
//!
//! are one design. Only that shape is rewritten: a module-level `wire`
//! with a type and an annotation whose next statement is its one driver,
//! a module-level assignment to the whole name, and a module-level `let`
//! with a type and an annotation. The name is assigned nowhere else and
//! not read before the assignment (a `let` is visible only after it,
//! name-resolution.md §5). A wire driven from `comb` is not rewritten:
//! whether `let` and `wire` + `comb` are one design is #291.
//!
//! The location map (ADR-0117 §2, §3): the name, the type with its
//! annotation and the value are copies, anchored to the original's (the
//! name of the `let` to the wire's declaration); only the keywords and the
//! punctuation are the rewrite's own text.

use crate::metamorphic::edit::{Builder, Edit};
use crate::metamorphic::lex::{self, Kind, Tok};

/// For every token, the index of the `{` of its innermost block.
fn parents(src: &str, toks: &[Tok]) -> Vec<Option<usize>> {
    let mut stack = Vec::new();
    let mut out = Vec::with_capacity(toks.len());
    for (k, t) in toks.iter().enumerate() {
        out.push(stack.last().copied());
        match lex::text(src, t) {
            "{" => stack.push(k),
            "}" => {
                stack.pop();
            }
            _ => {}
        }
    }
    out
}

/// Is `open` the `{` of a module body (a `module` token on its line)?
pub fn is_module_body(src: &str, toks: &[Tok], open: usize) -> bool {
    let mut s = open;
    while s > 0 && !toks[s].line_start {
        s -= 1;
    }
    (s..open).any(|m| lex::text(src, &toks[m]) == "module")
}

/// `name : T @D` from `k` (the name): the end (exclusive) of `@D`.
fn typed_annot(src: &str, toks: &[Tok], k: usize) -> Option<usize> {
    let t = |m: usize| toks.get(m).map(|x| lex::text(src, x));
    if toks.get(k)?.kind != Kind::Ident || lex::is_keyword(t(k)?) || t(k + 1)? != ":" {
        return None;
    }
    let at = (k + 2..toks.len())
        .take_while(|&m| !toks[m].line_start && !matches!(t(m), Some("=" | ";" | "{" | "}")))
        .find(|&m| t(m) == Some("@"))?;
    let d = at + 1;
    (at > k + 2 && toks.get(d)?.kind == Kind::Ident && t(d + 1) != Some("(")).then_some(d + 1)
}

/// The binary operators (operator-precedence.md §1).
const BINARY: &[&str] = &[
    "->", "||", "&&", "==", "!=", "<", ">", "<=", ">=", "|", "^", "&", "<<", ">>", "+", "-", "*",
    "/", "%",
];

/// The end (exclusive) of the expression that starts at `from`; `from`
/// itself when no expression starts there.
///
/// A line break does not end an expression: it is white space
/// (grammar-full.ebnf §16). The expression ends at the token that no rule
/// of §13 can add to it, so `else`, an operator, `.`, `(`, `[` or `as` at
/// the start of a line still belongs to it (#685). Precedence does not
/// move the end and is not looked at. The rule is written here from the
/// grammar because a rewrite does not use the compiler's parser
/// (ADR-0117 §2).
pub fn expr_end(src: &str, toks: &[Tok], from: usize) -> usize {
    expr(src, toks, from, true)
}

fn at<'a>(src: &'a str, toks: &[Tok], m: usize) -> &'a str {
    toks.get(m).map_or("", |x| lex::text(src, x))
}

/// The end of the bracket that opens at `m`, or of the source.
fn group_end(src: &str, toks: &[Tok], m: usize) -> usize {
    lex::closing(src, toks, m).map_or(toks.len(), |c| c + 1)
}

/// An operand, then postfixes and binary operators with their operands.
/// `struct_lit`: may `Name {` open a struct literal? Not in the condition
/// of an `if` or the subject of a `match`, where the `{` is the body's.
fn expr(src: &str, toks: &[Tok], from: usize, struct_lit: bool) -> usize {
    let mut m = operand(src, toks, from, struct_lit);
    while m > from {
        m = match at(src, toks, m) {
            "(" | "[" => group_end(src, toks, m),
            "." => m + 1 + usize::from(toks.get(m + 1).is_some_and(|x| x.kind == Kind::Ident)),
            "as" => type_end(src, toks, m + 1),
            op if BINARY.contains(&op) => operand(src, toks, m + 1, struct_lit),
            _ => break,
        };
    }
    m
}

/// The prefix operators and the primary expression at `m`; `m` after the
/// prefix operators when there is none.
fn operand(src: &str, toks: &[Tok], mut m: usize, struct_lit: bool) -> usize {
    while matches!(at(src, toks, m), "!" | "~" | "-") {
        m += 1;
    }
    let body = |m: usize| match at(src, toks, m) {
        "{" => group_end(src, toks, m),
        _ => m,
    };
    match at(src, toks, m) {
        "(" | "[" => group_end(src, toks, m),
        "if" => loop {
            m = body(expr(src, toks, m + 1, false));
            if at(src, toks, m) != "else" {
                return m;
            }
            m += 1;
            if at(src, toks, m) != "if" {
                return body(m);
            }
        },
        "match" => body(expr(src, toks, m + 1, false)),
        "todo" => m + 1 + usize::from(at(src, toks, m + 1) == "!"),
        "true" | "false" | "stage" => m + 1,
        s => match toks.get(m).map(|x| x.kind) {
            Some(Kind::Number | Kind::Str) => m + 1,
            Some(Kind::Ident) if !lex::is_keyword(s) => {
                let end = path_end(src, toks, m);
                if struct_lit {
                    body(end)
                } else {
                    end
                }
            }
            _ => m,
        },
    }
}

/// `a::b::c` at `m`.
fn path_end(src: &str, toks: &[Tok], mut m: usize) -> usize {
    while at(src, toks, m + 1) == "::" && toks.get(m + 2).is_some_and(|x| x.kind == Kind::Ident) {
        m += 2;
    }
    m + 1
}

/// The type of a cast at `m`: a bracketed type, or a name with its generic
/// arguments, whose `>` (or `>>`, two of them) is no operator.
fn type_end(src: &str, toks: &[Tok], m: usize) -> usize {
    match toks.get(m).map(|x| x.kind) {
        Some(Kind::Punct) if matches!(at(src, toks, m), "(" | "[") => {
            return group_end(src, toks, m);
        }
        Some(Kind::Ident) => {}
        _ => return m,
    }
    let mut m = path_end(src, toks, m);
    if at(src, toks, m) != "<" {
        return m;
    }
    let mut open = 0usize;
    loop {
        m = match at(src, toks, m) {
            "" | ";" | "{" | "}" => return m,
            "(" | "[" => group_end(src, toks, m),
            "<" => {
                open += 1;
                m + 1
            }
            s @ (">" | ">>" | ">>>") => {
                open = open.saturating_sub(s.len());
                if open == 0 {
                    return m + 1;
                }
                m + 1
            }
            _ => m + 1,
        };
    }
}

/// `wire w : T @D` + `w = e` → `let w : T @D = e`.
pub fn wire_to_let(src: &str) -> Vec<Edit> {
    let toks = lex::lex(src);
    let par = parents(src, &toks);
    let t = |m: usize| lex::text(src, &toks[m]);
    let mut edits = Vec::new();
    for k in 0..toks.len() {
        let site = (|| {
            let open = par[k]?;
            if !(t(k) == "wire" && toks[k].line_start && is_module_body(src, &toks, open)) {
                return None;
            }
            let decl_end = typed_annot(src, &toks, k + 1)?;
            // The next statement, on its own line, is the assignment.
            let a = if toks.get(decl_end).map(|x| lex::text(src, x)) == Some(";") {
                decl_end + 1
            } else {
                decl_end
            };
            if !toks.get(a)?.line_start
                || t(a) != t(k + 1)
                || toks.get(a + 1).map(|x| lex::text(src, x)) != Some("=")
            {
                return None;
            }
            let close = lex::closing(src, &toks, open)?;
            // No other statement starts with the name (a second driver,
            // a driver of a part).
            let other = (open..close).any(|m| {
                m != a
                    && m != k + 1
                    && toks[m].kind == Kind::Ident
                    && t(m) == t(k + 1)
                    && (toks[m].line_start || matches!(t(m - 1), "{" | "}" | ";"))
            });
            let end = expr_end(src, &toks, a + 2);
            (!other && end > a + 2).then_some((decl_end, a, end))
        })();
        let Some((decl_end, a, end)) = site else {
            continue;
        };
        let mut b = Builder::new(src);
        b.lit("let ")
            .copy(toks[k + 1].start, toks[k + 1].end)
            .lit(" : ")
            .copy(toks[k + 3].start, toks[decl_end - 1].end)
            .lit(" = ")
            .copy(toks[a + 2].start, toks[end - 1].end);
        edits.push(b.finish(toks[k].start, toks[end - 1].end));
    }
    edits
}

/// `let w : T @D = e` (module level) → `wire w : T @D` + `w = e`.
pub fn let_to_wire(src: &str) -> Vec<Edit> {
    let toks = lex::lex(src);
    let par = parents(src, &toks);
    let t = |m: usize| lex::text(src, &toks[m]);
    let mut edits = Vec::new();
    for k in 0..toks.len() {
        let site = (|| {
            let open = par[k]?;
            if !(t(k) == "let" && toks[k].line_start && is_module_body(src, &toks, open)) {
                return None;
            }
            let decl_end = typed_annot(src, &toks, k + 1)?;
            if toks.get(decl_end).map(|x| lex::text(src, x)) != Some("=") {
                return None;
            }
            let end = expr_end(src, &toks, decl_end + 1);
            (end > decl_end + 1).then_some((decl_end, end))
        })();
        let Some((decl_end, end)) = site else {
            continue;
        };
        let ind = lex::indent_of(src, toks[k].start);
        let name = (toks[k + 1].start, toks[k + 1].end);
        let mut b = Builder::new(src);
        b.lit("wire ")
            .copy(name.0, name.1)
            .lit(" : ")
            .copy(toks[k + 3].start, toks[decl_end - 1].end)
            .lit(&format!("\n{ind}"))
            .copy(name.0, name.1)
            .lit(" = ")
            .copy(toks[decl_end + 1].start, toks[end - 1].end);
        edits.push(b.finish(toks[k].start, toks[end - 1].end));
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metamorphic::edit::apply;

    const WIRE: &str = "module M {\n    in  key : u8 @Sec\n    out o : u8 @Sec\n    wire w : u8 @Sec\n    w = key ^ 1\n    o = w\n}\n";
    const LET: &str = "module M {\n    in  key : u8 @Sec\n    out o : u8 @Sec\n    let w : u8 @Sec = key ^ 1\n    o = w\n}\n";

    #[test]
    fn wire_becomes_let() {
        let r = apply(WIRE, wire_to_let(WIRE));
        assert_eq!(r.text, LET);
        // The annotation and the value are anchored to the original's;
        // the keyword maps back to the declaration and its assignment.
        let sec = r.text.find("@Sec =").unwrap();
        let old = WIRE.find("@Sec\n    w =").unwrap();
        assert_eq!(r.to_orig(sec), (old, old));
        let key = r.text.find("key ^").unwrap();
        let old = WIRE.find("key ^").unwrap();
        assert_eq!(r.to_orig(key), (old, old));
        let to = WIRE.find(" ^ 1").unwrap() + 4;
        assert_eq!(
            r.to_orig(r.text.find("let w").unwrap()),
            (WIRE.find("wire").unwrap(), to)
        );
    }

    #[test]
    fn let_becomes_wire() {
        let r = apply(LET, let_to_wire(LET));
        assert_eq!(r.text, WIRE);
    }

    #[test]
    fn not_sites() {
        for src in [
            // No annotation, no type, a block let, an instance.
            "module M {\n    wire w : u8\n    w = a\n    let v : u8 = a\n}\n",
            "module M {\n    let v = a\n    let c = Child { x: a }\n}\n",
            "module M {\n    in clk : clock\n    comb {\n        let v : u8 @A = a\n    }\n}\n",
            // A wire driven from comb (#291), by parts, or twice.
            "module M {\n    wire w : u8 @A\n    comb { w = a }\n}\n",
            "module M {\n    wire w : u8 @A\n    w[0] = a\n}\n",
            "module M {\n    wire w : u8 @A\n    w = a\n    comb { w = b }\n}\n",
            // A wire read before its assignment, a declaration and its
            // driver apart.
            "module M {\n    wire w : u8 @A\n    o = w\n    w = a\n}\n",
            "module M {\n    wire w : u8 @A\n    let v = a\n    w = v\n}\n",
            // An attribute, not a domain.
            "module M {\n    wire w : u8 @max_fanout(4)\n    w = a\n}\n",
        ] {
            assert!(wire_to_let(src).is_empty(), "{src}");
            assert!(let_to_wire(src).is_empty(), "{src}");
        }
    }

    #[test]
    fn multi_line_value() {
        let src = "module M {\n    let w : u8 @A = if c {\n        a\n    } else {\n        b\n    }\n    o = w\n}\n";
        let r = apply(src, let_to_wire(src));
        assert_eq!(
            r.text,
            "module M {\n    wire w : u8 @A\n    w = if c {\n        a\n    } else {\n        b\n    }\n    o = w\n}\n"
        );
        let back = apply(&r.text, wire_to_let(&r.text)).text;
        assert_eq!(back, src);
    }

    /// The text of the value that `expr_end` finds after `= ` in `src`,
    /// followed by another statement.
    fn value(src: &str) -> &str {
        let toks = lex::lex(src);
        let eq = toks.iter().position(|x| lex::text(src, x) == "=").unwrap();
        let end = expr_end(src, &toks, eq + 1);
        &src[toks[eq + 1].start..toks[end - 1].end]
    }

    /// The whole value `e` is found, whatever statement follows it.
    #[track_caller]
    fn whole(e: &str) {
        for next in [
            "\n    o = w\n}",
            "\n    let v : u8 = 1\n}",
            ";\n    o = w\n}",
            "\n}",
            " }",
            "",
        ] {
            let src = format!("w = {e}{next}");
            assert_eq!(value(&src), e, "{src}");
        }
    }

    #[test]
    fn expr_end_of_one_line() {
        for e in [
            "a",
            "a + b * 2",
            "!a && -b < ~c",
            "a -> b || c",
            "f(a, b)[3:0].x",
            "if c { a } else { b }",
            "match s { 0 => a, _ => b }",
            "S { x: a, y }",
            "pkg::E::B",
            "[0; 4]",
            "true",
            "stage(X).y",
            "delay<2>(a)",
            "todo!(\"later\")",
            "todo!",
        ] {
            whole(e);
        }
    }

    /// #685: `else` at the start of a line belongs to the `if` before it.
    #[test]
    fn expr_end_of_an_if_over_several_lines() {
        whole("if c { a }\n    else { b }");
        whole("if c {\n        a\n    }\n    else {\n        b\n    }");
        whole("if c { a }\n    else if d { b }\n    else if e { f }\n    else { 0 }");
        whole("if c { a }\n    // why\n    else\n    if d\n    { b } else\n    { 0 }");
        whole("if c { if d { a }\n  else { b } }\n    else { (if e { a }\n  else { b }) }");
        // The `else` of an outer `if` statement is not the value's.
        assert_eq!(value("w = a\n    else { b }\n"), "a");
        assert_eq!(
            value("w = if c { a } else { b }\n    else { d }\n"),
            "if c { a } else { b }"
        );
    }

    #[test]
    fn expr_end_of_nested_brackets() {
        whole("f(\n    a,\n    (b\n        + [c, d][0])\n)");
        whole("match s {\n        0 => a\n        1 => b\n            + c,\n        _ => { d }\n    }");
        whole("S {\n        x: (a),\n        y,\n    }");
    }

    /// A line break is white space (grammar-full.ebnf §16): an operator or
    /// a postfix at the start of a line continues the expression, and an
    /// operator at the end of a line waits for its operand.
    #[test]
    fn expr_end_where_a_line_continues_the_value() {
        for op in BINARY {
            whole(&format!("a\n    {op} b"));
            whole(&format!("a {op}\n    b"));
        }
        whole("a && b\n    && (c\n        || d)\n    || !\n    e");
        whole("if c { a } else { b }\n    + 1");
        whole("match s { 0 => a, _ => b }\n    & m");
        whole("a\n    as u16");
        whole("a as\n    u16");
        whole("f\n    (a)\n    [0]\n    .x");
        whole("match\n    s\n    { 0 => a, _ => b }");
        whole("pkg\n    ::E\n    ::B");
    }

    /// The `>` that closes the arguments of a cast's type is not an
    /// operator waiting for its operand.
    #[test]
    fn expr_end_after_the_type_of_a_cast() {
        whole("a as bits<8>");
        whole("a as uint<(1 << N)>");
        whole("a as pkg::Pair<uint<8>, [u8; 2]>");
        whole("a as Box<Box<uint<8>>>");
        whole("a as [uint<8>; 4]");
        whole("a as uint<8>\n    + 1");
        whole("a as uint<8> > b");
    }

    /// Text that is no expression: the end is where the expression stops,
    /// and a statement is never taken for an operand.
    #[test]
    fn expr_end_of_broken_values() {
        assert_eq!(value("w = a +\n    let v = 1\n"), "a +");
        assert_eq!(value("w = if c { a }\n    o = w\n"), "if c { a }");
        assert_eq!(value("w = a b\n"), "a");
        assert_eq!(value("w = a as uint<8\n}\n"), "a as uint<8");
        assert_eq!(value("w = f(a\n"), "f(a");
        for src in ["w = ", "w = }", "w = + a", "w =\n    let v = 1\n"] {
            let toks = lex::lex(src);
            assert_eq!(expr_end(src, &toks, 2), 2, "{src}");
        }
    }

    /// #685 in the two rewrites of this file.
    #[test]
    fn a_value_that_continues_on_the_next_lines() {
        let l = "module M {\n    let w : u8 @A = if c { a }\n                    else if d { b }\n                    else { 0 }\n                  ^ m\n    o = w\n}\n";
        let w = "module M {\n    wire w : u8 @A\n    w = if c { a }\n                    else if d { b }\n                    else { 0 }\n                  ^ m\n    o = w\n}\n";
        // The value is the last part of both forms, so a cut would not show
        // in the text: it shows in the range the rewrite's own text maps to.
        let r = apply(l, let_to_wire(l));
        assert_eq!(r.text, w);
        let end = |src: &str| src.find("^ m").unwrap() + 3;
        assert_eq!(
            r.to_orig(r.text.find("wire").unwrap()),
            (l.find("let").unwrap(), end(l))
        );
        let r = apply(w, wire_to_let(w));
        assert_eq!(r.text, l);
        assert_eq!(
            r.to_orig(r.text.find("let").unwrap()),
            (w.find("wire").unwrap(), end(w))
        );
    }
}
