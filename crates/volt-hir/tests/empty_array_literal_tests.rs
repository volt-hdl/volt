//! Boş dizi literali `[]` (#765): eleman tipini belirleyecek bir elemanı
//! yoktur; literalin yerinde tek bir E2005.

use volt_diagnostics::{set_lang, Diagnostic, Lang, NoteKind};
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

fn errors(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "kaynak ayrışmalı: {:?}\n{src}",
        parsed.error_codes()
    );
    analyze(&parsed.ast)
        .diagnostics
        .into_iter()
        .filter(|d| !d.code.is_warning())
        .collect()
}

fn module(out: &str, body: &str) -> String {
    format!("module M {{\n    in  a : u8\n    out o : {out}\n\n    {body}\n}}\n")
}

/// Hataların kodu ve gösterdiği kaynak metni.
fn marked(src: &str) -> Vec<(String, String)> {
    errors(src)
        .iter()
        .map(|d| {
            let s = d.primary_span().expect("etiket").span;
            let at = &src[s.start as usize..s.end as usize];
            (d.code.as_str().to_string(), at.to_string())
        })
        .collect()
}

fn one_e2005() -> Vec<(String, String)> {
    vec![("E2005".to_string(), "[]".to_string())]
}

/// Issue'nun altı biçimi: (çıkış tipi, atama, yardımın uygulanmış hâli).
const FORMS: [(&str, &str, &str); 6] = [
    ("u8", "o = []", "o = 0"),
    ("u8", "o = [] + 1", "o = 0 + 1"),
    ("u8", "o = [][0]", "o = 0"),
    ("u8", "o = a + [][0 +: 8]", "o = a + 0"),
    ("u8", "o = [][true -: true]", "o = 0"),
    ("bool", "o = a == []", "o = a == 0"),
];

#[test]
fn every_form_of_the_issue_is_one_e2005_at_the_literal() {
    for (out, form, _) in FORMS {
        assert_eq!(marked(&module(out, form)), one_e2005(), "{form}");
    }
}

/// Beklenen tipin itildiği ve itilmediği öteki yerler.
#[test]
fn an_empty_array_literal_is_one_error_wherever_it_stands() {
    for (out, body) in [
        ("u8", "o = -[]"),
        ("u8", "o = [] as u8"),
        ("u8", "o = if a == 0 { [] } else { a }"),
        ("u8", "o = match a { 0 => [], _ => a }"),
        ("bool", "o = ![]"),
        ("u8", "let x = []\n    o = a"),
        ("u8", "let x : u8 = []\n    o = x"),
    ] {
        assert_eq!(marked(&module(out, body)), one_e2005(), "{body}");
    }
    let constant = format!("const K : u8 = []\n{}", module("u8", "o = a"));
    assert_eq!(marked(&constant), one_e2005());
}

#[test]
fn each_empty_literal_gets_its_own_error() {
    let two = [one_e2005(), one_e2005()].concat();
    assert_eq!(marked(&module("bool", "o = [] == []")), two);
}

/// Blok içi `for`'un gövdesi yineleme başına denetlenir; literal bir kez
/// yazılmıştır.
#[test]
fn a_literal_in_a_loop_body_is_reported_once() {
    let src = module(
        "[u8; 2]",
        "comb {\n        for i in 0..2 { o[i] = [] }\n    }\n    let _b = a",
    );
    assert_eq!(marked(&src), one_e2005());
}

/// Ne oldu, neden, ne yapabilirsin (ADR-0125).
#[test]
fn the_error_says_what_why_and_what_to_write() {
    set_lang(Lang::En);
    let d = errors(&module("u8", "o = []")).remove(0);
    assert_eq!(
        d.message,
        "cannot determine the element type of an empty array literal"
    );
    assert_eq!(
        d.primary_span().expect("etiket").label,
        "no element to take a type from"
    );
    assert_eq!(d.notes.len(), 1);
    assert_eq!(d.notes[0].kind, NoteKind::Reason);
    assert_eq!(
        d.notes[0].text,
        "an array literal takes its element type from its elements; without one it has no width in hardware"
    );
    assert_eq!(
        d.help.as_deref(),
        Some("write the value itself instead of '[]' (and of a selection from it, such as '[][0]'), for example 0 for a number or false for a bool")
    );
}

/// Yardımın söylediği yazım derlenir (ADR-0125 §4).
#[test]
fn the_help_applied_removes_the_error() {
    for (out, form, fixed) in FORMS {
        assert!(errors(&module(out, fixed)).is_empty(), "{form} → {fixed}");
    }
    assert!(errors(&module("bool", "o = false")).is_empty());
}

/// Tipi yazılmış bir dizi hedefinde literalin tipi bellidir: uzunluk
/// uyuşmazlığı E2003 kalır (0.1.24'teki gibi).
#[test]
fn an_array_target_keeps_its_length_mismatch() {
    let codes: Vec<_> = marked(&module("[u8; 4]", "o = []"));
    assert_eq!(codes, [("E2003".to_string(), "[]".to_string())]);
}
