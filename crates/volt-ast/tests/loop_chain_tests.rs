//! Yineleme zinciri (#644, ADR-0182): `LoopChain::of`'un normalize kuralı
//! ve sabit tablosunun yineleme başına okuması (`LoopConsts`, sıkı kayıt:
//! #736).
//!
//! Zincir, açık döngülerden ifadenin alt ağacının okuduklarıdır, açık
//! döngülerin sırasıyla (dıştan içe); değişken bildirildiği konumla
//! kimliklenir. Beklenen zincirler bu kuraldan elle yazıldı. Hangi yolun
//! hangi değişkeni okuduğunu testte bir tablo verir (`reads` kapanışı):
//! ad çözümü her tarafın kendisinindir, kural ondan bağımsız sınanır.

use std::collections::HashMap;
use std::sync::Arc;

use volt_ast::checked::{CheckedConst, CheckedTypes, LoopChain, LoopConsts};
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
        let read = LoopChain::reads(&self.ast, expr, |e| self.reads.get(&e).copied());
        LoopChain::of(&read, open.iter().copied())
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
/// yinelemeden bağımsız değer (düz tablo); konum şartı düz tablodaki gibi.
#[test]
fn the_table_reads_a_value_per_iteration() {
    let i = decl(1);
    let mut t = Tree::new();
    let e = t.var(i);
    let span = t.ast.exprs[e].span;
    let other = t.other();
    let other_span = t.ast.exprs[other].span;
    let mut loops = LoopConsts::default();
    let c0 = t.chain(e, &[(i, 0)]);
    let c1 = t.chain(e, &[(i, 1)]);
    let c2 = t.chain(e, &[(i, 2)]);
    loops.insert(e, span, &c0, Some(CheckedConst::Int(-1)), true);
    loops.insert(e, span, &c1, Some(CheckedConst::Int(0)), true);
    let mut table = CheckedTypes::default();
    table.set_loop_consts(Arc::new(loops));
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
    table.insert_const(other, other_span, CheckedConst::Int(7));
    assert_eq!(
        table.const_value_in(other, other_span, &c2),
        Some(CheckedConst::Int(7))
    );
}

/// İç içe iki döngünün ifadesi (`i + j`): kayıtlar sıra dışı yazılır
/// (sıra, kaydın yerini değiştirmez), her (i, j) kendi değerini okur;
/// (0, 1) ile (1, 0) ayrı kayıtlardır.
#[test]
fn records_of_two_variables_are_found_in_any_write_order() {
    let (i, j) = (decl(1), decl(11));
    let mut t = Tree::new();
    let (vi, vj) = (t.var(i), t.var(j));
    let e = t.add(vi, vj);
    let span = t.ast.exprs[e].span;
    let mut loops = LoopConsts::default();
    let order = [(2, 0), (0, 1), (1, 0), (0, 0), (1, 2), (2, 2), (0, 2)];
    for (iv, jv) in order {
        let chain = t.chain(e, &[(i, iv), (j, jv)]);
        loops.insert(e, span, &chain, Some(CheckedConst::Int(10 * iv + jv)), true);
    }
    for (iv, jv) in order {
        let chain = t.chain(e, &[(i, iv), (j, jv)]);
        assert_eq!(
            loops.get(e, span, &chain),
            Some(CheckedConst::Int(10 * iv + jv)),
            "(i, j) = ({iv}, {jv})"
        );
    }
    for (iv, jv) in [(1, 1), (2, 1), (3, 0), (0, 3)] {
        let chain = t.chain(e, &[(i, iv), (j, jv)]);
        assert_eq!(loops.get(e, span, &chain), None, "({iv}, {jv}) yazılmadı");
    }
    assert_eq!(
        loops.get(e, t.ast.exprs[vi].span, &t.chain(e, &[(i, 0), (j, 0)])),
        None,
        "konum şartı"
    );
}

