//! Literal ağacı (#793, ADR-0197): soneksiz literallerden kurulan ağacın
//! değeri, yazıldığı bağlama sığmıyorsa ve kesilen bitleri okunuyorsa
//! E2010 (Trit bağlamında E2011).
//!
//! Değerin kendisi olan ağaç (hedef, kol, port, argüman) yazıldığı yerde
//! denetlenir (`check`). Bir işlemin literal işleneni olan ağaç
//! (`check_operand`) sığmıyorsa **bekler**: kesilen bitin okunup
//! okunmadığını işlemin içinde bulunduğu bölgenin kökü bilir. Kökten inen
//! gezi ([`TypeChecker::read_region`]) her işlemin hesaplandığı genişliği
//! (`region`, üreticiyle ortak kural) ve sonucun kaç bitinin okunduğunu
//! izler; ağacı ya bildirir ya bırakır. Hiçbir gezinin uğramadığı ağaç
//! bildirilir (Karar 7): sınıflandırılmamış bir bağlam yanlış donanım değil,
//! bir ileti verir.

use std::collections::BTreeSet;

use volt_ast::op_width::{is_arith, is_bitwise, WidthRange};
use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan};
use volt_span::Span;

use super::arm_cut::{ArmRead, CastRead};
use super::literal_fold::literal_op;
use super::region::Context;
use super::TypeChecker;
use crate::ty::{Ty, TypeId};

/// Tek tek denetlenen değerlerin üst sınırı; aşan ağacın aralığına bakılır
/// ([`TypeChecker::value_range`]).
const MAX_VALUES: usize = 256;

/// Değer aralığı, iki ucu dahil.
type Range = (i128, i128);

/// Değerleri verilemeyen ifade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TreeFault {
    /// Literal ağacı değil ya da başka bir tanının konusu (kaydırma E2005,
    /// sıfıra bölme E2023).
    NotATree,
    /// `i128` taşması.
    Overflow,
    /// [`MAX_VALUES`] aşıldı.
    TooMany,
}

/// Ağacın bir değeri: kesin olanı ve her `~`'nin sonucu bağlamında
/// kesilseydi çıkacak olan (hesaplanamıyorsa `None`). İkisi ayrılıyorsa
/// `~`'nin bağlama sığmayan bitleri ağacın sonucundadır.
type TreeValue = (i128, Option<i128>);

/// Bir bölgenin gezisi ve neyi sonuçlandırdığı. Geziler birbirinin
/// sonucunu değiştirmez; her biri işi varsa yapılır.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Walk {
    /// Büyüyecek toplamlar (W2016, `growing_sum`).
    Sums,
    /// Bu bölgenin kesilen bit işlemi işlenenleri (W2019, `bitwise_cut`).
    Operands(Idx<Expr>),
    /// Kesilen kollar (W2018, `arm_cut`).
    Arms,
    /// Bekleyen literal ağaçları (E2010); gezi yokken de geçerlidir.
    Trees,
}

impl Walk {
    /// Bit işlemlerinin kesmesi de kalkmış sayılıyor mu.
    pub(super) fn sees_operands(self) -> bool {
        matches!(self, Walk::Sums | Walk::Operands(_))
    }
}

/// Kesilen bitlerinin okunup okunmadığı henüz bilinmeyen ağaç.
#[derive(Debug, Clone, Copy)]
pub(super) struct WaitingTree {
    /// Uyarlandığı tip.
    expected: TypeId,
    /// Değeri o tipe sığmıyor. Değilse yalnız içindeki bir `~`'nin kesilen
    /// bitleri sonucundadır (`-(~300)`).
    unfit: bool,
}

/// Bir sonucun okunan bitleri.
#[derive(Debug, Clone, Copy)]
struct Read {
    /// Alttan kaç bit; `u32::MAX`: değerin tamamı.
    bits: u32,
    /// Değeri işleyen yer (karşılaştırma, `/`, `%`, `>>`, seçim). Genişleten
    /// bir hedef ya da `as` öyle değildir: işaretsiz çıkarmanın orada
    /// sarması #117'dir, ağacın kesilmesi değil.
    exact: bool,
    /// Okuyan ifade.
    by: Span,
    /// Kesilen kollar için okunuşu (W2018, `arm_cut`): ağacın sınırlarını
    /// (`exact`, `~`, `&`) izlemez.
    arms: ArmRead,
}

impl Read {
    /// `region`'un değerinin tamamı okunuyor; `bound`: okuyan onun
    /// genişliğine de bağlı.
    fn whole(by: Span, region: Idx<Expr>, bound: bool) -> Self {
        Read {
            bits: u32::MAX,
            exact: true,
            by,
            arms: ArmRead::new(region, u32::MAX, bound),
        }
    }

    /// `region`'un değeri `bits` bitlik bir hedefe yazılıyor.
    fn written(by: Span, region: Idx<Expr>, bits: u32, bound: bool) -> Self {
        Read {
            exact: false,
            arms: ArmRead::new(region, bits, bound),
            ..Self::whole(by, region, bound).low(bits)
        }
    }

    /// Kolların okunuşu `region`'dan başlar.
    fn in_region(mut self, region: Idx<Expr>) -> Self {
        self.arms.top = region;
        self
    }

    fn low(self, bits: u32) -> Self {
        Read {
            bits: self.bits.min(bits),
            ..self
        }
    }
}

