//! Generic parametrenin literali modül düzeyi `for` açılımında bildirilen
//! tipini korur (#697, ADR-0176).
//!
//! Monomorfizasyon parametreyi literale çevirir ve literalin bildirilen
//! tipini yan tabloya yazar (`GenerateInfo::generic_literals`, ADR-0148).
//! Modül düzeyi `for` açılımı (ADR-0056) klonun gövdesini yineleme başına
//! yeniden klonlar; önce yeni düğüm tablo girişini almıyordu ve tip denetimi
//! döngü gövdesindeki `const S : Trit`'i literal sayıyordu. Açılım ayrıca
//! iki literalli aritmetiği katlar (`i + 1` → `1`): `S + 1` (S : Trit, i3)
//! tamsayı literali 2 oluyordu. Beklenenler elle: her yinelemenin S'si
//! tabloda S'nin bildirilen tipiyle durur; bildirilen tipi tamsayı tipi
//! olarak yazılmamış parametrenin literali katlanmaz, tamsayı tipli
//! parametreninki (`const W : u32`) önceki gibi katlanır.

use volt_ast::{Expr, ExprKind, Idx, ItemKind, SourceFile, StmtKind, TypeRefKind};
use volt_span::FileId;
use volt_syntax::parser::parse;

/// `module_name` modülündeki atamaların sağ tarafları, sırayla.
fn assigned(ast: &SourceFile, module_name: &str) -> Vec<Idx<Expr>> {
    let mut out = Vec::new();
    for &i in &ast.items {
        let ItemKind::Module(m) = &ast.items_arena[i].kind else {
            continue;
        };
        if m.name.text != module_name {
            continue;
        }
        for &s in &m.body {
            if let StmtKind::Assign(a) = &ast.stmts[s].kind {
                out.push(a.rhs);
            }
        }
    }
    assert!(!out.is_empty(), "{module_name} modülünde atama yok");
    out
}

/// Literalin tablodaki bildirilen tipinin kaynaktaki yazılışı.
fn declared<'a>(ast: &SourceFile, src: &'a str, e: Idx<Expr>) -> Option<&'a str> {
    let ty = *ast.generate.generic_literals.get(&e)?;
    let span = ast.types[ty].span;
    Some(&src[span.start as usize..span.end as usize])
}

fn design(params: &str, args: &str, body: &str) -> String {
    format!(
        "type W = Trit
type Byte = i8

module G<const N : u32, {params}> {{
    in  x  : i8
    out ys : [i8; 4]
{body}
}}

module Top {{
    in  x : i8
    out y : i8
    let g = G<2, {args}> {{ x: x }}
    y = g.ys[0]
}}
"
    )
}

/// Döngü gövdesindeki S, her yinelemede, tabloda bildirilen tipiyle durur;
/// iç içe döngüde ve negatif değerde (`-`'nin işleneni) de. Önce yinelemenin
/// literali tabloda yoktu.
#[test]
fn every_iteration_keeps_the_declared_type_of_the_parameter_literal() {
    for (ty, arg, mangled) in [
        ("Trit", "1", "G_2_1"),
        ("W", "1", "G_2_1"),
        ("Trit", "-1", "G_2_n1"),
    ] {
        let src = design(
            &format!("const S : {ty}"),
            arg,
            "    for i in 0..N {
        ys[i] = S
    }
    for a in 0..1 {
        for b in 0..N {
            ys[a + b + 2] = S
        }
    }",
        );
        let r = parse(FileId(0), &src);
        assert_eq!(r.error_codes(), Vec::<&str>::new(), "{src}");
        let values = assigned(&r.ast, mangled);
        assert_eq!(values.len(), 4, "iki döngü, ikişer yineleme");
        for e in values {
            let literal = match &r.ast.exprs[e].kind {
                ExprKind::IntLit { value: 1, .. } => e,
                ExprKind::Unary { operand, .. } => *operand,
                other => panic!("beklenmeyen ifade: {other:?}"),
            };
            assert_eq!(
                declared(&r.ast, &src, literal),
                Some(ty),
                "const S : {ty} = {arg}"
            );
        }
    }
}

/// Tamsayı tipli parametrenin literali de girişini korur (tip denetimi
/// yalnız Trit'e bakar): tablo her parametre için aynı biçimde dolar.
#[test]
fn an_integer_parameter_literal_keeps_its_entry_too() {
    let src = design(
        "const K : u8",
        "5",
        "    for i in 0..N {\n        ys[i] = K\n    }",
    );
    let r = parse(FileId(0), &src);
    assert_eq!(r.error_codes(), Vec::<&str>::new());
    for e in assigned(&r.ast, "G_2_5") {
        assert!(matches!(
            r.ast.exprs[e].kind,
            ExprKind::IntLit { value: 5, .. }
        ));
        assert_eq!(declared(&r.ast, &src, e), Some("u8"));
    }
}

