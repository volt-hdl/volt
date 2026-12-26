//! Blok içi `for`'un açılım maliyeti: derlemeden önce, AST'den (#782).
//!
//! `comb` ve `on` içindeki iç içe `for`'un gövdesi her bileşim için
//! denetlenir ve yazılır. Bütçe (ADR-0174: 65 535 bileşim) gövdenin deyim
//! sayısını görmez: 395 baytlık bir girdi `volt check`'i 4 s, fuzz
//! derlemesini 10 s'den çok tutar. Sonuç doğrudur; yavaşlık bilinen, açık
//! bir issue'dur ve hedef onu her gece yeniden bulurdu.

use std::cell::Cell;
use std::collections::HashMap;

use volt_ast::visit::walk_expr;
use volt_ast::{
    BinOp, Block, BlockStmt, ElseBranch, Expr, ExprKind, ForStmt, Idx, IfStmt, ItemKind,
    MatchArmBody, SourceFile, StmtKind,
};

/// Atlama kuralının beklediği issue. `scripts/ci/known_failures.py` bu
/// satırı okur: issue kapanınca ya da bir PR onu kapatınca denetim düşer ve
/// kural (bu dosya, `Report::skipped`, betikteki okuma) kaldırılır.
pub const SKIP_ISSUE: u32 = 782;

/// Açılınca bundan çok deyim tutan girdi atlanır. #782'nin 10 atamalı
/// örneği (65 280 bileşim, 652 800 deyim) fuzz derlemesinde 3,6 s sürer;
/// libFuzzer'ın sınırı girdi başına 10 s'dir ve CI makinesi daha yavaş
/// olabilir. Bütçenin sınırındaki `ui/pass/6432` sınırın altındadır.
pub const MAX_UNROLLED: u64 = 650_000;

/// Birimdeki blok içi `for`'ların açılınca tuttuğu deyim sayısı, toplam.
/// Ölçü `a = r[j]`'dir (sağ yanı üç ifade): daha büyük ifadesi olan deyim
/// o kadar deyim sayılır. Sınırı literalden, üst düzey `const`'tan ya da
/// dış döngünün değişkeninden hesaplanamayan döngü (generic parametre) bir
/// kez sayılır: kestirim eksik kalırsa girdi atlanmaz, zaman aşımı bulgu
/// olur. Bileşimi bütçeyi aşan küme sayılmaz: derleyici onu açmadan E2027
/// ile reddeder. Sınırı dış değişkene bağlı döngünün en uzun hâli sayılır. AST bir
/// kez gezilir.
pub fn unrolled_statements(ast: &SourceFile) -> u64 {
    let mut consts = Values::new();
    for &item in &ast.items {
        if let ItemKind::Const(c) = &ast.items_arena[item].kind {
            if let Some(v) = value(ast, c.value, &consts) {
                consts.insert(c.name.text.clone(), v);
            }
        }
    }
    let count = Count {
        ast,
        refused: Cell::new(false),
    };
    let mut total = 0u64;
    for &item in &ast.items {
        let ItemKind::Module(m) = &ast.items_arena[item].kind else {
            continue;
        };
        for &stmt in &m.body {
            let body = match &ast.stmts[stmt].kind {
                StmtKind::Comb(b) => *b,
                StmtKind::On(on) => on.body,
                _ => continue,
            };
            total = total.saturating_add(count.block(body, None, &mut consts.clone()));
        }
    }
    total
}

/// Bir kümenin en çok bileşimi (ADR-0174, volt-hir `MAX_BLOCK_CHECKS`).
const MAX_COMBINATIONS: u64 = u16::MAX as u64;

/// Dıştaki döngüler.
#[derive(Clone, Copy)]
struct Nest {
    combinations: u64,
    /// Bütün sınırların tek değeri var: `combinations` kestirim değil.
    exact: bool,
}

/// Bir adın alabileceği en küçük ve en büyük değer.
type Values = HashMap<String, (i128, i128)>;

struct Count<'a> {
    ast: &'a SourceFile,
    /// Gezilen küme bütçeyi aştı.
    refused: Cell<bool>,
}

