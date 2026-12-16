//! Blok yerellerine iç ad veren geçit (`volt_ast::local_names`, #154,
//! #714) ağacın her konumunda: hangi ad yereldir, hangisi dıştakidir
//! (name-resolution.md §2, §4).
//!
//! Kaynaktaki `v!` "bu yazım blok yereline bağlanır" demektir; işaret
//! ayrıştırmadan önce silinir ve konumu saklanır. Geçitten sonra iç ad alan
//! yazımlar tam olarak bu konumlardır: işaretsiz `v` modülün portudur.
//! Kaynak yalnız ayrıştırılır; tipleri denetlenmez.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use volt_ast::local_names::{written_name, LocalRenamer};
use volt_ast::{
    BlockStmt, Expr, ExprKind, ForStmt, Idx, ItemKind, Name, PatternKind, SourceFile, Stmt,
    StmtKind, TypeRefKind,
};
use volt_syntax::{parse, FileId};

/// İşaretleri siler; (kaynak, işaretli `v`'lerin başlangıçları).
fn unmark(marked: &str) -> (String, BTreeSet<u32>) {
    let mut src = String::new();
    let mut at = BTreeSet::new();
    for c in marked.chars() {
        if c == '!' {
            at.insert(src.len() as u32 - 1);
        } else {
            src.push(c);
        }
    }
    (src, at)
}

fn parsed(src: &str) -> (SourceFile, Vec<Idx<Stmt>>) {
    let r = parse(FileId(0), src);
    assert!(r.diagnostics.is_empty(), "{:?}", r.error_codes());
    let body = r
        .ast
        .items
        .iter()
        .find_map(|&i| match &r.ast.items_arena[i].kind {
            ItemKind::Module(m) if m.name.text == "M" => Some(m.body.clone()),
            _ => None,
        })
        .expect("M modülü");
    (r.ast, body)
}

/// Ağaçtaki bütün yazımlar: başlangıç konumu → ad.
fn names(ast: &SourceFile) -> BTreeMap<u32, String> {
    let mut out = BTreeMap::new();
    let mut put = |n: &Name| {
        out.insert(n.span.start, n.text.clone());
    };
    for (_, e) in ast.exprs.iter_idx() {
        match &e.kind {
            ExprKind::Path(p) | ExprKind::StructLit { path: p, .. } => put(&p.segments[0]),
            _ => {}
        }
    }
    for (_, t) in ast.types.iter_idx() {
        if let TypeRefKind::Path { path, .. } = &t.kind {
            put(&path.segments[0]);
        }
    }
    for (_, p) in ast.patterns.iter_idx() {
        if let PatternKind::Path { path, .. } = &p.kind {
            put(&path.segments[0]);
        }
    }
    for (_, s) in ast.stmts.iter_idx() {
        if let StmtKind::Assign(a) = &s.kind {
            put(&a.lhs.base);
        }
    }
    for (_, b) in ast.blocks.iter_idx() {
        for s in &b.stmts {
            match s {
                BlockStmt::NonBlockAssign { lhs, .. } | BlockStmt::BlockAssign { lhs, .. } => {
                    put(&lhs.base)
                }
                BlockStmt::Let(l) => put(&l.name),
                BlockStmt::For(ForStmt { var, .. }) => put(var),
                _ => {}
            }
        }
    }
    out
}

/// İç ad alan yazımların başlangıçları. Geçit ağaçtan bir şey silmez:
/// yazımların kümesi ve yazılan adları öncekiyle aynıdır.
fn renamed(before: &BTreeMap<u32, String>, after: &BTreeMap<u32, String>) -> BTreeSet<u32> {
    let written = |m: &BTreeMap<u32, String>| -> BTreeMap<u32, String> {
        m.iter()
            .map(|(k, v)| (*k, written_name(v).to_string()))
            .collect()
    };
    assert_eq!(written(before), written(after));
    after
        .iter()
        .filter(|(_, v)| written_name(v) != v.as_str())
        .map(|(k, _)| *k)
        .collect()
}

/// Bir kümenin konumlarını okunur kılar: konum → satır.
fn lines(src: &str, at: &BTreeSet<u32>) -> Vec<String> {
    at.iter()
        .map(|&p| {
            let p = p as usize;
            let start = src[..p].rfind('\n').map_or(0, |i| i + 1);
            let end = src[p..].find('\n').map_or(src.len(), |i| p + i);
            format!("{}: {}", p - start, &src[start..end])
        })
        .collect()
}