/// `i64`'e sığmayan zincir değeri ve sabit (bir döngü değişkeni `i128`'dir,
/// ADR-0167): önceki dar kayıtlar okunmaya devam eder, geniş değerler
/// kesilmeden okunur; geniş değer dar bir kaydın yerine de geçer.
#[test]
fn values_that_do_not_fit_in_64_bits_are_kept_whole() {
    let i = decl(1);
    let mut t = Tree::new();
    let e = t.var(i);
    let span = t.ast.exprs[e].span;
    let big = i128::from(i64::MAX) + 5;
    let mut loops = LoopConsts::default();
    let at = |v| t.chain(e, &[(i, v)]);
    loops.insert(e, span, &at(3), Some(CheckedConst::Int(4)), true);
    loops.insert(e, span, &at(big), Some(CheckedConst::Int(-big)), true);
    loops.insert(e, span, &at(-big), Some(CheckedConst::Variant(big)), true);
    loops.insert(e, span, &at(7), Some(CheckedConst::Int(1)), true);
    assert_eq!(loops.get(e, span, &at(3)), Some(CheckedConst::Int(4)));
    assert_eq!(loops.get(e, span, &at(big)), Some(CheckedConst::Int(-big)));
    assert_eq!(
        loops.get(e, span, &at(-big)),
        Some(CheckedConst::Variant(big))
    );
    assert_eq!(loops.get(e, span, &at(i128::from(big as i64))), None);

    // Dar tabloda bir kaydın yerine geniş değer geçer.
    let mut narrow = LoopConsts::default();
    narrow.insert(e, span, &at(0), Some(CheckedConst::Int(1)), true);
    narrow.insert(e, span, &at(1), Some(CheckedConst::Int(2)), true);
    narrow.insert(e, span, &at(0), Some(CheckedConst::Int(i128::MIN)), true);
    assert_eq!(
        narrow.get(e, span, &at(0)),
        Some(CheckedConst::Int(i128::MIN))
    );
    assert_eq!(narrow.get(e, span, &at(1)), Some(CheckedConst::Int(2)));
}

/// `replace`: değerlendiricinin değeri literal aritmetiğininkinin yerine
/// geçer; `false` ile gelen değer var olan kaydı (değersiz kaydı da)
/// değiştirmez. Değersiz kayıt okumada düz tabloya düşer.
#[test]
fn a_replacing_write_wins_and_a_keeping_write_does_not() {
    let i = decl(1);
    let mut t = Tree::new();
    let e = t.var(i);
    let span = t.ast.exprs[e].span;
    let at = |v| t.chain(e, &[(i, v)]);
    let mut loops = LoopConsts::default();
    loops.insert(e, span, &at(0), Some(CheckedConst::Int(1)), false);
    loops.insert(e, span, &at(0), Some(CheckedConst::Int(2)), true);
    loops.insert(e, span, &at(0), Some(CheckedConst::Int(3)), false);
    assert_eq!(loops.get(e, span, &at(0)), Some(CheckedConst::Int(2)));
    loops.insert(e, span, &at(1), None, true);
    loops.insert(e, span, &at(1), Some(CheckedConst::Int(5)), false);
    assert_eq!(loops.get(e, span, &at(1)), None, "değersiz kayıt kalır");
    loops.insert(e, span, &at(1), Some(CheckedConst::Bool(true)), true);
    assert_eq!(loops.get(e, span, &at(1)), Some(CheckedConst::Bool(true)));
    loops.insert(e, span, &at(2), Some(CheckedConst::Bool(false)), true);
    assert_eq!(loops.get(e, span, &at(2)), Some(CheckedConst::Bool(false)));
    let mut table = CheckedTypes::default();
    table.insert_const(e, span, CheckedConst::Int(9));
    let mut with_none = LoopConsts::default();
    with_none.insert(e, span, &at(4), None, true);
    table.set_loop_consts(Arc::new(with_none));
    assert_eq!(
        table.const_value_in(e, span, &at(4)),
        Some(CheckedConst::Int(9)),
        "değersiz kayıt düz tabloya düşer"
    );
}

/// Aynı ifadenin farklı değişkenli zincirleri (gölgeleme: `i` iç döngüde
/// başka bir değişken) ayrı gruplardır; birinin değeri ötekinin
/// zinciriyle okunmaz.
#[test]
fn chains_of_different_variables_are_kept_apart() {
    let (outer, inner) = (decl(1), decl(11));
    let mut t = Tree::new();
    let e = t.var(outer);
    let span = t.ast.exprs[e].span;
    let by_outer = LoopChain::of(&[outer], [(outer, 1), (inner, 2)]);
    let by_inner = LoopChain::of(&[inner], [(outer, 1), (inner, 1)]);
    let mut loops = LoopConsts::default();
    loops.insert(e, span, &by_outer, Some(CheckedConst::Int(10)), true);
    loops.insert(e, span, &by_inner, Some(CheckedConst::Int(20)), true);
    assert_eq!(loops.get(e, span, &by_outer), Some(CheckedConst::Int(10)));
    assert_eq!(loops.get(e, span, &by_inner), Some(CheckedConst::Int(20)));
    let both = LoopChain::of(&[outer, inner], [(outer, 1), (inner, 1)]);
    assert_eq!(
        loops.get(e, span, &both),
        None,
        "bu değişkenlerle kayıt yok"
    );
}
