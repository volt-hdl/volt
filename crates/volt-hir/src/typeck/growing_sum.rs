//! W2016'nın ikinci kapsamı (ADR-0200, #824): `+ - *`'nın **sonucu**
//! v0.2.0'da bugünkünden geniş olacak.
//!
//! İşlemin genişliği iki yanın ORTAK genişliğinden büyür (ADR-0025):
//! `a + b` (u8) 9 bittir, `c` ile 8'de buluşur, `a + b + c` yine 9 bittir.
//! 9 bitlik işlenen 9 bitlik işlemde kesilmez, `arith_cut` bir şey görmez;
//! yiten, sonucun eldesidir. v0.2.0'da sonuç geniş yanınkinden büyür
//! (ADR-0188 K1) ve 10 bittir.
//!
//! Büyüyecek işlem tiplenirken kaydedilir; bölgesinin gezisi
//! (`literal_tree::walk_region`) hesaplandığı genişliği ve okunuşunu
//! ([`ArmRead`]) getirir. Uyarının kuralı `arm_cut`'ınkidir: bağlam
//! hesaplanandan çok bit okumuyorsa ya da sonucun v0.2.0'daki değeri oraya
//! sığıyorsa, ve okuyan genişliğe bağlı değilse uyarı yoktur.
//!
//! Bir zincirde uyarı bir tanedir: kaybın olduğu en içteki işlem. Üstündeki
//! işlemler onun sonucunu taşır. İçinde başka bir geçiş uyarısı (W2015,
//! W2016, W2018, W2019) olan işlem de susar.

use volt_ast::op_width::is_bitwise;
use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan};

use super::arith_cut::is_arith;
use super::arm_cut::ArmRead;
use super::literal_tree::Walk;
use super::region::Context;
use super::width::{sign_prefix, MAX_INT_WIDTH};
use super::TypeChecker;

/// Sonucu büyüyecek bir `+ - *`.
#[derive(Debug, Clone, Copy)]
pub(super) struct GrowingSum {
    /// Bugünkü tipinin doğal genişliği.
    today: Context,
    /// Bölgesinin gezisi uğradı mı; uğradıysa fark görülebiliyor mu.
    seen: Option<bool>,
}

impl TypeChecker<'_, '_> {
    /// Tiplenen `expr` bir `+ - *` ise v0.2.0'daki genişliği; bugünkünden
    /// büyükse bölgesinin gezisini bekler.
    pub(super) fn note_growing_sum(&mut self, expr: Idx<Expr>) {
        self.cut_places.remove(&expr);
        self.growing_sums.remove(&expr);
        if self.in_const_item || self.rejected_nest {
            return;
        }
        let ExprKind::Binary {
            op: BinOp::Add | BinOp::Sub | BinOp::Mul,
            ..
        } = self.ast.exprs[expr].kind
        else {
            return;
        };
        // Trit aritmetiği büyümez; `t * x`'in içindeki `x` kendi kaydındadır.
        if self.is_trit_arith(expr) {
            return;
        }
        let ty = self.expr_types.get(&expr);
        let Some((signed, _, today)) = ty.and_then(|&t| self.types.int_range(t)) else {
            return;
        };
        self.uncut_widths.remove(&expr);
        let Some(next) = self.uncut_width(expr) else {
            return;
        };
        self.uncut_widths.insert(expr, next);
        if next > u32::from(today) {
            let today = Context {
                signed,
                width: u32::from(today),
            };
            self.growing_sums
                .insert(expr, GrowingSum { today, seen: None });
        }
    }

    /// İşlem `at`'ta hesaplanıyor: sonucunun fazla bitleri görülebiliyor mu.
    pub(super) fn settle_growing_sum(&mut self, sum: Idx<Expr>, at: Context, read: ArmRead) {
        if self.walk != Walk::Sums {
            return;
        }
        let Some(today) = self.growing_sums.get(&sum).map(|g| g.today) else {
            return;
        };
        // Yanında Trit çarpımı olan toplamın genişliğini ortak kural
        // vermez; üretici onu tipinin genişliğinde yalıtır (ADR-0145).
        let at = if self.natural_context(sum).is_none() {
            let written = self.width_beside_a_product(sum);
            at.narrowed_to(written.map_or(today.width, |w| w.min(today.width)))
        } else {
            at
        };
        let shows = read.bound || (read.bits > at.width && !self.fits_uncut(sum, at));
        if let Some(growing) = self.growing_sums.get_mut(&sum) {
            growing.seen = Some(shows);
        }
    }

