//! Tip denetiminin sabit tablosu, `comb`/`on` içindeki `for`'un her
//! yinelemesindeki değeri taşır (#644, ADR-0182).
//!
//! Tip denetimi gövdeyi her yineleme değeriyle denetler (ADR-0172); döngü
//! değişkeni okuyan ifadenin değeri o yinelemenin zinciriyle tabloya yazılır
//! (`CheckedTypes::const_value_in`). Zinciri testler de `LoopChain::of` ile
//! kurar; hangi yolun hangi değişkeni okuduğunu kaynak metni verir.
//!
//! Beklenen değerler spec'ten elle: değişken her yinelemede o yinelemenin
//! sayısı olan soneksiz bir literaldir (const-eval.md §8, ADR-0172 §3);
//! literal aritmetiği kesin hesaplanır (const-eval.md §1, §4).

use volt_ast::checked::{CheckedConst, CheckedTypes, LoopChain};
use volt_ast::{Expr, ExprKind, Idx, SourceFile};
use volt_hir::analyze;
use volt_span::Span;
use volt_syntax::{parse, FileId};

/// Kaynağın AST'si ve tip denetiminin tablosu; analiz hatasız olmalı.
fn table(src: &str) -> (SourceFile, CheckedTypes) {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "ayrışmalı: {:?}\n{src}",
        parsed.error_codes()
    );
    let result = analyze(&parsed.ast);
    let errors: Vec<_> = result
        .diagnostics
        .iter()
        .filter(|d| !d.code.is_warning())
        .map(|d| d.code.as_str())
        .collect();
    assert!(
        errors.is_empty(),
        "analiz hatasız olmalı: {errors:?}\n{src}"
    );
    let table = result.typeck.checked_types(&parsed.ast);
    (parsed.ast, table)
}

/// `n`'inci (0'dan) `for <name> in` başlığındaki değişkenin konumu.
fn declared(src: &str, name: &str, n: usize) -> Span {
    let header = format!("for {name} in");
    let at = src
        .match_indices(&header)
        .nth(n)
        .unwrap_or_else(|| panic!("`{header}` #{n} yok"))
        .0
        + 4;
    Span::new(FileId(0), at as u32, (at + name.len()) as u32)
}

fn text<'s>(src: &'s str, e: &Expr) -> &'s str {
    &src[e.span.start as usize..e.span.end as usize]
}

/// Metni `expr_text` olan ifadeler, kaynak sırasıyla.
fn exprs_of(ast: &SourceFile, src: &str, expr_text: &str) -> Vec<Idx<Expr>> {
    let mut found: Vec<_> = ast
        .exprs
        .iter_idx()
        .filter(|(_, e)| text(src, e) == expr_text && !matches!(e.kind, ExprKind::Error))
        .map(|(i, e)| (e.span.start, i))
        .collect();
    assert!(!found.is_empty(), "`{expr_text}` kaynakta yok");
    found.sort_by_key(|&(start, _)| start);
    found.into_iter().map(|(_, i)| i).collect()
}

/// İfadenin `open` yinelemesindeki tablo değeri; `reads` yol metnini
/// okuduğu değişkenin bildirimine eşler.
fn value_in(
    ast: &SourceFile,
    src: &str,
    table: &CheckedTypes,
    e: Idx<Expr>,
    open: &[(Span, i128)],
    reads: &[(&str, Span)],
) -> Option<i128> {
    let read = LoopChain::reads(ast, e, |x| {
        let ExprKind::Path(_) = ast.exprs[x].kind else {
            return None;
        };
        reads
            .iter()
            .find(|(name, _)| *name == text(src, &ast.exprs[x]))
            .map(|&(_, d)| d)
    });
    let chain = LoopChain::of(&read, open.iter().copied());
    table
        .const_value_in(e, ast.exprs[e].span, &chain)
        .map(CheckedConst::as_int)
}