/// Açılımın katlaması: bildirilen tipi Trit ya da bir ad (takma ad
/// olabilir) olan parametrenin literali katlanmaz, ifade ikili işlem kalır
/// ve işleneni tablodadır. Tamsayı tipli parametre (`u8`, `uint<8>`, `i128`)
/// ve döngü değişkeni önceki gibi katlanır (`K + 1` → 6, `i + 1`).
#[test]
fn the_fold_leaves_a_literal_that_may_be_a_trit() {
    for (ty, arg, kept) in [
        ("Trit", "1", true),
        ("W", "1", true),
        ("Byte", "1", true),
        ("u8", "5", false),
        ("uint<8>", "5", false),
        ("sint<8>", "5", false),
        ("i8", "5", false),
        ("i128", "5", false),
        ("u200", "5", false),
    ] {
        let src = design(
            &format!("const S : {ty}"),
            arg,
            "    for i in 0..N {\n        ys[i] = S + 1\n    }",
        );
        let r = parse(FileId(0), &src);
        assert_eq!(r.error_codes(), Vec::<&str>::new(), "const S : {ty}");
        for e in assigned(&r.ast, &format!("G_2_{arg}")) {
            match &r.ast.exprs[e].kind {
                ExprKind::Binary { lhs, rhs, .. } => {
                    assert!(kept, "const S : {ty}: katlanmalıydı");
                    assert_eq!(declared(&r.ast, &src, *lhs), Some(ty));
                    assert_eq!(declared(&r.ast, &src, *rhs), None);
                }
                ExprKind::IntLit { value, .. } => {
                    assert!(!kept, "const S : {ty}: katlanmamalıydı");
                    assert_eq!(*value, 6);
                    // Katlanan literal parametrenin literali değildir.
                    assert_eq!(declared(&r.ast, &src, e), None);
                }
                other => panic!("beklenmeyen ifade: {other:?}"),
            }
        }
    }
    // Sağ işlenen de: `1 + S` ve `i * S`.
    for form in ["1 + S", "i * S"] {
        let src = design(
            "const S : Trit",
            "1",
            &format!("    for i in 0..N {{\n        ys[i] = {form}\n    }}"),
        );
        let r = parse(FileId(0), &src);
        for e in assigned(&r.ast, "G_2_1") {
            let ExprKind::Binary { rhs, .. } = &r.ast.exprs[e].kind else {
                panic!("`{form}` katlandı");
            };
            assert_eq!(declared(&r.ast, &src, *rhs), Some("Trit"));
        }
    }
    // Tablodaki tip referansı şablonun parametresininkidir.
    let src = design(
        "const S : Trit",
        "1",
        "    for i in 0..N {\n        ys[i] = S\n    }",
    );
    let r = parse(FileId(0), &src);
    let e = assigned(&r.ast, "G_2_1")[0];
    let ty = r.ast.generate.generic_literals[&e];
    assert!(matches!(r.ast.types[ty].kind, TypeRefKind::Trit));
}

/// Adı `u` ya da `i` ile başlayan takma ad bir tamsayı tipinin yazılışı
/// değildir: genişliği adında yazılı tip `u`/`i` ve ardından yalnız
/// rakamdır, en az bir rakam (`u128`). `type iw = Trit`, `type u = Trit`
/// ve `type i8x = Trit` ile bildirilen parametrenin literali katlanmaz;
/// katlanırsa `S + 1` (Trit toplamı, i3) tamsayı literali 2 olurdu (#697).
#[test]
fn an_alias_named_like_the_start_of_an_integer_type_is_not_folded() {
    for alias in ["iw", "u", "i", "i8x", "ux1", "u_8"] {
        let src = format!(
            "type {alias} = Trit

module G<const N : u32, const S : {alias}> {{
    out ys : [i3; 4]
    for k in 0..N {{
        ys[k] = S + 1
    }}
}}

module Top {{
    out y : i3
    let g = G<2, 1> {{ }}
    y = g.ys[0]
}}
"
        );
        let r = parse(FileId(0), &src);
        assert_eq!(r.error_codes(), Vec::<&str>::new(), "type {alias} = Trit");
        let values = assigned(&r.ast, "G_2_1");
        assert_eq!(values.len(), 2);
        for e in values {
            let ExprKind::Binary { lhs, .. } = &r.ast.exprs[e].kind else {
                panic!("type {alias} = Trit: `S + 1` katlandı");
            };
            assert_eq!(declared(&r.ast, &src, *lhs), Some(alias));
        }
    }
}