    /// Trit çarpımı taşıyan `+ - *`'ların bugün yapıldığı genişliklerin en
    /// darı, tiplerininkinden darsa: bir yanı kaydırma, `~` ya da `as` olan
    /// işlem iki yanın ortak genişliğinde, öteki çarpmalar geniş çarpanın
    /// genişliğinde yapılır.
    fn width_beside_a_product(&self, sum: Idx<Expr>) -> Option<u32> {
        // Literalin kendi genişliği yok: öteki yanınki geçerlidir.
        let typed = |e| {
            let range = self.types.int_range(*self.expr_types.get(&e)?)?;
            Some(u32::from(range.2))
        };
        let isolated = |e: Idx<Expr>| {
            matches!(
                self.ast.exprs[e].kind,
                ExprKind::Cast { .. }
                    | ExprKind::Unary {
                        op: UnOp::BitNot,
                        ..
                    }
                    | ExprKind::Binary {
                        op: BinOp::Shl | BinOp::Shr,
                        ..
                    }
            )
        };
        let mut least: Option<u32> = None;
        volt_ast::visit::walk_expr(self.ast, sum, |e| {
            let ExprKind::Binary { op, lhs, rhs } = self.ast.exprs[e].kind else {
                return;
            };
            if !is_arith(op) || self.is_trit_arith(e) || !self.holds_trit_product(e) {
                return;
            }
            let sides = typed(lhs).into_iter().chain(typed(rhs));
            let width = if isolated(lhs) || isolated(rhs) {
                sides.min()
            } else if op == BinOp::Mul {
                sides.max()
            } else {
                None
            };
            least = least.into_iter().chain(width).min();
        });
        least
    }

    /// Doğal genişliği sorulamayan `region`'daki büyüyen toplamların bugünkü
    /// genişliklerinin en darı: hiçbiri daha dar yapılmaz.
    pub(super) fn least_sum_context(&self, region: Idx<Expr>) -> Option<Context> {
        let mut least: Option<Context> = None;
        volt_ast::visit::walk_expr(self.ast, region, |e| {
            if let Some(sum) = self.growing_sums.get(&e) {
                least = Some(least.map_or(sum.today, |l| l.narrowed_to(sum.today.width)));
            }
        });
        least
    }

    /// Fazla biti okunmayan toplamlar susar. Kalanlar sona bekler
    /// ([`Self::report_unread_sums`]): bölgenin kolları henüz gezilmedi,
    /// W2018 onların yerini sonra gösterebilir.
    pub(super) fn drop_unseen_sums(&mut self) {
        self.growing_sums
            .retain(|_, sum| sum.seen.take() != Some(false));
    }

    /// Bölgenin gezileri bitti: uğranan işlemlerden uyarı alacaklar.
    pub(super) fn report_growing_sums(&mut self, region: Idx<Expr>) {
        if self.growing_sums.is_empty() {
            return;
        }
        self.walk = Walk::Sums;
        self.report_sums_in(region, None);
        self.walk = Walk::Trees;
        self.growing_sums.retain(|_, g| g.seen.is_none());
    }

    /// `expr`'in içinde (kendisi de) bir geçiş uyarısı var mı; yoksa ve
    /// kaybı olan işlem buysa verir. `root`: zincirin farkı görülen en
    /// dıştaki işlemi.
    fn report_sums_in(&mut self, expr: Idx<Expr>, root: Option<Idx<Expr>>) -> bool {
        let growing = self
            .growing_sums
            .get(&expr)
            .copied()
            .filter(|g| g.seen == Some(true));
        let outer = root;
        let root = root.or(growing.map(|_| expr));
        let mut covered = self.cut_places.contains(&expr);
        for part in self.value_parts(expr) {
            covered |= self.report_sums_in(part, root);
        }
        let Some(growing) = growing.filter(|_| !covered) else {
            return covered;
        };
        // Değeri bugünkü genişliğe sığan toplam bir şey yitirmez; onu
        // görünür yapan üstündeki işlemdir. Üstünde öylesi yoksa değişen
        // kabuldür (E2031, E2009, E2001).
        if outer.is_some() && self.fits_uncut(expr, growing.today) {
            return false;
        }
        self.warn_growing_sum(expr, growing.today, root.unwrap_or(expr));
        true
    }

