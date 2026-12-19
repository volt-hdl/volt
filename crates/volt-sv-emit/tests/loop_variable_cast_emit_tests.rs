//! Blok içi `for`'da döngü değişkeninin `as`'ı (#652): üretici tanı vermez.
//!
//! Döngü değişkeni her yinelemede soneksiz bir literaldir (const-eval.md
//! §8); soneksiz literalin `as`'ı hedef genişlikte bir literaldir
//! (type-inference.md §3.6). Üretici blok içi `for`'da `(i as u8) < 3` için
//! "cannot determine the width of the cast source" ve döngü değişkeninin
//! E2005'ini veriyordu. Değerler Verilator'da
//! `crates/volt-driver/tests/loop_variable_cast_tests.rs`'te okunur; burada
//! yalnız tanının yokluğu ve bağlamı genişlik vermeyen işlenenin E2005'inin
//! (#635) sürdüğü denetlenir.

mod typed;

use crate::typed::emit;
use volt_span::FileId;

fn emitted(src: &str) -> crate::typed::EmitResult {
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    emit(&parsed.ast, "test.volt")
}

fn comb(ty: &str, stmt: &str) -> String {
    format!("module M {{\n    out y : [{ty}; 8]\n    comb {{\n        for i in 0..8 {{ {stmt} }}\n    }}\n}}\n")
}

fn on(ty: &str, stmt: &str) -> String {
    format!(
        "module M {{\n    in  clk : clock\n    out y : [{ty}; 8]\n    reg r : [{ty}; 8] = [0 as {ty}; 8]\n    on clk {{\n        for i in 0..8 {{ {} }}\n    }}\n    y = r\n}}\n",
        stmt.replace("y[", "r[").replacen(" = ", " <= ", 1)
    )
}

#[test]
fn a_cast_of_the_loop_variable_in_a_block_gets_no_diagnostic() {
    for (ty, stmt) in [
        ("u8", "y[i] = (i as u8) + 1"),
        ("i8", "y[i] = (i as i8) - 4"),
        ("bits<3>", "y[i] = i as bits<3>"),
        ("u8", "y[i] = (-(i as i8)) as u8"),
        ("u4", "y[i] = (i + 8) as u4"),
        // Sığmayan değer hedefin alt bitleridir; uyarıyı tip denetimi verir.
        ("u4", "y[i] = (i + 12) as u4"),
    ] {
        for src in [comb(ty, stmt), on(ty, stmt)] {
            let out = emitted(&src);
            assert!(out.diagnostics.is_empty(), "{src}\n{:#?}", out.diagnostics);
            assert!(out.sv.contains("module M"), "{src}\n{}", out.sv);
        }
    }
    let lt = "module M {\n    out y : bits<8>\n    comb {\n        y = 0 as bits<8>\n        for i in 0..8 {\n            if (i as u8) < 3 { y[i] = true }\n        }\n    }\n}\n";
    let out = emitted(lt);
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
}

#[test]
fn a_loop_variable_operand_without_a_cast_keeps_its_e2005() {
    let out = emitted(&comb(
        "u8",
        "y[i] = (i + 1) as u8 + (if i < 3 { 1 } else { 0 })",
    ));
    let messages: Vec<String> = out
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.as_str(), d.message))
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m == "E2005 cannot determine the width of the loop variable 'i'"),
        "{messages:#?}"
    );
    assert!(
        !messages
            .iter()
            .any(|m| m == "E2005 cannot determine the width of the cast source"),
        "{messages:#?}"
    );
}

#[test]
fn a_cast_of_an_expression_with_a_signal_is_not_a_loop_literal() {
    // `i + x` taşıyan ağaç literal değildir: kaynağın genişliği `x`'ten
    // gelir (u4 ile soneksiz literalin toplamı u4), tanı yok.
    let src = "module M {\n    in  x : u4\n    out y : [u8; 8]\n    comb {\n        for i in 0..8 { y[i] = (i + x) as u8 }\n    }\n}\n";
    let out = emitted(src);
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
}
