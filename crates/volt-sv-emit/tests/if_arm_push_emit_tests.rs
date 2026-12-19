//! `if` ifadesinin kolu hedefe itilir (#667, ADR-0177 Karar 1): üretici
//! kolun her konumunu tanısız yazar.
//!
//! Değerler Verilator'da `crates/volt-driver/tests/if_arm_push_tests.rs`'te
//! ve `tests/real_bugs/667_if_arm_push.volt`'te okunur (elle hesaplanan
//! değerlerle); ADR-0177 kolun SV biçimini tanımlamaz, burada SV metni
//! sınanmaz.

mod typed;

use crate::typed::emit;
use volt_span::FileId;

fn emitted(src: &str) -> crate::typed::EmitResult {
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    emit(&parsed.ast, "test.volt")
}

fn messages(out: &crate::typed::EmitResult) -> Vec<String> {
    out.diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.as_str(), d.message))
        .collect()
}

#[test]
fn an_if_arm_gets_no_diagnostic_in_every_position() {
    for value in [
        "if sel { a - b } else { 0 }",
        "if sel { a - 1 } else { 0 }",
        "if sel { if s2 { a - b } else { 0 } } else { 0 }",
        "if !sel { 0 } else if s2 { a - b } else { 1 }",
        "if sel { match s2 { true => a - b, _ => 0 } } else { 0 }",
        "match s2 { true => if sel { a - b } else { 0 }, _ => 0 }",
        "if sel { a - b } else { e }",
        "if sel { a << 4 } else { 0 }",
        "if sel { ~a } else { 0 }",
    ] {
        for stmt in [
            format!("y = {value}"),
            format!("let q : u12 = {value}\n    y = q"),
            format!("comb {{\n        y = {value}\n    }}"),
            format!("comb {{\n        let q : u12 = {value}\n        y = q\n    }}"),
        ] {
            let src = format!(
                "module M {{\n    in  a : u8\n    in  b : u8\n    in  e : u4\n    \
                 in  sel : bool\n    in  s2 : bool\n    out y : u12\n    {stmt}\n}}\n"
            );
            let out = emitted(&src);
            assert!(out.diagnostics.is_empty(), "{src}\n{:#?}", messages(&out));
            assert!(out.sv.contains("module M"), "{src}\n{}", out.sv);
        }
    }
}