impl TypeChecker<'_, '_> {
    /// `expr` literal ağacı mı (ADR-0197 Karar 1); değeri sorulmaz.
    pub(super) fn is_literal_tree(&self, expr: Idx<Expr>) -> bool {
        self.is_tree_of(expr, |op| {
            is_arith(op) || is_bitwise(op) || matches!(op, BinOp::Shl | BinOp::Shr)
        })
    }

    /// Yaprakları literal, ikili işlemleri `joins`'in kabul ettikleri mi.
    fn is_tree_of(&self, expr: Idx<Expr>, joins: fn(BinOp) -> bool) -> bool {
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            return joins(*op) && self.is_tree_of(*lhs, joins) && self.is_tree_of(*rhs, joins);
        }
        if let ExprKind::Unary { op, operand } = kind {
            return *op != UnOp::Not && self.is_tree_of(*operand, joins);
        }
        let arms = self.value_arms(expr);
        if !arms.is_empty() {
            return arms.into_iter().all(|a| self.is_tree_of(a, joins));
        }
        self.is_literal_expr(expr)
    }

    /// Literal ağacının alabileceği değerler, i128'de kesin; `~` `at`
    /// bağlamında (Karar 4): işaretsizde `2^N - 1 - x`, işaretlide `-1 - x`.
    /// Döngü değişkeni bu yinelemenin değeridir.
    pub(super) fn literal_values(
        &self,
        expr: Idx<Expr>,
        at: Context,
    ) -> Result<BTreeSet<i128>, TreeFault> {
        let values = self.listed_values(expr, at)?;
        Ok(values.into_iter().map(|(exact, _)| exact).collect())
    }

    /// Biçim girişte bir kez sorulur: çok değerli ya da taşan bir parça,
    /// yanındaki adın ağacı literal olmaktan çıkardığını gizleyemez.
    fn listed_values(
        &self,
        expr: Idx<Expr>,
        at: Context,
    ) -> Result<BTreeSet<TreeValue>, TreeFault> {
        if !self.is_tree_of(expr, |op| is_arith(op) || is_bitwise(op)) {
            return Err(TreeFault::NotATree);
        }
        self.tree_values(expr, at)
    }

    /// Ağaçtaki bir `~`'nin `at`'a sığmayan bitleri ağacın sonucunda mı:
    /// `-(~300)`'de öyle, `~300 & 255`'te değil. Değerleri listelenemeyen
    /// ağaçta sığmayan bir `~` olması yeter (Karar 7). İşaretli bağlamda
    /// `~x` her genişlikte -1 - x'tir, bağlamın genişliği onu kesmez.
    fn shows_cut_inversion(&self, expr: Idx<Expr>, at: Context) -> bool {
        if at.signed {
            return false;
        }
        match self.listed_values(expr, at) {
            Ok(values) => values.iter().any(|&(exact, cut)| cut != Some(exact)),
            Err(TreeFault::NotATree) => false,
            Err(TreeFault::Overflow | TreeFault::TooMany) => {
                self.unfit_inversion(expr, at).is_some()
            }
        }
    }

    /// Ağacın değeri `at`'a sığmayan bir `~`'si.
    fn unfit_inversion(&self, tree: Idx<Expr>, at: Context) -> Option<Idx<Expr>> {
        let mut found = None;
        volt_ast::visit::walk_expr(self.ast, tree, |e| {
            let inverts = matches!(
                self.ast.exprs[e].kind,
                ExprKind::Unary {
                    op: UnOp::BitNot,
                    ..
                }
            );
            if found.is_none() && inverts {
                let held = self
                    .value_range(e, at, Some(at))
                    .is_some_and(|(min, max)| at.holds(min) && at.holds(max));
                found = (!held).then_some(e);
            }
        });
        found
    }

    /// Biçimi sorulmuş ağacın değerleri.
    fn tree_values(&self, expr: Idx<Expr>, at: Context) -> Result<BTreeSet<TreeValue>, TreeFault> {
        if let Some((negative, magnitude)) = self.literal_sign_mag(expr) {
            // 2^127 ve üstü i128'in en büyük değeriyle temsil edilir: ikisi
            // de 126 bit ve altında sığmaz.
            let v = i128::try_from(magnitude).unwrap_or(i128::MAX);
            let v = if negative { -v } else { v };
            return Ok(BTreeSet::from([(v, Some(v))]));
        }
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Unary { op, operand } = kind {
            return self
                .tree_values(*operand, at)?
                .into_iter()
                .map(|(exact, cut)| {
                    if *op == UnOp::Neg {
                        let exact = exact.checked_neg().ok_or(TreeFault::Overflow)?;
                        Ok((exact, cut.and_then(i128::checked_neg)))
                    } else {
                        Ok((at.inverted(exact), cut.map(|v| at.cut(at.inverted(v)))))
                    }
                })
                .collect();
        }
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            let l = self.tree_values(*lhs, at)?;
            let r = self.tree_values(*rhs, at)?;
            if matches!(op, BinOp::Div | BinOp::Rem) && r.iter().any(|v| v.0 == 0) {
                return Err(TreeFault::NotATree);
            }
            let values = l
                .iter()
                .flat_map(|&a| r.iter().map(move |&b| (a, b)))
                .map(|(a, b)| {
                    let exact = tree_op(*op, a.0, b.0).ok_or(TreeFault::Overflow)?;
                    let cut = a.1.zip(b.1).and_then(|(a, b)| tree_op(*op, a, b));
                    Ok((exact, cut))
                })
                .collect::<Result<BTreeSet<TreeValue>, TreeFault>>()?;
            return listed(values);
        }
        let arms = self.value_arms(expr);
        if arms.is_empty() {
            return Err(TreeFault::NotATree);
        }
        let mut values = BTreeSet::new();
        for arm in arms {
            values.extend(self.tree_values(arm, at)?);
        }
        listed(values)
    }

    /// `expected`'ın ağaca verdiği bağlam: tam sayının üst ucu, Trit 2 bit
    /// işaretli (kümesi `tree_fits`'te).
    fn tree_context(&self, expected: TypeId) -> Option<Context> {
        if matches!(self.types.ty(expected), Ty::Trit) {
            return Some(Context {
                signed: true,
                width: 2,
            });
        }
        let (signed, _, hi) = self.types.int_range(expected)?;
        Some(Context {
            signed,
            width: u32::from(hi),
        })
    }

    fn tree_fits(&self, expected: TypeId, at: Context, value: i128) -> bool {
        at.holds(value) && (value != -2 || !matches!(self.types.ty(expected), Ty::Trit))
    }

    /// `expr`'in değeri `expected`'a sığmayan bir literal ağacı mı. Yalnız
    /// `+ - * / %` ve `-`'den kurulan ifadeyi `check_literal_expr` ve
    /// `check_int_lit` denetler.
    fn is_unfit_tree(&self, expr: Idx<Expr>, expected: TypeId) -> bool {
        if self.in_const_item || self.is_literal_expr(expr) {
            return false;
        }
        // Trit'te `~` tanımsızdır: E2003'ü `check_literal_bit_not` verdi.
        if matches!(self.types.ty(expected), Ty::Trit) && self.literal_bit_not(expr).is_some() {
            return false;
        }
        let Some(at) = self.tree_context(expected) else {
            return false;
        };
        match self.literal_values(expr, at) {
            Ok(values) => !values.iter().all(|&v| self.tree_fits(expected, at, v)),
            Err(TreeFault::NotATree) => false,
            Err(TreeFault::Overflow) => true,
            Err(TreeFault::TooMany) => self.unfit_bound(expr, expected, at).is_some(),
        }
    }

    /// Çok değerli ağacın aralığının sığmayan ucu; aralık bilinmiyorsa
    /// `i128`'in ucu (Karar 7).
    fn unfit_bound(&self, expr: Idx<Expr>, expected: TypeId, at: Context) -> Option<i128> {
        let (min, max) = self
            .value_range(expr, at, Some(at))
            .unwrap_or((i128::MIN, i128::MAX));
        [max, min]
            .into_iter()
            .find(|&v| !self.tree_fits(expected, at, v))
    }

    /// `at`'ta yapılan işlemin literal işleneni olan ağacın `~`'sinin
    /// hesaplandığı bağlam: öteki işlenenin tipi (Karar 2); esnekse
    /// (ADR-0025) işlemin genişliğinin aralıktaki karşılığı. `(a + b) / ~1`
    /// (u8 hedef) 8 bitte bölünür ve `~1` 254'tür.
    pub(super) fn tree_written_at(&self, tree: Idx<Expr>, at: Context) -> Option<Context> {
        let own = self.literal_contexts.get(&tree)?;
        Some(Context {
            signed: own.signed,
            width: at.width.clamp(own.lo, own.hi),
        })
    }

    /// Bir işlemin literal işleneni `expected`'a uyarlandı: sığmıyorsa
    /// bölgesinin gezisini bekler. Trit aritmetiği işleneninin her bitini
    /// okur.
    pub(super) fn note_literal_operand(&mut self, expr: Idx<Expr>, expected: TypeId) {
        let Some(at) = self.tree_context(expected) else {
            return;
        };
        let lo = self
            .types
            .int_range(expected)
            .map_or(at.width, |(_, lo, _)| u32::from(lo));
        self.literal_contexts.insert(
            expr,
            WidthRange {
                signed: at.signed,
                lo,
                hi: at.width,
            },
        );
        if self.in_const_item {
            return;
        }
        let unfit = self.is_unfit_tree(expr, expected);
        if unfit && matches!(self.types.ty(expected), Ty::Trit) {
            self.report_unfit_tree(expr, expected, None);
        } else if unfit || self.shows_cut_inversion(expr, at) {
            self.waiting_trees
                .insert(expr, WaitingTree { expected, unfit });
        }
    }

    /// Ağaç `expected` tipindeki değerin kendisi (Karar 5). Kollar kendi
    /// `check`'lerinde denetlendi.
    pub(super) fn check_literal_tree_value(&mut self, expr: Idx<Expr>, expected: TypeId) {
        if self.value_arms(expr).is_empty() && self.is_unfit_tree(expr, expected) {
            self.report_unfit_tree(expr, expected, None);
        }
    }

    /// Gezilmeyen ağaçlar (Karar 7). Başka bir hata varsa söylenmez:
    /// derleme zaten durur ve hatalı ifadenin bölgesi gezilmemiştir.
    pub(super) fn report_unread_trees(&mut self) {
        if self.waiting_trees.is_empty() {
            return;
        }
        let mut left: Vec<(Idx<Expr>, WaitingTree)> = self.waiting_trees.drain().collect();
        if self.diagnostics.iter().any(|d| !d.code.is_warning()) {
            return;
        }
        left.sort_by_key(|&(e, _)| self.ast.exprs[e].span.start);
        for (tree, waiting) in left {
            self.report_unfit_tree(tree, waiting.expected, None);
        }
    }

    // ═══ Bölgenin gezisi ══════════════════════════════════════════

    /// Gezilecek bir ağaç, kesilen kol ya da kesilen işlenen yok.
    fn nothing_waits(&self) -> bool {
        self.waiting_trees.is_empty()
            && self.cut_selects.is_empty()
            && self.cut_operands.is_empty()
            && self.growing_sums.is_empty()
    }

    /// Hedefe yazılan ifade: hedefin genişliği kadar biti okunur.
    pub(super) fn read_target(&mut self, expr: Idx<Expr>, target: Context, arm: bool) {
        if self.nothing_waits() {
            return;
        }
        let read = Read::written(self.ast.exprs[expr].span, expr, target.width, false);
        let (e, at, isolated) = self.target_region(expr, target, arm);
        self.walk_region(e, at, read, isolated);
    }

    /// Kendi doğal genişliğinde tam değeriyle okunan ifade.
    pub(super) fn read_whole(&mut self, expr: Idx<Expr>, by: Idx<Expr>, bound: bool) {
        if self.nothing_waits() {
            return;
        }
        if let Some(at) = self.natural_context(expr) {
            let read = Read::whole(self.ast.exprs[by].span, expr, bound);
            self.walk_region(expr, at, read, false);
        }
    }

    /// Kendi doğal genişliğinin üstünde biti olmayan okuma: seçim ve
    /// `trunc`. Kesilen bit sonuca ulaşmaz (Karar 6).
    pub(super) fn read_within(&mut self, expr: Idx<Expr>, bound: bool) {
        if self.nothing_waits() {
            return;
        }
        if let Some(at) = self.natural_context(expr) {
            let mut read = Read::whole(self.ast.exprs[expr].span, expr, bound).low(at.width);
            read.arms = read.arms.low(at.width);
            self.walk_region(expr, at, read, false);
        }
    }

    /// `inner as T`: T'nin genişliği kadar biti okunur.
    pub(super) fn read_cast(&mut self, cast: Idx<Expr>, inner: Idx<Expr>) {
        if self.nothing_waits() {
            return;
        }
        let target = self
            .expr_types
            .get(&cast)
            .and_then(|&t| self.types.width_of(t));
        let Some(bits) = target.map(u32::from) else {
            self.read_whole(inner, cast, true);
            return;
        };
        let to = Context {
            signed: false,
            width: bits,
        };
        // `bits<N>` ve `bool` kaynağın genişliğini ister (E2009).
        let bound = self
            .expr_types
            .get(&cast)
            .is_none_or(|&t| self.types.int_range(t).is_none());
        if let Some(at) = self.cast_operand_context(inner, to) {
            let mut read = Read::written(self.ast.exprs[cast].span, inner, bits, bound);
            read.arms.cast = Some(CastRead {
                bits,
                written: self.cast_source_bits(inner, at.width, bits),
            });
            self.walk_region(inner, at, read, false);
        } else {
            // Geniş bir Trit çarpımının yanında dar bir işlenen: doğal
            // genişlik sorulamaz, `as` bölgeyi yine keser (#825).
            let mut read = Read::written(self.ast.exprs[cast].span, inner, bits, bound);
            for (walk, own) in [
                (Walk::Sums, self.least_sum_context(inner)),
                (Walk::Operands(inner), self.least_cut_context(inner)),
            ] {
                let Some(own) = own else { continue };
                read.arms.cast = Some(CastRead {
                    bits,
                    written: own.width,
                });
                self.walk_as(walk, inner, own, read, false);
            }
            self.drop_unseen_sums();
        }
    }

    pub(super) fn read_comparison(&mut self, expr: Idx<Expr>, lhs: Idx<Expr>, rhs: Idx<Expr>) {
        if self.nothing_waits() {
            return;
        }
        if let Some(at) = self.comparison_context(lhs, rhs) {
            let by = self.ast.exprs[expr].span;
            // Sabit yan karşısının genişliğine uyar; başkasıyla genişlikler
            // eşit olmalı (E2031).
            let known = |me: &Self, e| me.is_constant_tree(e) || me.is_literal_tree(e);
            let (l, r) = (!known(self, rhs), !known(self, lhs));
            self.walk_region(lhs, at, Read::whole(by, lhs, l), false);
            self.walk_region(rhs, at, Read::whole(by, rhs, r), false);
        }
    }

    /// Bölge her iş için ayrı gezilir ([`Walk`]). Sıra önemlidir: bir gezi,
    /// sonuçlandırdığı kayıtları siler, öncekiler onları görür. Büyüyen
    /// toplamların uyarısı ötekilerden sonra gelir, onların yerlerine bakar.
    fn walk_region(&mut self, expr: Idx<Expr>, at: Context, read: Read, isolated: bool) {
        for (wanted, kind) in [
            (!self.growing_sums.is_empty(), Walk::Sums),
            (!self.cut_operands.is_empty(), Walk::Operands(expr)),
            (!self.cut_selects.is_empty(), Walk::Arms),
            (!self.waiting_trees.is_empty(), Walk::Trees),
        ] {
            if wanted {
                self.walk_as(kind, expr, at, read, isolated);
            }
        }
        self.report_growing_sums(expr);
    }

    fn walk_as(&mut self, kind: Walk, expr: Idx<Expr>, at: Context, read: Read, isolated: bool) {
        self.walk = kind;
        if isolated {
            self.read_operation(expr, at, read);
        } else {
            self.read_region(expr, at, read);
        }
        self.walk = Walk::Trees;
    }

    fn read_region(&mut self, expr: Idx<Expr>, outer: Context, read: Read) {
        if let Some((side, own)) = self.trit_product(expr) {
            // Çarpım kendi genişliğinde sarar.
            let mut read = read.in_region(side);
            read.arms.bound |= read.arms.bits > own.width;
            self.read_region(side, own, read);
            return;
        }
        let at = self.isolated(expr, outer);
        let read = if at == outer {
            read
        } else {
            read.in_region(expr)
        };
        self.read_operation(expr, at, read);
    }

    /// `expr`'in işlemi `ctx` bağlamında yapılıyor (yalıtım uygulandı).
    fn read_operation(&mut self, expr: Idx<Expr>, ctx: Context, read: Read) {
        if self.settle_tree(expr, ctx, read) {
            return;
        }
        let ast = self.ast;
        let kind = &ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if matches!(op, BinOp::Shl | BinOp::Shr) {
                self.read_shift(expr, *op, *lhs, *rhs, read);
            } else if matches!(op, BinOp::Div | BinOp::Rem) {
                let at = self.operation_context(expr, ctx);
                let [mut l, mut r] = self.read_division(expr, [*lhs, *rhs], at, read.arms);
                if self.walk == Walk::Sums {
                    l = self.read_cut_division_operand(*lhs, at, l);
                    r = self.read_cut_division_operand(*rhs, at, r);
                }
                let whole = Read::whole(ast.exprs[expr].span, expr, false);
                self.read_region(*lhs, at, Read { arms: l, ..whole });
                self.read_region(*rhs, at, Read { arms: r, ..whole });
            } else if is_arith(*op) || is_bitwise(*op) {
                let at = self.operation_context(expr, ctx);
                let mut arms = self.read_arms(expr, at, read.arms);
                arms.bound = arms.bound || self.leans_on_the_target(*lhs, *rhs, at);
                self.settle_cut_operand(expr, at, read.arms);
                self.settle_growing_sum(expr, at, read.arms);
                // İşaretsiz çıkarma kendi genişliğinde ödünçle sarar (#117):
                // değeri mod 2^N'dir, genişleten okuma da onu görür.
                let read = if *op == BinOp::Sub && !at.signed && !read.exact {
                    read.low(at.width)
                } else {
                    read
                };
                let inner = self.read_modular(expr, at, read);
                // İşaretsiz `&`: öteki yanın tutmadığı bit sonuca ulaşmaz.
                let masked = |me: &Self, other: Idx<Expr>| {
                    if *op == BinOp::BitAnd && !at.signed {
                        inner.low(me.mask_width(other, at))
                    } else {
                        inner
                    }
                };
                let (mut l, mut r) = (masked(self, *rhs), masked(self, *lhs));
                (l.arms, r.arms) = (arms, arms);
                if *op == BinOp::BitAnd && !at.signed {
                    l.arms = arms.low(self.uncut_mask(*rhs));
                    r.arms = arms.low(self.uncut_mask(*lhs));
                }
                self.read_region(*lhs, at, l);
                self.read_region(*rhs, at, r);
            }
        } else if let ExprKind::Unary { op, operand } = kind {
            let at = match op {
                UnOp::Not => return,
                UnOp::BitNot => self.inverted_context(*operand, ctx),
                UnOp::Neg => ctx,
            };
            // `~x` x'in genişliğinde kalır: daha geniş okuma x'in kesilmemiş
            // olmasını ister.
            let exact = read.exact || (*op == UnOp::BitNot && read.bits > at.width);
            let mut inner = self.read_modular(expr, at, Read { exact, ..read });
            inner.arms = if *op == UnOp::BitNot {
                // İşaretsiz `~x`'in değeri x'in genişliğine bağlıdır.
                let mut arms = self.read_arms(*operand, at, read.arms);
                arms.bound |= !at.signed && read.arms.bits > at.width;
                arms.top = *operand;
                arms
            } else {
                let mut arms = self.read_arms(expr, at, read.arms);
                arms.bound |= *op == UnOp::Neg && self.negation_must_fit(expr, read.arms);
                arms
            };
            self.read_region(*operand, at, inner);
        } else {
            self.settle_cut_arms(expr, ctx, read.arms);
            for arm in self.value_arms(expr) {
                self.read_region(arm, ctx, read);
            }
        }
    }

    /// Alt bitleri işlenenlerinin alt bitlerinden gelen işlem `at`'ta
    /// yapılıyor. Üstündeki bitler değer olarak okunuyorsa sonuç kesilmemiş
    /// olmalı: değilse içindeki sığmayan ağaçlar bildirilir. İşlenenlerin
    /// okunan bitlerini verir.
    fn read_modular(&mut self, expr: Idx<Expr>, at: Context, read: Read) -> Read {
        if read.bits <= at.width {
            return read;
        }
        if self.walk == Walk::Trees && !self.holds_every_value(expr, at) {
            let mut trees = Vec::new();
            self.carried_trees(expr, at, &mut trees);
            for tree in trees {
                if let Some(waiting) = self.waiting_trees.remove(&tree) {
                    self.report_unfit_tree(tree, waiting.expected, Some(read.by));
                }
            }
        }
        read.low(at.width)
    }

    /// Kaydırmanın sol işleneni doğal genişliğinde hesaplanır; `>> k`
    /// sonucun okunan her biti için `k` bit yukarısını okur.
    fn read_shift(
        &mut self,
        expr: Idx<Expr>,
        op: BinOp,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
        read: Read,
    ) {
        let least = || match self.walk {
            Walk::Sums => self.least_sum_context(lhs),
            Walk::Operands(_) => self.least_cut_context(lhs),
            Walk::Arms | Walk::Trees => None,
        };
        let Some(at) = self.natural_context(lhs).or_else(least) else {
            return;
        };
        let shift = self
            .constant_value(rhs)
            .and_then(|v| v.first().copied())
            .and_then(|k| u32::try_from(k).ok())
            .unwrap_or(u32::MAX);
        let bits = if op == BinOp::Shl {
            read.bits
        } else {
            read.bits.saturating_add(shift)
        };
        let mut lhs_read = Read::whole(self.ast.exprs[expr].span, lhs, read.arms.bound);
        lhs_read.bits = bits;
        if op == BinOp::Shl {
            // `<<` sol işlenenin genişliğinden taşan biti düşürür.
            lhs_read.arms.bound |= read.arms.bits > at.width;
            lhs_read.arms.bits = read.arms.bits;
        } else {
            lhs_read.arms.bits = read.arms.bits.saturating_add(shift);
        }
        // `as` her genişliği kabul eder: kaynağındaki kaydırmaya hedef yoktur.
        lhs_read.arms.target = if read.arms.cast.is_some() {
            lhs_read.arms.bits
        } else {
            read.arms.target
        };
        self.read_region(lhs, at, lhs_read);
    }

    /// Bekleyen ağaç `at`'ta yazılıyor: kesilen biti okunuyorsa E2010.
    /// Bekleyen bir ağaç mıydı.
    fn settle_tree(&mut self, tree: Idx<Expr>, at: Context, read: Read) -> bool {
        if self.walk != Walk::Trees {
            return self.waiting_trees.contains_key(&tree);
        }
        let Some(WaitingTree { expected, unfit }) = self.waiting_trees.remove(&tree) else {
            return false;
        };
        let cut = unfit && read.bits > at.width && !self.holds_every_value(tree, at);
        // İşaretsiz `~x` ağacın kendi bağlamında tanımlıdır; ondan geniş bir
        // işlemde de x oraya sığmalı (Karar 5).
        let own = self.tree_written_at(tree, at).unwrap_or(at);
        let widened = at.width.min(read.bits) > own.width && self.shows_cut_inversion(tree, own);
        if cut || widened {
            self.report_unfit_tree(tree, expected, Some(read.by));
        }
        true
    }

    /// `expr`'in sonucuna sığmayan değeriyle giren ağaçlar: işaretsiz
    /// `&`'nin dar yanı ötekinin üst bitlerini düşürür.
    fn carried_trees(&self, expr: Idx<Expr>, at: Context, out: &mut Vec<Idx<Expr>>) {
        if self.waits_unfit(expr) {
            out.push(expr);
            return;
        }
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            let modular = matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul) || is_bitwise(*op);
            let masked = *op == BinOp::BitAnd && !at.signed;
            if !modular || (masked && self.holds_every_value(expr, at)) {
                return;
            }
            self.carried_trees(*lhs, at, out);
            self.carried_trees(*rhs, at, out);
        } else if let ExprKind::Unary { operand, .. } = kind {
            self.carried_trees(*operand, at, out);
        } else {
            for arm in self.value_arms(expr) {
                self.carried_trees(arm, at, out);
            }
        }
    }

    /// `expr`'in alabileceği bütün değerler `at`'a sığıyor mu: sığıyorsa
    /// kesilen bit yoktur (Karar 5). Aralık bilinmiyorsa hayır (Karar 7).
    fn holds_every_value(&self, expr: Idx<Expr>, at: Context) -> bool {
        self.value_range(expr, at, None)
            .is_some_and(|(min, max)| at.holds(min) && at.holds(max))
    }

    /// İşaretsiz `&`'nin `other` yanının geçirdiği bit sayısı.
    fn mask_width(&self, other: Idx<Expr>, at: Context) -> u32 {
        self.value_range(other, at, None)
            .filter(|&(min, _)| min >= 0)
            .map_or(u32::MAX, |(_, max)| signed_width(max) - 1)
    }

    /// `at` bağlamındaki `expr`'in kesilmemiş değerlerini içeren aralık
    /// (daha geniş olabilir, dar olamaz). Değeri bilinmeyen işlenen tipinin
    /// bütün aralığını alır; `i128` taşması ve onun tutmadığı tip `None`.
    /// `tree`: içinde bulunulan ağacın `~`'sinin bağlamı.
    pub(super) fn value_range(
        &self,
        expr: Idx<Expr>,
        at: Context,
        tree: Option<Context>,
    ) -> Option<Range> {
        let tree = self.tree_written_at(expr, at).or(tree);
        match self.literal_values(expr, tree.unwrap_or(at)) {
            Ok(values) => return Some((*values.first()?, *values.last()?)),
            Err(TreeFault::TooMany) => return self.operation_range(expr, at, tree),
            Err(TreeFault::Overflow) => return None,
            Err(TreeFault::NotATree) => {}
        }
        // Sığmayan ağaç taşımayan işlem, sonucu doğal genişliğine
        // sığmıyorsa orada sarar (#117): değeri o genişliğin değeridir.
        let raw = self.operation_range(expr, at, tree);
        if self.carries_unfit_tree(expr) {
            return raw;
        }
        let own = self.natural_context(expr)?;
        raw.filter(|&(min, max)| own.holds(min) && own.holds(max))
            .or_else(|| own.range())
    }

    /// İşlemin aralığı işlenenlerininkinden; işlem değilse tipinin aralığı.
    fn operation_range(
        &self,
        expr: Idx<Expr>,
        at: Context,
        tree: Option<Context>,
    ) -> Option<Range> {
        if let Some((side, own)) = self.trit_product(expr) {
            let (min, max) = self.value_range(side, own, tree)?;
            let far = max.max(min.checked_neg()?).max(0);
            return Some((-far, far));
        }
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if is_arith(*op) || is_bitwise(*op) {
                let l = self.value_range(*lhs, at, tree)?;
                let r = self.value_range(*rhs, at, tree)?;
                return if matches!(op, BinOp::Div | BinOp::Rem) {
                    // Bölme `at`'a kesilmiş işlenenlerini böler; ağacın
                    // içindeki bölmenin değeri kesindir (Karar 3).
                    let kept = |side: Range| {
                        if self.is_literal_tree(expr) {
                            Some(side)
                        } else {
                            at.kept(side)
                        }
                    };
                    division_range(*op, kept(l)?, kept(r)?)
                } else {
                    combined_range(*op, l, r)
                };
            }
        } else if let ExprKind::Unary { op, operand } = kind {
            if *op == UnOp::Neg {
                let (min, max) = self.value_range(*operand, at, tree)?;
                return Some((max.checked_neg()?, min.checked_neg()?));
            }
            if *op == UnOp::BitNot {
                let inner = tree.unwrap_or_else(|| self.inverted_context(*operand, at));
                if !inner.signed && inner.range().is_none() {
                    return None;
                }
                let (min, max) = self.value_range(*operand, inner, tree)?;
                return Some((inner.inverted(max), inner.inverted(min)));
            }
        }
        let arms = self.value_arms(expr);
        if arms.is_empty() {
            return self.natural_context(expr)?.range();
        }
        let ranges: Option<Vec<Range>> = arms
            .into_iter()
            .map(|a| self.value_range(a, at, tree))
            .collect();
        ranges?
            .into_iter()
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    fn waits_unfit(&self, expr: Idx<Expr>) -> bool {
        self.waiting_trees.get(&expr).is_some_and(|w| w.unfit)
    }

    fn carries_unfit_tree(&self, expr: Idx<Expr>) -> bool {
        let mut carries = false;
        volt_ast::visit::walk_expr(self.ast, expr, |e| {
            carries |= self.waits_unfit(e);
        });
        carries
    }

    // ═══ Tanı ═════════════════════════════════════════════════════

    /// Sığmayan ağacın tanısı, sığmayan kolun yerinde; `by`: kesilen biti
    /// okuyan ifade.
    fn report_unfit_tree(&mut self, tree: Idx<Expr>, expected: TypeId, by: Option<Span>) {
        let arms = self.value_arms(tree);
        if !arms.is_empty() {
            for arm in arms {
                self.report_unfit_tree(arm, expected, by);
            }
            return;
        }
        let Some(at) = self.tree_context(expected) else {
            return;
        };
        let span = self.ast.exprs[tree].span;
        let diag = match self.literal_values(tree, at) {
            Ok(values) => {
                let Some(&value) = values.iter().find(|&&v| !self.tree_fits(expected, at, v))
                else {
                    self.report_cut_inversion(tree, expected, at, by);
                    return;
                };
                let Some((min, max)) = self.literal_range(expected) else {
                    return;
                };
                self.literal_out_of_range(value, expected, min, max, span)
            }
            Err(TreeFault::NotATree) => return,
            Err(TreeFault::Overflow) => self.literal_overflow_128(span),
            Err(TreeFault::TooMany) => {
                let Some(bound) = self.unfit_bound(tree, expected, at) else {
                    self.report_cut_inversion(tree, expected, at, by);
                    return;
                };
                let Some((min, max)) = self.literal_range(expected) else {
                    return;
                };
                let shown = self.show(expected);
                Diagnostic::error(
                    ErrorCode::E2010,
                    lstr!(en: "the values of this literal expression range up to {bound}, which does not fit in type {shown} ({min}..={max})"; tr: "bu literal ifadesinin değerleri {bound}'e kadar uzanıyor, {shown} tipine sığmıyor ({min}..={max})"),
                    LabeledSpan::primary(
                        span,
                        lstr!(en: "one of more than {MAX_VALUES} possible values"; tr: "{MAX_VALUES}'dan çok olası değerden biri"),
                    ),
                    lstr!(en: "use a wider type or change the literals so that the result fits"; tr: "daha geniş bir tip kullanın ya da sonucun sığacağı literaller yazın"),
                )
            }
        };
        let diag = match by {
            Some(by) => diag
                .with_secondary(
                    by,
                    lstr!(en: "the bits that do not fit are read here"; tr: "sığmayan bitler burada okunuyor"),
                ),
            None => diag,
        };
        self.push_once(diag);
    }

    /// Sığan ağacın içindeki sığmayan `~`'nin tanısı, `~`'nin yerinde.
    fn report_cut_inversion(
        &mut self,
        tree: Idx<Expr>,
        expected: TypeId,
        at: Context,
        by: Option<Span>,
    ) {
        if let Some(inner) = self.unfit_inversion(tree, at) {
            self.report_unfit_tree(inner, expected, by);
        }
    }
}

