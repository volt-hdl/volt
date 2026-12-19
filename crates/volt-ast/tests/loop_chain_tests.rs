//! Yineleme zinciri (#644, ADR-0182): `LoopChain::of`'un normalize kuralı
//! ve sabit tablosunun yineleme başına okuması.
//!
//! Zincir, açık döngülerden ifadenin alt ağacının okuduklarıdır, açık
//! döngülerin sırasıyla (dıştan içe); değişken bildirildiği konumla
//! kimliklenir. Beklenen zincirler bu kuraldan elle yazıldı. Hangi yolun
//! hangi değişkeni okuduğunu testte bir tablo verir (`reads` kapanışı):
//! ad çözümü her tarafın kendisinindir, kural ondan bağımsız sınanır.

use std::collections::HashMap;

use volt_ast::checked::{CheckedConst, CheckedTypes, LoopChain};
use volt_ast::{BinOp, Expr, ExprKind, Idx, SourceFile};
use volt_span::{FileId, Span};

/// Bir döngü değişkeninin bildirildiği konum (`for i in ...`'in `i`'si).
fn decl(start: u32) -> Span {
    Span::new(FileId(0), start, start + 1)
}

/// Sınanan AST: yapraklar (döngü değişkeni okuyan yol ya da başka bir
/// yaprak) ve onlardan kurulan toplamlar.
struct Tree {
    ast: SourceFile,
    /// Yaprak → okuduğu değişkenin bildirimi.
    reads: HashMap<Idx<Expr>, Span>,
    next: u32,
}

impl Tree {
    fn new() -> Self {
        Tree {
            ast: SourceFile::default(),
            reads: HashMap::new(),
            next: 100,
        }
    }

    fn alloc(&mut self, kind: ExprKind) -> Idx<Expr> {
        let span = Span::new(FileId(0), self.next, self.next + 1);
        self.next += 2;
        self.ast.exprs.alloc(Expr { span, kind })
    }

    /// Döngü değişkenini okuyan yaprak.
    fn var(&mut self, declared: Span) -> Idx<Expr> {
        let e = self.alloc(ExprKind::Error);
        self.reads.insert(e, declared);
        e
    }

    /// Döngü değişkeni okumayan yaprak (literal, sinyal, const).
    fn other(&mut self) -> Idx<Expr> {
        self.alloc(ExprKind::Error)
    }

    fn add(&mut self, lhs: Idx<Expr>, rhs: Idx<Expr>) -> Idx<Expr> {
        self.alloc(ExprKind::Binary {
            op: BinOp::Add,
            lhs,
            rhs,
        })
    }

    fn chain(&self, expr: Idx<Expr>, open: &[(Span, i128)]) -> LoopChain {
        LoopChain::of(&self.ast, expr, open, |e| self.reads.get(&e).copied())
    }
}

/// İç içe üç döngü (`for i { for j { for k { ... } } }`): `k + i`'nin
/// zinciri okuduğu iki değişkendir, okuma sırasıyla değil açık döngülerin
/// sırasıyla (dıştan içe); okumadığı `j` girmez.
#[test]
fn a_nested_chain_keeps_the_read_variables_from_outer_to_inner() {
    let (i, j, k) = (decl(1), decl(11), decl(21));
    let mut t = Tree::new();
    let (vk, vi) = (t.var(k), t.var(i));
    let e = t.add(vk, vi);
    let open = [(i, 2), (j, 0), (k, 1)];
    assert_eq!(t.chain(e, &open).pairs(), &[(i, 2), (k, 1)]);
    // Alt ifade kendi okuduğunu taşır.
    assert_eq!(t.chain(vk, &open).pairs(), &[(k, 1)]);
}

/// Değişkeni iki kez okuyan ifade (`i + i`) onu zincire bir kez koyar.
#[test]
fn a_variable_read_twice_enters_the_chain_once() {
    let i = decl(1);
    let mut t = Tree::new();
    let (a, b) = (t.var(i), t.var(i));
    let e = t.add(a, b);
    assert_eq!(t.chain(e, &[(i, 3)]).pairs(), &[(i, 3)]);
}