    /// Değeri `expr`'in değerine giren işlenenler ve kollar.
    fn value_parts(&self, expr: Idx<Expr>) -> Vec<Idx<Expr>> {
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if matches!(op, BinOp::Shl | BinOp::Shr) {
                return vec![*lhs];
            }
            let arith = matches!(
                op,
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
            );
            return if arith || is_bitwise(*op) {
                vec![*lhs, *rhs]
            } else {
                Vec::new()
            };
        }
        if let ExprKind::Unary {
            op: UnOp::Neg | UnOp::BitNot,
            operand,
        } = kind
        {
            return vec![*operand];
        }
        self.value_arms(expr)
    }

    /// Hiçbir gezinin uğramadığı işlemler, yazıldıkları sırayla: içinde
    /// uyarı olmayan alır.
    pub(super) fn report_unread_sums(&mut self) {
        let mut left: Vec<(Idx<Expr>, Context)> = self
            .growing_sums
            .drain()
            .map(|(e, g)| (e, g.today))
            .collect();
        left.sort_by_key(|&(e, _)| {
            let span = self.ast.exprs[e].span;
            (span.end, std::cmp::Reverse(span.start))
        });
        for (sum, today) in left {
            let mut covered = false;
            volt_ast::visit::walk_expr(self.ast, sum, |e| covered |= self.cut_places.contains(&e));
            if !covered {
                self.warn_growing_sum(sum, today, sum);
            }
        }
    }

    /// `sum`, sonucu `today` bitte kalan işlem; `root`, sonucunun girdiği
    /// zincirin en dıştaki işlemi.
    fn warn_growing_sum(&mut self, sum: Idx<Expr>, today: Context, root: Idx<Expr>) {
        let ast = self.ast;
        let ExprKind::Binary { op, .. } = &ast.exprs[sum].kind else {
            return;
        };
        self.cut_places.insert(sum);
        let (sym, p, width) = (op.symbol(), sign_prefix(today.signed), today.width);
        let next = self.uncut_width(sum).unwrap_or(width);
        let wide = self.uncut_width(root).unwrap_or(next).max(next);
        let message = lstr!(en: "the result of this '{sym}' is {width} bits wide: it grows from the width that its operands share; from v0.2.0 it grows from the wider operand and is {next} bits wide (#824)";
                            tr: "bu '{sym}' işleminin sonucu {width} bit: işlenenlerinin ortak genişliğinden büyüyor; v0.2.0'dan başlayarak geniş olan işlenenden büyüyecek ve {next} bit olacak (#824)");
        let help = if wide > MAX_INT_WIDTH {
            lstr!(en: "no integer type is {wide} bits wide yet (the widest is {MAX_INT_WIDTH}), so the result cannot be kept whole until the rule changes in v0.2.0; see issue #824";
                  tr: "henüz {wide} bit genişliğinde tam sayı tipi yok (en genişi {MAX_INT_WIDTH}); sonuç, kural v0.2.0'da değişene kadar bütünüyle tutulamıyor; bkz. issue #824")
        } else {
            let mut help = lstr!(en: "put the result of this '{sym}' in a 'let' with an explicit width: 'let v : {p}{wide} = …' computes it at {wide} bits and gives the v0.2.0 value now";
                                 tr: "bu '{sym}' işleminin sonucunu genişliği açık bir 'let'e alın: 'let v : {p}{wide} = …' onu {wide} bitte hesaplar ve v0.2.0'ın değerini bugünden verir");
            if root != sum {
                help.push_str(&lstr!(en: "; write 'as {p}{wide}' on the operands that 'v' then meets";
                                     tr: "; 'v'nin sonra buluştuğu işlenenlere 'as {p}{wide}' yazın"));
            }
            help
        };
        self.push_once(Diagnostic::warning(
            ErrorCode::W2016,
            message,
            LabeledSpan::primary(
                ast.exprs[sum].span,
                lstr!(en: "{width} bits today, {next} bits from v0.2.0";
                      tr: "bugün {width} bit, v0.2.0'dan başlayarak {next} bit"),
            ),
            help,
        ));
    }
}
