//! Modül düzeyi `for` açılımının döngü literali yan tablosu
//! (`GenerateInfo::loop_literals`, #635).
//!
//! Açılım döngü değişkeninin yerine yinelemenin değerini soneksiz bir
//! literal olarak koyar (ADR-0056); iki işleneni literale inen aritmetiği
//! katlar (`i + 1` → `1`). Üretici bağlamı genişlik vermeyen literalin
//! E2005'inde değeri değil değişkeni adlandırır; bunun için hangi düğümün
//! döngü değişkeninden geldiğini bu tablodan okur. Beklenen girişler
//! kaynaktan elle yazıldı: her yinelemede değişkenin her kullanımı bir giriş,
//! kullanıcının yazdığı literal giriş değil.

use std::collections::BTreeSet;
use std::sync::Arc;

use volt_ast::{ExprKind, UnOp};
use volt_span::FileId;
use volt_syntax::parser::{parse, ParseResult};

fn p(src: &str) -> ParseResult {
    let r = parse(FileId(0), src);
    assert!(r.diagnostics.is_empty(), "{:?}", r.error_codes());
    r
}

/// Bir giriş: (düğümün kaynak metni, değişkenler, değişkenin kendisi mi,
/// düğümün değeri).
type Entry = (String, Vec<String>, bool, i128);

/// Girişlerin kümesi. Katlanan aritmetiğin işlenenleri ve iç döngünün
/// şablonu arenada sahipsiz kalır, girişleri de; küme her (metin, değer)
/// biçimini bir kez sayar, sahipsiz kopya sonucu değiştirmez.
fn entries(src: &str, r: &ParseResult) -> BTreeSet<Entry> {
    let value = |e| match r.ast.exprs[e].kind {
        ExprKind::IntLit { value, .. } => value as i128,
        ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } => match r.ast.exprs[operand].kind {
            ExprKind::IntLit { value, .. } => -(value as i128),
            ref k => panic!("{k:?}"),
        },
        ref k => panic!("{k:?}"),
    };
    r.ast
        .generate
        .loop_literals
        .iter()
        .map(|(&e, lit)| {
            let span = r.ast.exprs[e].span;
            (
                src[span.start as usize..span.end as usize].to_string(),
                lit.vars.iter().map(|v| v.to_string()).collect(),
                lit.bare,
                value(e),
            )
        })
        .collect()
}

fn set<const N: usize>(items: [(&str, &[&str], bool, i128); N]) -> BTreeSet<Entry> {
    items
        .into_iter()
        .map(|(t, v, b, n)| {
            (
                t.to_string(),
                v.iter().map(|v| v.to_string()).collect(),
                b,
                n,
            )
        })
        .collect()
}

#[test]
fn each_use_of_the_loop_variable_is_recorded_and_a_written_literal_is_not() {
    // `y[i] = i < 3`: the index and the operand, values 0 and 1; `3` is the
    // user's literal and has no entry.
    let src =
        "module M {\n    out y : [bool; 2]\n    for i in 0..2 {\n        y[i] = i < 3\n    }\n}\n";
    let r = p(src);
    assert_eq!(
        entries(src, &r),
        set([("i", &["i"], true, 0), ("i", &["i"], true, 1)])
    );
    // Dört kullanım (iki yineleme × iki yer), her biri bir giriş.
    assert_eq!(r.ast.generate.loop_literals.len(), 4);
}

#[test]
fn folded_arithmetic_on_the_loop_variable_is_recorded_as_an_expression() {
    // `i + 1` iki literale iner ve katlanır: 1, 2. Giriş ifadenin
    // kendisidir, değişkeni değil (`bare: false`).
    let src = "module M {\n    out y : [bool; 2]\n    for i in 0..2 {\n        y[i] = i + 1 < 3\n    }\n}\n";
    let r = p(src);
    assert_eq!(
        entries(src, &r),
        set([
            ("i", &["i"], true, 0),
            ("i", &["i"], true, 1),
            ("i + 1", &["i"], false, 1),
            ("i + 1", &["i"], false, 2),
        ])
    );
}