/// Literal ağacının işlemi; taşma `None`.
fn tree_op(op: BinOp, l: i128, r: i128) -> Option<i128> {
    if op == BinOp::BitAnd {
        Some(l & r)
    } else if op == BinOp::BitOr {
        Some(l | r)
    } else if op == BinOp::BitXor {
        Some(l ^ r)
    } else {
        literal_op(op, l, r)
    }
}

fn listed(values: BTreeSet<TreeValue>) -> Result<BTreeSet<TreeValue>, TreeFault> {
    if values.len() > MAX_VALUES {
        return Err(TreeFault::TooMany);
    }
    Ok(values)
}

/// `+ - * & | ^`'nin aralığı; `i128` taşması `None`.
pub(super) fn combined_range(op: BinOp, l: Range, r: Range) -> Option<Range> {
    if op == BinOp::Add {
        return Some((l.0.checked_add(r.0)?, l.1.checked_add(r.1)?));
    }
    if op == BinOp::Sub {
        return Some((l.0.checked_sub(r.1)?, l.1.checked_sub(r.0)?));
    }
    if op == BinOp::Mul {
        let corners = [
            l.0.checked_mul(r.0)?,
            l.0.checked_mul(r.1)?,
            l.1.checked_mul(r.0)?,
            l.1.checked_mul(r.1)?,
        ];
        return Some((*corners.iter().min()?, *corners.iter().max()?));
    }
    if op == BinOp::BitAnd && (l.0 >= 0 || r.0 >= 0) {
        // Negatif olmayan yan sonucun üst sınırıdır.
        let max = [l, r].iter().filter(|s| s.0 >= 0).map(|s| s.1).min()?;
        return Some((0, max));
    }
    // Sonuç, dört ucu da tutan işaretli genişliktedir.
    let width = [l.0, l.1, r.0, r.1].into_iter().map(signed_width).max()?;
    let max = i128::MAX >> (i128::BITS - width);
    Some((if l.0 >= 0 && r.0 >= 0 { 0 } else { !max }, max))
}

