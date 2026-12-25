//! `u0`, `i0`, `u99999999`: genişliği `1..=65535` dışında kalan tamsayı tip
//! adı `uint<0>` gibi E2025 alır, adın yerinde ve bir kez (#780;
//! grammar-full.ebnf: `uN`/`iN` ailesi u1'den başlar; const-eval.md: 0,
//! negatif ya da çok büyük genişlik E2025).

use volt_diagnostics::Diagnostic;
use volt_syntax::{parse, FileId};

/// `uN`/`iN` ailesinden, genişliği geçersiz adlar. Sonuncusu `u32`'ye
/// sığmaz.
const NAMES: [(&str, &str); 5] = [
    ("u0", "0"),
    ("i0", "0"),
    ("u65536", "65536"),
    ("i99999999", "99999999"),
    ("u99999999999999999999", "99999999999999999999"),
];

/// `@` yerine tip adı yazılan yerler.
const PLACES: [(&str, &str); 18] = [
    ("const", "const L : @ = 0\n"),
    (
        "const pattern",
        "const L : @ = 5\nmodule M {\n    in  s : u2\n    out y : u8\n    y = match s { L => 1, _ => 3 }\n}\n",
    ),
    (
        "loop bound",
        "const L : @ = 2\nmodule M {\n    in  a : u8\n    out y : u8\n    comb {\n        y = 0\n        for i in 0..L {\n            y[i] = a[i]\n        }\n    }\n}\n",
    ),
    (
        "alias",
        "type T = @\nconst L : T = 5\nmodule M {\n    in  s : u2\n    out y : u8\n    y = match s { L => 1, _ => 3 }\n}\n",
    ),
    ("struct field", "struct S { f : @ }\n"),
    ("array element", "struct S { f : [@; 2] }\n"),
    ("port", "module M {\n    in  _a : @\n    out y : u8\n    y = 1\n}\n"),
    ("extern port", "extern module X {\n    in  a : @\n    out b : u8\n}\n"),
    ("wire", "module M {\n    out y : u8\n    wire w : @\n    w = 0\n    y = 1\n}\n"),
    (
        "register",
        "module M {\n    in  clk : clock\n    in  rst : reset\n    out y : u8\n    reg r : @ = 0\n    on clk {\n        r <= 0\n    }\n    y = 1\n}\n",
    ),
    ("let", "module M {\n    out y : u8\n    let w : @ = 0\n    y = 1\n}\n"),
    (
        "block let",
        "module M {\n    out y : u8\n    comb {\n        let w : @ = 0\n        y = 1\n    }\n}\n",
    ),
    (
        "cast",
        "module M {\n    in  a : u8\n    out y : u8\n    y = a as @ as u8\n}\n",
    ),
    ("constant cast", "const K : u8 = 5 as @\n"),
    ("fn parameter", "fn f(x : @) -> u8 {\n    1\n}\n"),
    ("fn result", "fn f(x : u8) -> @ {\n    x\n}\n"),
    (
        "template body",
        "module G<const N : u8> {\n    out b : u8\n    wire w : @\n    w = 0\n    b = 1\n}\n",
    ),
    ("enum base", "enum E : @ { A, B }\n"),
];

fn errors(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    volt_hir::analyze(&parsed.ast)
        .diagnostics
        .into_iter()
        .filter(|d| !d.code.is_warning())
        .collect()
}

/// Kod, birincil konumun metni ve ileti.
fn summary(src: &str) -> Vec<(String, String, String)> {
    errors(src)
        .iter()
        .map(|d| {
            let span = d.primary_span().expect("birincil konum").span;
            (
                d.code.as_str().to_string(),
                src[span.start as usize..span.end as usize].to_string(),
                d.message.clone(),
            )
        })
        .collect()
}

#[test]
fn an_integer_name_of_an_invalid_width_is_one_error_at_the_name() {
    let mut wrong = Vec::new();
    for (place, text) in PLACES {
        for (name, width) in NAMES {
            let found = summary(&text.replace('@', name));
            let expected = [(
                "E2025".to_string(),
                name.to_string(),
                format!("invalid width: {width}"),
            )];
            if found != expected {
                wrong.push((place, name, found));
            }
        }
    }
    assert!(wrong.is_empty(), "{} yanlış: {wrong:#?}", wrong.len());
}

/// Her yazım kendi yerinde bir kez: iki port, iki tanı.
#[test]
fn every_place_that_names_the_type_has_its_own_error() {
    let src = "module M {\n    in  _a : u0\n    in  _b : u0\n    out y : u8\n    y = 1\n}\n";
    let starts: Vec<u32> = errors(src)
        .iter()
        .map(|d| d.primary_span().expect("konum").span.start)
        .collect();
    let at = |n: usize| src.match_indices("u0").nth(n).expect("u0").0 as u32;
    assert_eq!(starts, [at(0), at(1)]);
}

/// Ailenin iki ucu geçerlidir.
#[test]
fn the_ends_of_the_family_are_valid() {
    for name in ["u1", "i1", "u64", "u65", "i65", "u65535", "i65535"] {
        let src = format!(
            "const L : {name} = 0\nstruct S {{ f : {name} }}\nmodule M {{\n    in  a : {name}\n    out y : {name}\n    y = a\n}}\n"
        );
        assert_eq!(summary(&src), [], "{name}");
    }
}

/// İleti, neden ve yardım `uint<0>`'ınkidir.
#[test]
fn the_text_is_the_one_of_the_sized_form() {
    let pairs = [("u0", "uint<0>"), ("u65536", "uint<65536>")];
    for (name, sized) in pairs {
        let of = |ty: &str| {
            let mut found = errors(&format!("const L : {ty} = 0\n"));
            assert_eq!(found.len(), 1, "{ty}: {found:?}");
            let d = found.remove(0);
            (d.message.clone(), d.help.clone(), d.spans[0].label.clone())
        };
        assert_eq!(of(name), of(sized));
    }
}

/// Geçersiz genişlikli enum tabanı bir kez raporlanır (0.1.25 `uint<0>`'da
/// ayrıca "found '<hata>'" diyen bir E2030 veriyordu).
#[test]
fn an_enum_base_of_an_invalid_width_has_one_error() {
    for (base, place) in [("u0", "u0"), ("uint<0>", "0"), ("bits<65536>", "65536")] {
        let src = format!("enum E : {base} {{ A, B }}\n");
        let found = summary(&src);
        assert_eq!(found.len(), 1, "{base}: {found:?}");
        assert_eq!(found[0].0, "E2025", "{base}");
        assert_eq!(found[0].1, place, "{base}");
    }
    let alias = summary("type T = u0\nenum E : T { A, B }\n");
    assert_eq!(alias.len(), 1, "{alias:?}");
    assert_eq!(alias[0].0, "E2025");
}

/// Başka yerdeki bir E2025 taban tipinin kendi hatasını saklamaz.
#[test]
fn an_invalid_width_elsewhere_does_not_hide_the_enum_base_error() {
    let src = "const L : u0 = 0\nenum E : i8 { A, B }\nconst R : u0 = 0\n";
    let mut codes: Vec<String> = summary(src).into_iter().map(|(code, ..)| code).collect();
    codes.sort();
    assert_eq!(codes, ["E2025", "E2025", "E2030"]);
}
