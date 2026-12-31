//! W2015, `/` ya da `%`'nin öteki işleneni literalken (#787, ADR-0196):
//! bölmenin genişliği literalden değil bağlamdan gelir (type-inference.md
//! §3.3, §4). Aritmetik işlenenin doğal genişliği ondan genişse uyarı.

use volt_syntax::{parse, FileId};

/// W2015'lerin (işlenen, bölmenin genişliği, doğal genişlik) listesi.
fn cuts(body: &str) -> Vec<(String, u32, u32)> {
    let src = format!(
        "const A : u8 = 200\nconst H : u8 = (A + A) / 4\nfn half(p : u8, q : u8) -> u8 {{\n    p\n}}\n\
         module M {{\n    in  a : u8\n    in  b : u8\n    in  c : u8\n    in  w : u16\n    in  x : i8\n    in  z : i8\n    in  s : bool\n{body}\n}}\n"
    );
    let parsed = parse(FileId(0), &src);
    assert!(
        parsed.diagnostics.is_empty(),
        "{src}\n{:?}",
        parsed.error_codes()
    );
    let result = volt_hir::analyze(&parsed.ast);
    let errors: Vec<_> = result
        .diagnostics
        .iter()
        .filter(|d| !d.code.is_warning())
        .collect();
    assert!(errors.is_empty(), "{body}: {errors:?}");
    result
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "W2015")
        .map(|d| {
            let span = d.primary_span().expect("birincil konum").span;
            let message = d.message.to_string();
            let numbers: Vec<u32> = message
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|n| n.parse().ok())
                .collect();
            (
                src[span.start as usize..span.end as usize].to_string(),
                numbers[0],
                numbers[1],
            )
        })
        .collect()
}

/// `(hedef, ifade, [(işlenen, bölmenin genişliği, doğal genişlik)])`.
type Row = (
    &'static str,
    &'static str,
    &'static [(&'static str, u32, u32)],
);

const ROWS: &[Row] = &[
    // Kök: hedefin genişliği.
    ("u8", "(a + b) / 2", &[("a + b", 8, 9)]),
    ("u8", "(a + b) % 3", &[("a + b", 8, 9)]),
    ("u8", "200 / (a + b)", &[("a + b", 8, 9)]),
    ("u9", "a * b / 3", &[("a * b", 9, 16)]),
    ("i8", "(x + z) / 3", &[("x + z", 8, 9)]),
    ("u8", "if s { (a + b) / 2 } else { c }", &[("a + b", 8, 9)]),
    ("u8", "half((a + b) / 2, c)", &[("a + b", 8, 9)]),
    // Saran işlemden hedefin genişliği geçer.
    ("u8", "c + (a + b) / 2", &[("a + b", 8, 9)]),
    ("u8", "~((a + b) / 2)", &[("a + b", 8, 9)]),
    (
        "u8",
        "(if s { (a + b) / 2 } else { c }) + c",
        &[("a + b", 8, 9)],
    ),
    (
        "u8",
        "(match c { 0 => (a + b) / 2, _ => c }) + c",
        &[("a + b", 8, 9)],
    ),
    (
        "u8",
        "(a + b) / 2 / 3",
        &[("a + b", 8, 9), ("(a + b) / 2", 8, 9)],
    ),
    // Saran işlem hedeften dar: onun genişliği.
    ("u16", "((a + b) / 2) & c", &[("a + b", 8, 9)]),
    ("u16", "(((a + b) / 2) & c) + w", &[("a + b", 8, 9)]),
    ("u8", "(((a + b) / 2) & c) >> 1", &[("a + b", 8, 9)]),
    ("bool", "(((a + b) / 2) & c) == 1", &[("a + b", 8, 9)]),
    // Literal işlenen yok, iki yan da ortak genişliklerinde (ADR-0200).
    (
        "u8",
        "(a + b) % (b + c)",
        &[("a + b", 8, 9), ("b + c", 8, 9)],
    ),
    (
        "u16",
        "((a + b) / (b + c)) & c",
        &[("a + b", 8, 9), ("b + c", 8, 9)],
    ),
    ("u8", "a * b / (b + c)", &[("a * b", 9, 16)]),
    ("u9", "(a + b) / (b + c)", &[]),
    ("bool", "(a + b) / (b + c) == 1", &[]),
    ("u8", "((a + b) / (b + c)) as u8", &[]),
    ("u8", "a / b", &[]),
    // Kesilmeyen biçimler.
    ("u9", "(a + b) / 2", &[]),
    ("u16", "a * b / 3", &[]),
    ("u9", "(a + b) / 2 + c", &[]),
    ("u8", "a / 3", &[]),
    ("u8", "7 / 2", &[]),
    ("u8", "((a as u16 + b as u16) / 2) as u8", &[]),
    ("u8", "((a + b) as u9 / (2 as u9)) as u8", &[]),
    // Yalnız `/` ve `%`.
    ("u8", "(a + b) + 2", &[]),
    ("u8", "(a + b) * 2", &[]),
    // Kendi genişliğinde okunan bölme: dıştaki hedef onu daraltmaz.
    ("u8", "((a + b) / 2) as u8", &[]),
    ("u8", "((a + b) / 2) >> 1", &[]),
    ("u8", "c >> ((a + b) / 200)", &[]),
    ("bool", "(a + b) / 2 == 1", &[]),
    ("u8", "match (a + b) / 2 { 0 => 1, _ => c }", &[]),
    ("u8", "(match (a + b) / 2 { 0 => a, _ => c }) + c", &[]),
];

#[test]
fn an_operand_wider_than_the_division_by_a_literal_warns() {
    let mut wrong = Vec::new();
    for (ty, expr, expected) in ROWS {
        let found = cuts(&format!("    out y : {ty}\n    y = {expr}"));
        let expected: Vec<_> = expected
            .iter()
            .map(|&(e, w, n)| (e.to_string(), w, n))
            .collect();
        if found != expected {
            wrong.push(format!("{ty} = {expr}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Tipsiz `let`, register ve `match` deyimi bölmeyi doğal genişliğinde
/// okur; içteki dar işlem yine keser. `let` adı esnek değerdir.
#[test]
fn a_statement_reads_the_division_at_its_natural_width() {
    let cut = [("a + b".to_string(), 8, 9)];
    let narrow = "((a + b) / 2) & c";
    for (statement, tail) in [
        ("    out y : u16\n    let v = ", "\n    y = v"),
        (
            "    in  clk : clock\n    in  rst : reset\n    out y : bool\n    y = s\n    comb {\n        match ",
            " {\n            _ => {}\n        }\n    }",
        ),
    ] {
        assert_eq!(cuts(&format!("{statement}(a + b) / 2{tail}")), []);
        assert_eq!(cuts(&format!("{statement}{narrow}{tail}")), cut);
    }
    let named = cuts("    out y : u8\n    let v = a + b\n    y = v / 2");
    assert_eq!(named, [("v".to_string(), 8, 9)]);
}

/// Kesen bölme işlenenin yalnız alt bitlerini okur: içteki `-`'nin
/// W2016'sı geri alınır (ADR-0116), yerini W2015 gösterir.
#[test]
fn the_cut_inside_the_operand_is_reported_once() {
    let src =
        "module M {\n    in  a : u8\n    in  b : u8\n    out y : u8\n    y = (a * b - a) / 3\n}\n";
    let codes: Vec<_> = volt_hir::analyze(&parse(FileId(0), src).ast)
        .diagnostics
        .iter()
        .map(|d| d.code.as_str().to_string())
        .filter(|c| c.starts_with("W2"))
        .collect();
    assert_eq!(codes, ["W2015"]);
}
