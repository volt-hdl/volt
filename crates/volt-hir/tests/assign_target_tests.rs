//! Atama bir sinyali sürer: wire, register, çıkış portu
//! (type-inference.md §11). Sabit, tip, modül, fonksiyon, saat alanı,
//! yerleşik fonksiyon, generic parametre ve döngü değişkeni sinyal değildir;
//! hedefte adın yerinde tek bir E2003 alır (#781).

use volt_syntax::{parse, FileId};

const DEFS: &str = "const K : u8 = 3\nenum E { A, B }\nstruct S {\n    x : u8\n}\ntype T = u8\n\
    module C {\n    in  a : u8\n    out b : u8\n    b = a\n}\n\
    extern module X {\n    in  d : u8\n    out q : u8\n}\n\
    domain D {\n    clock = posedge\n    reset = sync active_high\n}\n\
    fn f(x : u8) -> u8 {\n    x\n}\n";

/// Ad ve iletide geçen türü.
const KINDS: [(&str, &str); 10] = [
    ("K", "a constant"),
    ("E", "an enum"),
    ("S", "a struct"),
    ("T", "a type"),
    ("C", "a module"),
    ("X", "an extern module"),
    ("f", "a function"),
    ("D", "a clock domain"),
    ("clog2", "a built-in function"),
    ("sync", "a built-in function"),
];

/// Hedefin `@` olduğu atamalar.
const FORMS: [&str; 13] = [
    "    @ = a",
    "    @ = 5",
    "    @ = 300",
    "    @ = c",
    "    @[0] = c",
    "    @[3:0] = a[3:0]",
    "    @[a] = c",
    "    @.x = a",
    "    comb {\n        @ = a\n    }",
    "    comb {\n        if c {\n            @ = a\n        }\n    }",
    "    comb {\n        for i in 0..2 {\n            @[i] = c\n        }\n    }",
    "    for i in 0..2 {\n        @[i] = c\n    }",
    "    comb {\n        match a {\n            _ => {}\n            1 => { @ = a }\n        }\n    }",
];

fn design(body: &str) -> String {
    format!("{DEFS}module M {{\n    in  a : u8\n    in  c : bool\n    out z : u8\n    z = a\n{body}\n}}\n")
}

/// Hataların kodu, birincil konumundaki metin, iletisi ve yardımı.
fn errors(src: &str) -> Vec<(String, String, String, String)> {
    let parsed = parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    volt_hir::analyze(&parsed.ast)
        .diagnostics
        .iter()
        .filter(|d| !d.code.is_warning())
        .map(|d| {
            let span = d.primary_span().expect("birincil konum").span;
            (
                d.code.as_str().to_string(),
                src[span.start as usize..span.end as usize].to_string(),
                d.message.clone(),
                d.help.clone().unwrap_or_default(),
            )
        })
        .collect()
}

#[test]
fn a_target_that_is_no_signal_is_one_error_at_its_name() {
    let mut wrong = Vec::new();
    for (name, what) in KINDS {
        for form in FORMS {
            let found = errors(&design(&form.replace('@', name)));
            let ok = match found.as_slice() {
                // Açılmış `for` aynı tanıyı her yinelemede verir; sürücü katlar.
                [(code, at, message, _), rest @ ..] => {
                    code == "E2003"
                        && at == name
                        && *message == format!("'{name}' is {what}, not a signal")
                        && rest.iter().all(|r| *r == found[0])
                        && (rest.is_empty() || form.contains("for i"))
                }
                [] => false,
            };
            if !ok {
                wrong.push((name, form, found));
            }
        }
    }
    assert!(wrong.is_empty(), "{} yanlış: {wrong:#?}", wrong.len());
}