impl Count<'_> {
    /// `nest`: dıştaki döngüler; döngü dışında `None`.
    fn block(&self, block: Idx<Block>, nest: Option<Nest>, env: &mut Values) -> u64 {
        self.ast.blocks[block].stmts.iter().fold(0u64, |sum, stmt| {
            sum.saturating_add(match stmt {
                BlockStmt::NonBlockAssign { rhs, .. } | BlockStmt::BlockAssign { rhs, .. } => {
                    self.weight(*rhs, nest)
                }
                BlockStmt::Let(l) => self.weight(l.value, nest),
                BlockStmt::For(f) => self.for_loop(f, nest, env),
                BlockStmt::If(i) => self.if_stmt(i, nest, env),
                BlockStmt::Match(m) => {
                    m.arms
                        .iter()
                        .fold(self.weight(m.scrutinee, nest), |sum, arm| {
                            sum.saturating_add(match arm.body {
                                MatchArmBody::Block(b) => self.block(b, nest, env),
                                MatchArmBody::Expr(e) => self.weight(e, nest),
                            })
                        })
                }
                BlockStmt::Error => 0,
            })
        })
    }

    fn if_stmt(&self, i: &IfStmt, nest: Option<Nest>, env: &mut Values) -> u64 {
        let other = match &i.else_branch {
            Some(ElseBranch::Block(b)) => self.block(*b, nest, env),
            Some(ElseBranch::If(nested)) => self.if_stmt(nested, nest, env),
            None => 0,
        };
        self.weight(i.cond, nest)
            .saturating_add(self.block(i.then_block, nest, env))
            .saturating_add(other)
    }

    fn for_loop(&self, f: &ForStmt, nest: Option<Nest>, env: &mut Values) -> u64 {
        let outer = nest.unwrap_or(Nest {
            combinations: 1,
            exact: true,
        });
        let bounds = value(self.ast, f.start, env).zip(value(self.ast, f.end, env));
        let (n, range, exact) = match bounds {
            Some(((start, s), (e, end))) => (
                u64::try_from(end.saturating_sub(start)).unwrap_or(0),
                Some((start, end.saturating_sub(1).max(start))),
                start == s && e == end,
            ),
            None => (1, None, true),
        };
        let inner = Nest {
            combinations: outer.combinations.saturating_mul(n),
            exact: outer.exact && exact,
        };
        if nest.is_some() && inner.exact && inner.combinations > MAX_COMBINATIONS {
            self.refused.set(true);
        }
        // Değişken aynı adlı dış adı gölgeler; değeri bilinmiyorsa ad da
        // bilinmez.
        let hidden = env.remove(&f.var.text);
        if let Some(range) = range {
            env.insert(f.var.text.clone(), range);
        }
        let sum = self.block(f.body, Some(inner), env);
        env.remove(&f.var.text);
        if let Some(hidden) = hidden {
            env.insert(f.var.text.clone(), hidden);
        }
        if nest.is_none() && self.refused.replace(false) {
            return 0;
        }
        sum
    }

    fn weight(&self, root: Idx<Expr>, nest: Option<Nest>) -> u64 {
        let Some(nest) = nest else {
            return 0;
        };
        let mut nodes = 0u64;
        walk_expr(self.ast, root, |_| nodes += 1);
        nodes.div_ceil(3).saturating_mul(nest.combinations)
    }
}

/// Literalin, bilinen adın ve onların `+ - *`'inin aralığı.
fn value(ast: &SourceFile, e: Idx<Expr>, env: &Values) -> Option<(i128, i128)> {
    match &ast.exprs[e].kind {
        ExprKind::IntLit { value, .. } => {
            let v = i128::try_from(*value).ok()?;
            Some((v, v))
        }
        ExprKind::Path(p) if p.segments.len() == 1 => env.get(&p.segments[0].text).copied(),
        ExprKind::Binary { op, lhs, rhs } => {
            let (l, r) = (value(ast, *lhs, env)?, value(ast, *rhs, env)?);
            let apply: fn(i128, i128) -> Option<i128> = match op {
                BinOp::Add => i128::checked_add,
                BinOp::Sub => i128::checked_sub,
                BinOp::Mul => i128::checked_mul,
                _ => return None,
            };
            let ends = [
                apply(l.0, r.0)?,
                apply(l.0, r.1)?,
                apply(l.1, r.0)?,
                apply(l.1, r.1)?,
            ];
            Some((*ends.iter().min()?, *ends.iter().max()?))
        }
        _ => None,
    }
}