/// `Clashing`: adı `v` olan yereller iç ad alır.
fn assert_clashing(body: &str) {
    let marked = format!(
        "module M {{\n    in  clk : clock\n    in  v : u8\n    in  s : u8\n    out y : u8\n    reg r : u8 = v\n    reg a : [u8; 4] = [0; 4]\n{body}\n}}\n"
    );
    let (src, want) = unmark(&marked);
    let (mut ast, stmts) = parsed(&src);
    let before = names(&ast);
    let generated = HashSet::from(["v".to_string()]);
    LocalRenamer::clashing(&mut ast, &generated).stmts(&stmts);
    let got = renamed(&before, &names(&ast));
    assert_eq!(lines(&src, &got), lines(&src, &want));
}

/// Deyimlerin ve ifadelerin her işleneni; değer, ad kapsama girmeden önce
/// çözülür; iç blok ve `else` kolu kendi kapsamıdır.
#[test]
fn every_operand_in_a_block_follows_its_scope() {
    assert_clashing(
        "    let m = v + 1
    y = v ^ m
    on clk {
        r <= v
        let v! : u8 = v
        r <= v! + s
        r <= s + v!
        r <= ~v!
        a[v!] <= v![v!]
        r[v! : v!] <= v![v! : v!]
        r[v! +: v!] <= v![v! +: v!]
        r <= v!.x
        r <= f(v!, v!)
        r <= if v! == 0 { v! } else { v! }
        a <= [v!, v!, s, v!]
        a <= [v!; 4]
        v! <= 3
        if v! == 1 {
            let v! : u8 = v! + 1
            r <= v!
        } else if v! == 2 {
            r <= v!
        } else {
            r <= v!
        }
        r <= v!
    }
    comb {
        y = v
    }",
    );
}

/// Dıştaki `v`, yerelin bloğu kapanınca yine görünür.
#[test]
fn a_local_ends_with_its_block() {
    assert_clashing(
        "    on clk {
        if s == 1 {
            let v! : u8 = s
            r <= v!
        } else {
            r <= v
        }
        for i in v..v {
            let v! : u8 = v
            r <= v!
        }
        for v! in v..v {
            r <= v!
        }
        match v {
            0 => {
                let v! : u8 = v
                r <= v!
            },
            _ => { r <= v },
        }
        r <= v
    }",
    );
}

/// Tipin içindeki adlar (yerel orada tanı alır, ama kendi adıyla): genişlik,
/// dizi uzunluğu, tip argümanı, dönüştürme. `let`'in kendi tipi addan
/// önce gelir.
#[test]
fn a_name_in_a_type_follows_its_scope() {
    assert_clashing(
        "    on clk {
        let p : uint<v> = s
        let v! : uint<v> = s
        let q : uint<v!> = s
        let t : sint<v!> = s
        let b : bits<v!> = s
        let l : [uint<v!>; v!] = s
        let u : (uint<v!>, bits<v!>) = s
        let g : T<v!, uint<v!>> = s
        let n : v! = s
        r <= s as uint<v!>
    }",
    );
}

/// Desenler (ADR-0085: desendeki ad bir değerdir), bekçi ve kol.
#[test]
fn a_name_in_a_pattern_follows_its_scope() {
    assert_clashing(
        "    on clk {
        r <= match s { v => v, _ => v }
        let v! : u8 = s
        r <= match v! { v! => v!, v! | 3 => s, _ if v! == 1 => v!, _ => v! }
        match v! {
            v! => { r <= v! },
            (v!, 3) => { r <= s },
            v!::A => { r <= s },
            E::B(v!) => { r <= s },
            E::C { x: v! } => { r <= s },
            _ if v! == 2 => { r <= s },
            _ => { r <= v! },
        }
    }",
    );
}

/// Yolun kökü: struct literali ve nitelikli yol.
#[test]
fn the_root_of_a_path_follows_its_scope() {
    assert_clashing(
        "    on clk {
        r <= v::A
        let v! : u8 = s
        r <= v!::A
        r <= (v! { x: v!, y: s })
        r <= (S { x: v! })
    }",
    );
}