/// `/` ve `%`'nin aralığı; 0 bölen sonuç vermez.
pub(super) fn division_range(op: BinOp, l: Range, r: Range) -> Option<Range> {
    let far = l.1.max(l.0.checked_neg()?);
    let far = if op == BinOp::Rem {
        // Kalan bölenden küçüktür ve bölünenin işaretindedir.
        let divisor = r.1.max(r.0.checked_neg()?);
        far.min((divisor - 1).max(0))
    } else if r.0 > 0 {
        return Some(((l.0 / r.0).min(l.0 / r.1), (l.1 / r.0).max(l.1 / r.1)));
    } else {
        far
    };
    let negative = l.0 < 0 || (op == BinOp::Div && r.0 < 0);
    Some((if negative { -far } else { 0 }, far))
}

/// `value`'yu tutan en dar işaretli genişlik.
pub(super) fn signed_width(value: i128) -> u32 {
    let magnitude = if value < 0 { !value } else { value };
    i128::BITS - magnitude.leading_zeros() + 1
}

#[cfg(test)]
mod tests {
    use volt_ast::BinOp;

    use super::{combined_range, division_range, signed_width, tree_op, Range};

    #[test]
    fn signed_width_is_the_narrowest_type_that_holds_the_value() {
        for (value, width) in [
            (0, 1),
            (1, 2),
            (127, 8),
            (128, 9),
            (-1, 1),
            (-128, 8),
            (-129, 9),
            (i128::MAX, 128),
            (i128::MIN, 128),
        ] {
            assert_eq!(signed_width(value), width, "{value}");
        }
    }

