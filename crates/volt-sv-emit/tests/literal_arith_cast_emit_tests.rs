//! Literal aritmetiğinin `as`'ı (#658): üretici tanı vermez.
//!
//! `as`'ın kaynağı literal aritmetiği olabilir (type-inference.md §3.6):
//! değeri tam hesaplanır ve tek bir soneksiz literal gibi hedef genişlikte
//! yazılır, `7 as u8` gibi. Üretici `(3 + 4) as u8` için "cannot determine
//! the width of the cast source" ve literalin E2005'ini veriyordu. Değerler
//! Verilator'da `crates/volt-driver/tests/literal_arith_cast_tests.rs`'te
//! okunur; burada yalnız tanının yokluğu ve genişliği gerçekten bilinmeyen
//! kaynağın E2005'inin sürdüğü denetlenir.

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
fn a_cast_of_literal_arithmetic_gets_no_diagnostic() {
    for stmt in [
        "y = (3 + 4) as u8",
        "y = ((2 * 3) - 1) as u8",
        "y = (0 - 3) as i8 as u8",
        "y = (7 / 2) as u8",
        "y = (9 % 4) as u8",
        "y = (-(3 + 4)) as i8 as u8",
        "y = (3 + 4) as u8 + x",
        // Sığmayan değer hedefin alt bitleridir; uyarıyı tip denetimi verir.
        "y = (300 + 1) as u8",
        "y = (0 - 1) as u8",
    ] {
        let module = format!("module M {{\n    in  x : u8\n    out y : u8\n    {stmt}\n}}\n");
        let comb = format!(
            "module M {{\n    in  x : u8\n    out y : u8\n    comb {{\n        {stmt}\n    }}\n}}\n"
        );
        for src in [module, comb] {
            let out = emitted(&src);
            assert!(out.diagnostics.is_empty(), "{src}\n{:#?}", messages(&out));
            assert!(out.sv.contains("module M"), "{src}\n{}", out.sv);
        }
    }
}

#[test]
fn a_cast_of_an_enum_variant_without_a_width_keeps_its_e2005() {
    let src = "enum P { A(u8), B }\nmodule M {\n    out y : u8\n    y = P::B as u8\n}\n";
    let out = emitted(src);
    assert_eq!(
        messages(&out),
        vec!["E2005 cannot determine the width of the cast source".to_string()]
    );
}