#[test]
fn a_negative_value_is_recorded_on_its_minus() {
    // `-2` ve `-1` `-` düğümüyle yazılır; giriş o düğümdedir (üretici
    // `-K`'yi tek literal olarak biçimler). `i + 2` katlanmaz (sol işlenen
    // literal değil, `-` düğümü): ağaçta kalır, girişi yoktur.
    let src = "module M {\n    out y : [bool; 2]\n    for i in -2..0 {\n        y[i + 2] = i < 3\n    }\n}\n";
    let r = p(src);
    assert_eq!(
        entries(src, &r),
        set([("i", &["i"], true, -2), ("i", &["i"], true, -1)])
    );
}

#[test]
fn the_outer_loop_variable_keeps_its_entry_through_the_inner_unrolling() {
    // Dış döngünün literali iç döngünün açılımında yeniden klonlanır; giriş
    // klona geçer. `i * 2` dış açılımda, `i * 2 + j` iç açılımda katlanır.
    let src = "module M {\n    out z : [bool; 4]\n    for i in 0..2 {\n        for j in 0..2 {\n            z[i * 2 + j] = i < j\n        }\n    }\n}\n";
    let r = p(src);
    assert_eq!(
        entries(src, &r),
        set([
            ("i", &["i"], true, 0),
            ("i", &["i"], true, 1),
            ("j", &["j"], true, 0),
            ("j", &["j"], true, 1),
            ("i * 2", &["i"], false, 0),
            ("i * 2", &["i"], false, 2),
            ("i * 2 + j", &["i", "j"], false, 0),
            ("i * 2 + j", &["i", "j"], false, 1),
            ("i * 2 + j", &["i", "j"], false, 2),
            ("i * 2 + j", &["i", "j"], false, 3),
        ])
    );
    // İç açılımın klonu: `i < j`'nin dört kopyasında sol işlenen `i`'nin
    // girişini taşır (sahipsiz şablon kopyası değil, kullanılan düğüm).
    let lt_lhs: BTreeSet<(i128, i128)> = r
        .ast
        .exprs
        .iter()
        .filter_map(|e| match e.kind {
            ExprKind::Binary {
                op: volt_ast::BinOp::Lt,
                lhs,
                rhs,
            } => Some((lhs, rhs)),
            _ => None,
        })
        .filter(|(l, r_)| {
            r.ast.generate.loop_literals.contains_key(l)
                && r.ast.generate.loop_literals.contains_key(r_)
        })
        .map(|(l, r_)| {
            let v = |e| match r.ast.exprs[e].kind {
                ExprKind::IntLit { value, .. } => value as i128,
                ref k => panic!("{k:?}"),
            };
            (v(l), v(r_))
        })
        .collect();
    assert_eq!(lt_lhs, BTreeSet::from([(0, 0), (0, 1), (1, 0), (1, 1)]));
}

#[test]
fn a_generic_parameter_and_a_block_loop_variable_are_not_recorded() {
    // Generic parametrenin literali döngü değişkeni değildir; blok içi
    // `for`'u ayrıştırıcı açmaz (üretici açar, ADR-0041).
    let src = "module G<const N: u32> {\n    out y : bool\n    y = N < 3\n}\nmodule M {\n    out y : bool\n    out w : [bool; 2]\n    let g = G<2> { }\n    y = g.y\n    comb {\n        for i in 0..2 { w[i] = false }\n    }\n}\n";
    let r = p(src);
    assert!(
        r.ast.generate.loop_literals.is_empty(),
        "{:?}",
        entries(src, &r)
    );
}

#[test]
fn the_name_is_shared_not_copied() {
    // Ad bütçeye `tag_path`'te bir kez yazılır; katlanmış ifadenin girişi
    // aynı adı paylaşır (bütçe #635 öncesiyle aynı kalır).
    let src = "module M {\n    out y : [bool; 2]\n    for i in 0..2 {\n        y[i] = i + 1 < 3\n    }\n}\n";
    let r = p(src);
    let folded: Vec<&Arc<str>> = r
        .ast
        .generate
        .loop_literals
        .values()
        .filter(|l| !l.bare)
        .flat_map(|l| &l.vars)
        .collect();
    assert_eq!(folded.len(), 2);
    for a in folded {
        let shared = r
            .ast
            .generate
            .loop_literals
            .values()
            .filter(|l| l.bare)
            .flat_map(|l| &l.vars)
            .any(|b| Arc::ptr_eq(a, b));
        assert!(shared, "katlanmış ifadenin adı işlenenin adını paylaşmalı");
    }
}
