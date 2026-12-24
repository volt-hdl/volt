//! Kendi değerini okuyan enum varyantı (#766): döngü E2020'dir, sabit
//! döngüsündeki gibi (const-eval.md §5); derleyicinin yığını taşmaz.

use volt_diagnostics::{set_lang, Diagnostic, Lang, NoteKind};
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

const MODULE: &str = "\nmodule M {\n    in  a : u8\n    out y : u8\n\n    y = a\n}\n";

fn errors(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "kaynak ayrışmalı: {:?}",
        parsed.error_codes()
    );
    analyze(&parsed.ast)
        .diagnostics
        .into_iter()
        .filter(|d| !d.code.is_warning())
        .collect()
}

/// Tek bir E2020 beklenir; etiketi, notu ve gösterdiği kaynak.
fn cycle(decls: &str) -> (String, String, String) {
    let src = format!("{decls}{MODULE}");
    let errors = errors(&src);
    let codes: Vec<_> = errors.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["E2020"], "{decls}");
    let label = errors[0].primary_span().expect("etiket");
    let at = &src[label.span.start as usize..label.span.end as usize];
    let note = errors[0]
        .notes
        .iter()
        .find(|n| n.kind == NoteKind::Note)
        .expect("döngü notu");
    (at.to_string(), label.label.clone(), note.text.clone())
}

fn expected(at: &str, first: &str, path: &str) -> (String, String, String) {
    (
        at.to_string(),
        format!("while evaluating '{first}'"),
        format!("cycle: {path}"),
    )
}

#[test]
fn a_variant_that_reads_itself_is_e2020() {
    set_lang(Lang::En);
    assert_eq!(
        cycle("enum E { A = E::A }"),
        expected("A", "E::A", "E::A → E::A")
    );
    // Dönüşüm ve aritmetik içinden de aynı döngüdür.
    assert_eq!(
        cycle("enum E { A = E::A as u8 + 1 }"),
        expected("A", "E::A", "E::A → E::A")
    );
}

#[test]
fn a_cycle_of_two_or_three_variants_is_one_e2020() {
    set_lang(Lang::En);
    assert_eq!(
        cycle("enum E { A = E::B, B = E::A }"),
        expected("B", "E::B", "E::B → E::A → E::B")
    );
    assert_eq!(
        cycle("enum E { A = E::B, B = E::C, C = E::A }"),
        expected("B", "E::B", "E::B → E::C → E::A → E::B")
    );
}

/// Döngüye dışarıdan bağlanan varyant kendi tanısını almaz: değeri yok,
/// nedeni döngü.
#[test]
fn a_variant_that_reads_a_cycle_adds_no_second_error() {
    set_lang(Lang::En);
    assert_eq!(
        cycle("enum E { A = E::B, B = E::B }"),
        expected("B", "E::B", "E::B → E::B")
    );
    // Bağlantı sabitler üzerinden de geçebilir.
    assert_eq!(
        cycle("const J : u8 = E::B as u8\nconst K : u8 = J\nenum E { A = K, B = E::B }"),
        expected("B", "E::B", "E::B → E::B")
    );
}

#[test]
fn a_cycle_between_two_enums_names_both() {
    set_lang(Lang::En);
    assert_eq!(
        cycle("enum E { A = F::A }\nenum F { A = E::A }"),
        expected("A", "F::A", "F::A → E::A → F::A")
    );
}

/// 0.1.24 bu döngüyü `K → K` diye yazıyor ve varyanta ayrıca E2021
/// ("not a compile-time constant") veriyordu.
#[test]
fn a_cycle_through_a_constant_names_the_variant() {
    set_lang(Lang::En);
    for decls in [
        "const K : u8 = E::A as u8\nenum E { A = K }",
        "enum E { A = K }\nconst K : u8 = E::A as u8",
    ] {
        assert_eq!(cycle(decls), expected("K", "K", "K → E::A → K"), "{decls}");
    }
}

/// Payload'lı enum'un değerleri denetlenmez (ADR-0074 Karar 1); döngüsünü
/// okuyan sabit onu bulur.
#[test]
fn a_payload_enum_cycle_read_by_a_constant_is_e2020() {
    set_lang(Lang::En);
    let src = format!("enum E {{ A = E::A, B(u8) }}\nconst K : u8 = E::A as u8{MODULE}");
    let codes: Vec<_> = errors(&src).iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["E2020"]);
}

/// Aynı varyantı iki kez okumak döngü değildir.
#[test]
fn reading_a_variant_twice_is_not_a_cycle() {
    let src =
        format!("enum E {{ A = 1, B = 2 }}\nconst K : [u8; 2] = [E::A as u8, E::A as u8]{MODULE}");
    assert!(errors(&src).is_empty());
}

/// Döngüsüz derin zincirin sonucu değişmez: her halka bir varyant adıdır,
/// tamsayı değildir (E2021, 0.1.24'teki gibi); E2020 ve yığın taşması yok.
#[test]
fn a_deep_chain_without_a_cycle_keeps_its_result() {
    let mut variants: Vec<String> = (1..=1000)
        .rev()
        .map(|i| format!("V{i} = E::V{}", i - 1))
        .collect();
    variants.push("V0 = 7".into());
    let src = format!("enum E {{ {} }}{MODULE}", variants.join(", "));
    let codes: Vec<_> =
        volt_syntax::with_compiler_stack(|| errors(&src).iter().map(|d| d.code.as_str()).collect());
    assert_eq!(codes, vec!["E2021"; 1000]);
}