    /// Her işlecin aralığı, uçların arasındaki her çiftin sonucunu içerir;
    /// `+ - *`'da uçlar da birer sonuçtur.
    #[test]
    fn a_range_contains_every_result() {
        let ends = [-9, -8, -5, -1, 0, 1, 3, 7, 8];
        let ranges: Vec<Range> = ends
            .iter()
            .flat_map(|&a| ends.iter().map(move |&b| (a, b)))
            .filter(|&(a, b)| a <= b)
            .collect();
        for op in [
            BinOp::Add,
            BinOp::Sub,
            BinOp::Mul,
            BinOp::Div,
            BinOp::Rem,
            BinOp::BitAnd,
            BinOp::BitOr,
            BinOp::BitXor,
        ] {
            let divides = matches!(op, BinOp::Div | BinOp::Rem);
            for &l in &ranges {
                for &r in &ranges {
                    let results: Vec<i128> = (l.0..=l.1)
                        .flat_map(|a| (r.0..=r.1).map(move |b| (a, b)))
                        .filter(|&(_, b)| !divides || b != 0)
                        .map(|(a, b)| tree_op(op, a, b).expect("küçük değer"))
                        .collect();
                    let range = if divides {
                        division_range(op, l, r)
                    } else {
                        combined_range(op, l, r)
                    }
                    .expect("küçük değer");
                    for v in &results {
                        assert!(
                            (range.0..=range.1).contains(v),
                            "{op:?} {l:?} {r:?}: {v} {range:?}"
                        );
                    }
                    if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul) {
                        assert!(
                            results.contains(&range.0) && results.contains(&range.1),
                            "{op:?} {l:?} {r:?}"
                        );
                    }
                }
            }
        }
    }

    /// `i128`'i aşan uç "bilinmiyor"dur, sarılmaz.
    #[test]
    fn a_range_that_overflows_i128_is_unknown() {
        let (max, min) = ((i128::MAX, i128::MAX), (i128::MIN, i128::MIN));
        assert_eq!(combined_range(BinOp::Add, max, (1, 1)), None);
        assert_eq!(combined_range(BinOp::Add, min, (-1, -1)), None);
        assert_eq!(combined_range(BinOp::Sub, min, (1, 1)), None);
        assert_eq!(combined_range(BinOp::Sub, max, (-1, -1)), None);
        assert_eq!(combined_range(BinOp::Mul, max, (0, 2)), None);
        assert_eq!(combined_range(BinOp::Add, max, (0, 0)), Some(max));
        assert_eq!(division_range(BinOp::Div, min, (1, 1)), None);
        assert_eq!(
            combined_range(BinOp::BitXor, max, min),
            Some((i128::MIN, i128::MAX))
        );
    }
}