/// İç içe iki döngü: her (i, j) için `i * 2 + j` ve `i + j` kendi değerini;
/// alt ifade `i * 2` yalnız `i`'nin zinciriyle (`j`'yi okumaz) 2i'yi taşır.
#[test]
fn nested_loops_have_a_value_in_every_combination() {
    let src = "
module M {
    in  clk : clock
    in  a : bits<8>
    out y : bits<6>
    reg r : bits<6> = 0 as bits<6>
    on clk {
        for i in 0..3 {
            for j in 0..2 { r[i * 2 + j] <= a[i + j] }
        }
    }
    y = r
}
";
    let (ast, t) = table(src);
    let (di, dj) = (declared(src, "i", 0), declared(src, "j", 0));
    let reads = [("i", di), ("j", dj)];
    let target = exprs_of(&ast, src, "i * 2 + j")[0];
    let index = exprs_of(&ast, src, "i + j")[0];
    let twice = exprs_of(&ast, src, "i * 2")[0];
    for i in 0..3 {
        for j in 0..2 {
            let open = [(di, i), (dj, j)];
            let at = |e| value_in(&ast, src, &t, e, &open, &reads);
            assert_eq!(at(target), Some(i * 2 + j), "i = {i}, j = {j}");
            assert_eq!(at(index), Some(i + j), "i = {i}, j = {j}");
            assert_eq!(at(twice), Some(i * 2), "i = {i}, j = {j}");
        }
    }
    // Döngü dışında (zincir boş) değer yok: değer yinelemeye bağlı.
    assert_eq!(value_in(&ast, src, &t, target, &[], &reads), None);
}

/// Check kipindeki literal ifadesi (`w[i] = i + 1`, `literal_fold`) ve
/// `as`'ın kaynağı (`(i * 3) as u8`) her yinelemenin değerini taşır.
#[test]
fn literal_expressions_of_the_loop_variable_have_a_value_per_iteration() {
    let src = "
module M {
    out y : [u8; 4]
    out z : [u8; 4]
    wire w : [u8; 4]
    wire v : [u8; 4]
    comb {
        for i in 0..4 {
            w[i] = i + 1
            v[i] = (i * 3) as u8
        }
    }
    y = w
    z = v
}
";
    let (ast, t) = table(src);
    let di = declared(src, "i", 0);
    let reads = [("i", di)];
    let plus = exprs_of(&ast, src, "i + 1")[0];
    let times = exprs_of(&ast, src, "i * 3")[0];
    for i in 0..4 {
        let open = [(di, i)];
        assert_eq!(value_in(&ast, src, &t, plus, &open, &reads), Some(i + 1));
        assert_eq!(value_in(&ast, src, &t, times, &open, &reads), Some(i * 3));
    }
}

/// Aynı adlı iç döngü dıştakini gölgeler: iç gövdedeki `i + 1` iç `i`'nin
/// (0..3) değeriyle, dış gövdedeki `a[i]`'nin indeksi dış `i`'ninkiyle
/// yazılır; dış `i`'nin zinciri iç `i`'nin değerini okumaz.
#[test]
fn a_shadowing_loop_variable_keys_its_own_values() {
    let src = "
module M {
    in  a : [bool; 8]
    out y : [bool; 6]
    wire w : [bool; 6]
    comb {
        for i in 0..2 {
            for i in 0..3 { w[i] = a[i + 1] }
            for j in 3..6 { w[j] = a[i + 6] }
        }
    }
    y = w
}
";
    let (ast, t) = table(src);
    let (outer, inner) = (declared(src, "i", 0), declared(src, "i", 1));
    let dj = declared(src, "j", 0);
    let inner_plus = exprs_of(&ast, src, "i + 1")[0];
    let outer_plus = exprs_of(&ast, src, "i + 6")[0];
    for o in 0..2 {
        for n in 0..3 {
            let open = [(outer, o), (inner, n)];
            assert_eq!(
                value_in(&ast, src, &t, inner_plus, &open, &[("i", inner)]),
                Some(n + 1),
                "dış {o}, iç {n}"
            );
        }
        for j in 3..6 {
            let open = [(outer, o), (dj, j)];
            assert_eq!(
                value_in(&ast, src, &t, outer_plus, &open, &[("i", outer)]),
                Some(o + 6),
                "dış {o}, j {j}"
            );
        }
    }
}