/// `Each`: her bildirim ayrı bir ad alır, aynı adlı iki yerel de; tip ve
/// desendeki adlar ile kök kapsamlı yollar kalır.
#[test]
fn each_declaration_gets_its_own_name() {
    let (src, _) = unmark(
        "module M {
    in  clk : clock
    in  s : u8
    out y : u8
    reg r : u8 = 0
    on clk {
        let p : uint<p> = s
        r <= p
        let p : u8 = p
        r <= match p { p => s, _ => p }
        r <= k
        let k : u8 = s
        r <= k
    }
    comb {
        let p : u8 = s
        y = p
        for p in 0..2 {
            y = p as uint<p>
        }
    }
}
",
    );
    let (mut ast, stmts) = parsed(&src);
    let before = names(&ast);
    // Son `r <= k`'nin yolu kök kapsamlı sayılır.
    let root = src.rfind("<= k").expect("k") as u32 + 3;
    let is_root =
        |e: &Expr| matches!(&e.kind, ExprKind::Path(p) if p.segments[0].span.start == root);
    let roots: HashSet<Idx<Expr>> = ast
        .exprs
        .iter_idx()
        .filter(|(_, e)| is_root(e))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(roots.len(), 1);
    LocalRenamer::each(&mut ast, &roots).stmts(&stmts);
    let after = names(&ast);
    renamed(&before, &after);

    // Satır satır: kaynaktaki `p`/`k` yazımlarının yeni adları.
    let name = |nth: usize, of: &str| -> &str {
        let at = src
            .match_indices(of)
            .filter_map(|(i, _)| after.get(&(i as u32)).map(|n| (i, n)))
            .filter(|(_, n)| written_name(n) == of)
            .map(|(_, n)| n.as_str())
            .nth(nth);
        at.unwrap_or_else(|| panic!("{of} #{nth}"))
    };
    let p = |n| name(n, "p");
    // on: let p(0) : uint<p(1)>; r <= p(2); let p(3) = p(4);
    //     match p(5) { p(6) => .., _ => p(7) }
    assert_ne!(p(0), "p");
    assert_eq!(p(1), "p", "tipteki ad kök kapsamdadır");
    assert_eq!(p(2), p(0));
    assert_ne!(
        p(3),
        p(0),
        "aynı bloğun ikinci `let`'i ayrı bir bildirimdir"
    );
    assert_eq!(p(4), p(0), "değer önceki `p`'yi okur");
    assert_eq!(p(5), p(3));
    assert_eq!(p(6), "p", "desendeki ad kök kapsamdadır");
    assert_eq!(p(7), p(3));
    // comb: let p(8); y = p(9); for p(10) { y = p(11) as uint<p(12)> }
    assert_ne!(p(8), p(0));
    assert_ne!(p(8), p(3));
    assert_eq!(p(9), p(8));
    assert_ne!(p(10), p(8));
    assert_eq!(p(11), p(10));
    assert_eq!(p(12), "p");
    // r <= k(0); let k(1); r <= k(2) (kök kapsamlı işaretli)
    let k = |n| name(n, "k");
    assert_eq!(k(0), "k");
    assert_ne!(k(1), "k");
    assert_eq!(k(2), "k");
}

/// Pipeline aşamasının üst düzey `let`'i aşama değeridir (ADR-0038), adı
/// kalır; iç bloklardaki yereller iç ad alır.
#[test]
fn a_stage_value_keeps_its_name() {
    let (src, want) = unmark(
        "module M {
    in  clk : clock
    in  s : u8
    out y : u8
    reg r : u8 = 0
    on clk {
        let v : uint<v> = v
        r <= v
        if s == 1 {
            let v! : u8 = v
            r <= v!
            let w : u8 = v!
        }
        let w : u8 = v
    }
}
",
    );
    let (mut ast, stmts) = parsed(&src);
    let before = names(&ast);
    let stage = stmts
        .iter()
        .find_map(|&s| match &ast.stmts[s].kind {
            StmtKind::On(on) => Some(on.body),
            _ => None,
        })
        .expect("on bloğu");
    let generated = HashSet::from(["v".to_string()]);
    LocalRenamer::clashing(&mut ast, &generated).stage_body(stage);
    let got = renamed(&before, &names(&ast));
    assert_eq!(lines(&src, &got), lines(&src, &want));
}

/// Modül düzeyindeki ifadelerde yerel yoktur; modülün kendi adları kalır.
#[test]
fn module_level_names_are_not_locals() {
    assert_clashing(
        "    let m = v
    let i = SyncFifo<u8, 4> { clk, wr_en: v == 0, wr_data: v, rd_en: true }
    y = match v { 0 => v, _ => v }
    on clk {
        a[v] <= v
    }",
    );
}
