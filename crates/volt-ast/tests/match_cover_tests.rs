//! `match_cover::dead_arms`: kısmen örtüşen kolların değerleri (#633).
//!
//! Kural (ADR-0075 §5, sv-mapping.md §19.1): ilk eşleşen kol kazanır. Bir
//! kolun bütün değerleri önceki muhafızsız kollarda geçtiyse kol ölüdür
//! (W2014); bir kısmı geçtiyse kol canlıdır, ama geçen değerleri onu hiç
//! seçmez. SV `case`'i bu değerleri ikinci kez etiket yazmamalı: iki
//! etiket aynı değeri seçer ve Verilator `-Wall` CASEOVERLAP verir.
//!
//! Beklenen değerler kuraldan elle yazıldı. Yaprak değerleri testte bir
//! tablodan gelir (`leaf` kapanışı): kuralın katmandan bağımsız kısmı
//! sınanır.

use volt_ast::match_cover::{dead_arms, ArmCover, Leaf, Unreachable};
use volt_ast::{Expr, ExprKind, Idx, MatchArm, MatchArmBody, Pattern, PatternKind, SourceFile};
use volt_span::{FileId, Span};

fn span() -> Span {
    Span::new(FileId(0), 0, 0)
}

/// Bir kolun deseni: yaprak değerleri (`Some(n)`) ya da joker (`None`);
/// birden çok yaprak `|` alternatifleridir.
struct ArmSpec<'s> {
    leaves: &'s [Option<u32>],
    guarded: bool,
}

const fn arm(leaves: &[Option<u32>]) -> ArmSpec<'_> {
    ArmSpec {
        leaves,
        guarded: false,
    }
}

/// Kurulan match: AST, kollar ve kol başına yaprak desenleri (sırayla).
struct Built {
    ast: SourceFile,
    arms: Vec<MatchArm>,
    leaves: Vec<Vec<Idx<Pattern>>>,
    values: Vec<(Idx<Pattern>, u32)>,
}

fn build(specs: &[ArmSpec<'_>]) -> Built {
    let mut ast = SourceFile::default();
    let mut arms = Vec::new();
    let mut leaves = Vec::new();
    let mut values = Vec::new();
    for spec in specs {
        let mut pats = Vec::new();
        for leaf in spec.leaves {
            let kind = match leaf {
                // Yaprağın değerini tablo verir; tür `leaf`'in çağrıldığı
                // desen biçimlerinden biri olmalı.
                Some(_) => PatternKind::Error,
                None => PatternKind::Wildcard,
            };
            let p = ast.patterns.alloc(Pattern { span: span(), kind });
            if let Some(v) = leaf {
                values.push((p, *v));
            }
            pats.push(p);
        }
        let pattern = if pats.len() == 1 {
            pats[0]
        } else {
            ast.patterns.alloc(Pattern {
                span: span(),
                kind: PatternKind::Or(pats.clone()),
            })
        };
        let mut expr = || {
            ast.exprs.alloc(Expr {
                span: span(),
                kind: ExprKind::BoolLit(true),
            })
        };
        let guard = spec.guarded.then(&mut expr);
        let body = expr();
        arms.push(MatchArm {
            span: span(),
            pattern,
            guard,
            body: MatchArmBody::Expr(body),
        });
        leaves.push(pats);
    }
    Built {
        ast,
        arms,
        leaves,
        values,
    }
}

fn cover(b: &Built) -> ArmCover<u32> {
    dead_arms(
        &b.ast,
        &b.arms,
        &mut |p| match b.values.iter().find(|(q, _)| *q == p) {
            Some((_, v)) => Leaf::Key(*v),
            None => Leaf::Unknown,
        },
    )
}

/// Issue'nun biçimi: `0 => …, 0 | 1 => …, _ => …`. İkinci kol canlıdır
/// (1'i yalnız o seçer); 0'ı birinci kol aldı. `keys` kolun yeni
/// değerleridir, `repeated` ikinci kolun `0` yaprağıdır.
#[test]
fn a_later_arm_keeps_only_the_values_no_earlier_arm_named() {
    let b = build(&[arm(&[Some(0)]), arm(&[Some(0), Some(1)]), arm(&[None])]);
    let c = cover(&b);
    assert_eq!(c.dead, [None, None, None]);
    assert_eq!(c.keys, [Some(vec![0]), Some(vec![1]), None]);
    assert_eq!(c.repeated, [b.leaves[1][0]]);
    assert_eq!(c.covered, [0, 1]);
}

/// Üç kolda zincir: `0 | 1`, `1 | 2`, `0 | 2`, `_`. İkinci kolun 1'i
/// birinci kolda geçti; üçüncü kolun iki değeri de önceki kollarda geçti:
/// kol ölüdür (W2014) ve yaprakları `repeated`'a girmez (kol hiç yazılmaz).
#[test]
fn a_chain_of_overlaps_repeats_only_live_leaves() {
    let b = build(&[
        arm(&[Some(0), Some(1)]),
        arm(&[Some(1), Some(2)]),
        arm(&[Some(0), Some(2)]),
        arm(&[None]),
    ]);
    let c = cover(&b);
    assert_eq!(c.dead, [None, None, Some(Unreachable::Covered), None]);
    assert_eq!(c.keys, [Some(vec![0, 1]), Some(vec![2]), None, None]);
    assert_eq!(c.repeated, [b.leaves[1][0]]);
    assert_eq!(c.covered, [0, 1, 2]);
}

/// Aynı değer bir kolda iki kez (`0 | 0`): ikinci yaprak bir değer
/// eklemez, etiket olarak yazılmaz.
#[test]
fn the_same_value_twice_in_one_arm_is_written_once() {
    let b = build(&[arm(&[Some(0), Some(0)]), arm(&[None])]);
    let c = cover(&b);
    assert_eq!(c.dead, [None, None]);
    assert_eq!(c.keys, [Some(vec![0]), None]);
    assert_eq!(c.repeated, [b.leaves[0][1]]);
}

/// Muhafızlı kol değer almaz (E0003, ADR-0032): sonraki kolun aynı
/// değeri tekrarlanmış sayılmaz.
#[test]
fn a_guarded_arm_takes_no_value() {
    let b = build(&[
        ArmSpec {
            leaves: &[Some(0)],
            guarded: true,
        },
        arm(&[Some(0), Some(1)]),
        arm(&[None]),
    ]);
    let c = cover(&b);
    assert_eq!(c.dead, [None, None, None]);
    assert_eq!(c.keys, [None, Some(vec![0, 1]), None]);
    assert!(c.repeated.is_empty(), "{:?}", c.repeated);
}

/// Örtüşmeyen kollar: hiçbir yaprak tekrarlanmaz, `keys` kolun bütün
/// değerleridir.
#[test]
fn disjoint_arms_repeat_nothing() {
    let b = build(&[arm(&[Some(0), Some(1)]), arm(&[Some(2)]), arm(&[None])]);
    let c = cover(&b);
    assert_eq!(c.keys, [Some(vec![0, 1]), Some(vec![2]), None]);
    assert!(c.repeated.is_empty(), "{:?}", c.repeated);
}