#[test]
fn a_generic_parameter_and_a_loop_variable_are_no_signals() {
    let generic =
        "module G<const N : u8> {\n    in  a : u8\n    out b : u8\n    b = a\n    N = a\n}\n\
        module M {\n    in  a : u8\n    out y : u8\n    let g = G<4> { a: a }\n    y = g.b\n}\n";
    let looped = design("    comb {\n        for i in 0..1 {\n            i = 3\n        }\n    }");
    for (src, name, what) in [
        (generic, "N", "a generic parameter"),
        (looped.as_str(), "i", "a loop variable"),
    ] {
        let found = errors(src);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "E2003");
        assert_eq!(found[0].1, name);
        assert_eq!(found[0].2, format!("'{name}' is {what}, not a signal"));
    }
}

/// Sağ tarafın ve indeksin kendi hatası kendi tanısını korur.
#[test]
fn an_error_in_the_value_or_the_index_is_still_reported() {
    for body in ["    K = a + c", "    K[a + c] = c"] {
        let found = errors(&design(body));
        assert_eq!(found.len(), 2, "{body}: {found:?}");
        assert!(found.iter().any(|f| f.1 == "K"), "{found:?}");
    }
}

#[test]
fn the_help_says_what_to_write() {
    for (name, help) in [
        ("K", "assign to a wire, a register or an output port; the value of 'K' is the one in its declaration"),
        ("E", "assign to a wire, a register or an output port"),
        ("C", "to drive an input of an instance, bind it where the instance is made: 'let u = C { a: ... }'"),
        ("X", "to drive an input of an instance, bind it where the instance is made: 'let u = X { d: ... }'"),
    ] {
        let found = errors(&design(&format!("    {name} = a")));
        assert_eq!(found[0].3, help, "{name}");
    }
}

/// Yardım modülün bir girişini gösterir: önce gelen çıkışı ya da
/// kaynakta düz adı yazılmayan bundle alanını değil. Böyle bir giriş yoksa
/// atanabilecek sinyalleri söyler.
#[test]
fn the_module_help_shows_an_input_the_source_can_name() {
    let general = "assign to a wire, a register or an output port";
    let bind = "to drive an input of an instance, bind it where the instance is made: 'let u = P { a: ... }'";
    for (ports, help) in [
        ("    out b : u8\n    in  a : u8\n", bind),
        ("    in  g : G\n    out b : u8\n    in  a : u8\n", bind),
        ("    in  g : G\n    out b : u8\n", general),
        ("    out b : u8\n", general),
    ] {
        let src = format!(
            "struct port G {{\n    out x : u8\n}}\nmodule P {{\n{ports}    b = 1\n}}\n\
             module M {{\n    in  a : u8\n    out z : u8\n    z = a\n    P = a\n}}\n"
        );
        let found = errors(&src);
        assert_eq!(found.len(), 1, "{ports}: {found:?}");
        assert_eq!(found[0].3, help, "{ports}");
    }
}

/// Tipi de geçersiz olan sabit (#780) iki ayrı hatadır: tip bildirimde,
/// atama hedefte; biri ötekini saklamaz.
#[test]
fn a_constant_of_an_invalid_type_keeps_both_errors() {
    let src =
        "const K : u0 = 5\nmodule M {\n    in  a : u8\n    out z : u8\n    z = a\n    K = a\n}\n";
    let found: Vec<(String, String)> = errors(src).into_iter().map(|e| (e.0, e.1)).collect();
    let want = [("E2025", "u0"), ("E2003", "K")].map(|(c, at)| (c.to_string(), at.to_string()));
    assert_eq!(found, want);
}

/// Sinyaller ve kendi kodu olan hedefler değişmez.
#[test]
fn signals_and_targets_with_their_own_code_are_unchanged() {
    assert_eq!(
        errors(&design(
            "    wire w : u8\n    w = a\n    comb {\n        let k = w\n    }"
        )),
        []
    );
    for (body, code) in [
        ("    a = 3", "E4001"),
        ("    let k = a\n    k = a", "E4001"),
        ("    let u = C { a: a }\n    u.a = a", "E4011"),
        ("    nope = a", "E1001"),
    ] {
        let found = errors(&design(body));
        assert_eq!(found.len(), 1, "{body}: {found:?}");
        assert_eq!(found[0].0, code, "{body}");
    }
}