/// Gövdesi bir kez, değişkeni değersiz denetlenen döngünün (açma sınırı
/// 4096'yı aşan; üretici E2027 ile reddeder) ifadesi tabloya girmez: hiçbir
/// yinelemenin değeri bilinmez.
#[test]
fn a_loop_checked_once_writes_no_iteration_value() {
    let src = "
module M {
    out y : [u16; 5000]
    wire w : [u16; 5000]
    comb {
        for i in 0..5000 { w[i] = i + 1 }
    }
    y = w
}
";
    let (ast, t) = table(src);
    let di = declared(src, "i", 0);
    let plus = exprs_of(&ast, src, "i + 1")[0];
    for i in [0, 1, 4999] {
        assert_eq!(
            value_in(&ast, src, &t, plus, &[(di, i)], &[("i", di)]),
            None,
            "i = {i}"
        );
    }
}

/// Yineleme başına tablo yalnız döngü değişkeni okuyan ifadeleri taşır
/// (#736: kayıt bileşim başınadır). Döngünün içinde de olsa değişken
/// okumayan `N - 1` ve `N + 1`'in, döngü dışındaki `N * 2`'nin kaydı yoktur;
/// değerleri düz tablodadır (spec'ten elle: N = 3).
#[test]
fn an_expression_that_reads_no_loop_variable_has_no_iteration_record() {
    let src = "
const N : u8 = 3
module M {
    in  a : [bool; 8]
    out y : [bool; 8]
    wire w : [bool; 8]
    comb {
        for i in 0..4 { w[i] = a[N - 1] }
        for i in 4..8 { w[i] = a[i - (N + 1)] }
    }
    y = w
}
const M2 : u8 = N * 2
";
    let parsed = parse(FileId(0), src);
    let result = analyze(&parsed.ast);
    let ast = &parsed.ast;
    let loops = &result.typeck.loop_consts;
    let t = result.typeck.checked_types(ast);
    for (text_of, value) in [("N - 1", 2), ("N + 1", 4), ("N * 2", 6)] {
        let e = exprs_of(ast, src, text_of)[0];
        let span = ast.exprs[e].span;
        assert_eq!(
            loops.get(e, span, &LoopChain::default()),
            None,
            "`{text_of}` yineleme başına kayıt almaz"
        );
        assert_eq!(
            t.const_value(e, span),
            Some(CheckedConst::Int(value)),
            "`{text_of}` düz tabloda"
        );
    }
    // Değişkeni okuyan `i - (N + 1)` her turda kendi değerini taşır.
    let di = declared(src, "i", 1);
    let minus = exprs_of(ast, src, "i - (N + 1)")[0];
    for i in 4..8 {
        assert_eq!(
            value_in(ast, src, &t, minus, &[(di, i)], &[("i", di)]),
            Some(i - 4),
            "i = {i}"
        );
    }
}

/// #790: döngü değişkenini okuyan bit işlemi ve `const` adıyla işlemi her
/// yinelemenin değerini taşır; elle: i | 2 = 2, 3, 2, 3; 200 - i.
#[test]
fn a_constant_operand_that_reads_the_loop_variable_has_a_value_per_iteration() {
    let src = "
const K : u8 = 200
module M {
    in  a : u8
    out y : [u8; 4]
    out z : [u8; 4]
    wire w : [u8; 4]
    wire v : [u8; 4]
    comb {
        for i in 0..4 {
            w[i] = (i | 2) + a
            v[i] = a & (K - i)
        }
    }
    y = w
    z = v
}
";
    let (ast, t) = table(src);
    let di = declared(src, "i", 0);
    let reads = [("i", di)];
    let or = exprs_of(&ast, src, "i | 2")[0];
    let minus = exprs_of(&ast, src, "K - i")[0];
    for (i, set) in [(0, 2), (1, 3), (2, 2), (3, 3)] {
        let open = [(di, i)];
        assert_eq!(value_in(&ast, src, &t, or, &open, &reads), Some(set));
        assert_eq!(value_in(&ast, src, &t, minus, &open, &reads), Some(200 - i));
    }
    assert_eq!(value_in(&ast, src, &t, or, &[], &reads), None);
}
