//! Blok içi `for`'da döngü değişkeninin `as`'ı ve W2010 (#652).
//!
//! Blok içi `for`'un gövdesi her yineleme için denetlenir (ADR-0172); döngü
//! değişkeni o yinelemede soneksiz bir literaldir (const-eval.md §8).
//! Soneksiz literalin `as`'ı hedefe sığmıyorsa hedefin alt bitleri kalır ve
//! W2010 verilir (ADR-0115). Modül düzeyi `for` bunu her yineleme için
//! veriyordu (ayrıştırıcı değişkenin yerine literali koyar); blok içi `for`
//! hiç vermiyordu. Beklenen iletiler ve notlar ADR-0115'in ve modül düzeyi
//! açılımın notunun (ADR-0068) biçiminden elle yazıldı.

use volt_diagnostics::NoteKind;
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

/// W2010'ların (ileti, notlar) çiftleri, iletiye göre sıralı; başka tanı
/// olmamalı.
fn cuts(src: &str) -> Vec<(String, Vec<String>)> {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "ayrışmalı: {:?}",
        parsed.error_codes()
    );
    let result = analyze(&parsed.ast);
    assert!(
        result
            .diagnostics
            .iter()
            .all(|d| d.code.as_str() == "W2010"),
        "{src}\n{:?}",
        result.error_codes()
    );
    let mut got: Vec<(String, Vec<String>)> = result
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.message.to_string(),
                d.notes
                    .iter()
                    .filter(|n| n.kind == NoteKind::Note)
                    .map(|n| n.text.to_string())
                    .collect(),
            )
        })
        .collect();
    got.sort();
    got
}

/// `value` u4'e sığmıyor, alt dört biti `kept`; `i` yinelemenin değeri.
fn cut(value: u32, kept: u32, i: u32) -> (String, Vec<String>) {
    (
        format!(
            "the literal {value} does not fit in u4; the cast keeps its low 4 bits (0x{kept:X})"
        ),
        vec![format!("in the unrolled 'for' iteration i = {i}")],
    )
}

fn comb(stmt: &str) -> String {
    format!("module M {{\n    out a : [u4; 4]\n    comb {{\n        {stmt}\n    }}\n}}\n")
}

fn on(stmt: &str) -> String {
    format!(
        "module M {{\n    in  clk : clock\n    out a : [u4; 4]\n    reg r : [u4; 4] = [0 as u4; 4]\n    on clk {{\n        {}\n    }}\n    a = r\n}}\n",
        stmt.replace("a[", "r[").replacen(" = ", " <= ", 1)
    )
}

fn module(stmt: &str) -> String {
    format!("module M {{\n    out a : [u4; 4]\n    {stmt}\n}}\n")
}

#[test]
fn a_cast_of_the_loop_variable_warns_in_each_iteration_whose_value_does_not_fit() {
    let stmt = "for i in 14..18 { a[i - 14] = i as u4 }";
    for src in [comb(stmt), on(stmt), module(stmt)] {
        assert_eq!(cuts(&src), [cut(16, 0x0, 16), cut(17, 0x1, 17)], "{src}");
    }
}

#[test]
fn a_cast_of_literal_arithmetic_on_the_loop_variable_warns_as_well() {
    // i = 4: 16, i = 5: 17.
    let stmt = "for i in 2..6 { a[i - 2] = (i + 12) as u4 }";
    for src in [comb(stmt), on(stmt), module(stmt)] {
        assert_eq!(cuts(&src), [cut(16, 0x0, 4), cut(17, 0x1, 5)], "{src}");
    }
}

#[test]
fn a_cast_whose_value_fits_in_every_iteration_does_not_warn() {
    for stmt in [
        "for i in 0..4 { a[i] = i as u4 }",
        "for i in 0..4 { a[i] = (i + 12) as u4 }",
        "for i in 0..4 { a[i] = (i as u4) + 1 }",
    ] {
        for src in [comb(stmt), on(stmt), module(stmt)] {
            assert_eq!(cuts(&src), [], "{src}");
        }
    }
}

#[test]
fn a_negative_loop_variable_does_not_fit_an_unsigned_target() {
    // -1 as u4 keeps 0xF; 0, 1 and 2 fit.
    let stmt = "for i in -1..3 { a[i + 1] = i as u4 }";
    let want = vec![(
        "the literal -1 does not fit in u4; the cast keeps its low 4 bits (0xF)".to_string(),
        vec!["in the unrolled 'for' iteration i = -1".to_string()],
    )];
    for src in [comb(stmt), on(stmt), module(stmt)] {
        assert_eq!(cuts(&src), want, "{src}");
    }
}