/// Hiçbir açık değişkeni okumayan ifadenin (`K + 1`) zinciri boştur;
/// açık döngü yokken de. Okunan ama açık olmayan değişken (değeri bu
/// yinelemede bağlı değil) zincire girmez.
#[test]
fn an_expression_that_reads_no_open_variable_has_an_empty_chain() {
    let (i, j) = (decl(1), decl(11));
    let mut t = Tree::new();
    let (k, one) = (t.other(), t.other());
    let e = t.add(k, one);
    assert!(t.chain(e, &[(i, 0)]).is_empty());
    let vi = t.var(i);
    assert!(t.chain(vi, &[]).is_empty(), "açık döngü yok");
    let vj = t.var(j);
    let mixed = t.add(vi, vj);
    assert_eq!(
        t.chain(mixed, &[(i, 5)]).pairs(),
        &[(i, 5)],
        "`j` açık değil"
    );
}

/// Aynı adlı iç döngü dıştakini gölgeler (`for i { for i { a[i] } a[i] }`):
/// iki değişken bildirim konumlarıyla ayrıdır. İç gövdedeki ifade içtekini,
/// dış gövdedeki dıştakini okur; aynı değerler farklı zincirlerdir.
#[test]
fn a_shadowing_loop_variable_is_a_different_variable() {
    let (outer, inner) = (decl(1), decl(11));
    let mut t = Tree::new();
    let reads_inner = t.var(inner);
    let reads_outer = t.var(outer);
    let open = [(outer, 1), (inner, 1)];
    let a = t.chain(reads_inner, &open);
    let b = t.chain(reads_outer, &open);
    assert_eq!(a.pairs(), &[(inner, 1)]);
    assert_eq!(b.pairs(), &[(outer, 1)]);
    assert_ne!(a, b);
}

/// Aynı ifade turdan tura okuduğu değişkenin değeriyle ayrı bir zincir
/// alır; okumadığı değişkenin turları aynı zinciri verir.
#[test]
fn iterations_differ_only_in_the_variables_read() {
    let (i, j) = (decl(1), decl(11));
    let mut t = Tree::new();
    let e = t.var(j);
    let at = |iv, jv| t.chain(e, &[(i, iv), (j, jv)]);
    assert_eq!(at(0, 2), at(1, 2), "`i` okunmuyor");
    assert_ne!(at(0, 2), at(0, 3));
}

/// Tablo: zincir başına değer; zincirli kaydı olmayan yinelemede
/// yinelemeden bağımsız değer; konum şartı düz tablodaki gibi; boş zincir
/// düz tabloya yazar.
#[test]
fn the_table_reads_a_value_per_iteration() {
    let i = decl(1);
    let mut t = Tree::new();
    let e = t.var(i);
    let span = t.ast.exprs[e].span;
    let other = t.other();
    let other_span = t.ast.exprs[other].span;
    let mut table = CheckedTypes::default();
    let c0 = t.chain(e, &[(i, 0)]);
    let c1 = t.chain(e, &[(i, 1)]);
    let c2 = t.chain(e, &[(i, 2)]);
    table.insert_loop_const(e, span, c0.clone(), CheckedConst::Int(-1));
    table.insert_loop_const(e, span, c1.clone(), CheckedConst::Int(0));
    assert_eq!(
        table.const_value_in(e, span, &c0),
        Some(CheckedConst::Int(-1))
    );
    assert_eq!(
        table.const_value_in(e, span, &c1),
        Some(CheckedConst::Int(0))
    );
    assert_eq!(
        table.const_value_in(e, span, &c2),
        None,
        "kaydı olmayan tur"
    );
    assert_eq!(
        table.const_value_in(e, other_span, &c0),
        None,
        "kopyada başka konumlu düğüm"
    );
    assert_eq!(table.const_value(e, span), None, "düz tabloda değil");
    // Yinelemeden bağımsız değer her turda okunur.
    table.insert_loop_const(
        other,
        other_span,
        LoopChain::default(),
        CheckedConst::Int(7),
    );
    assert_eq!(
        table.const_value(other, other_span),
        Some(CheckedConst::Int(7))
    );
    assert_eq!(
        table.const_value_in(other, other_span, &c2),
        Some(CheckedConst::Int(7))
    );
}
