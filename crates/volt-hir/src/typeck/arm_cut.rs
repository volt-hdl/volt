//! W2018 (ADR-0198, #802): hedefi olmayan bir `if` ya da `match`
//! ifadesinin kolu ortak genişliğe kesiliyor.
//!
//! Sentez kipinde kollar aralıklarının kesişiminde buluşur
//! (type-inference.md §3.7, §3.9); doğal genişliği kesişimin üst ucundan
//! büyük kol o genişliğe kesilir. v0.2.0'da seçimin üst ucu kolların doğal
//! genişliğinin büyüğü olacak. O zamana kadar uyarı; girdi, tip ve yazılan
//! SV değişmez.
//!
//! Kesilen kol tiplenirken kaydedilir ve bölgesinin gezisini
//! (`literal_tree::read_region`) bekler. Gezi, işlemin SV'de hesaplandığı
//! genişliği üreticiyle ortak kuraldan (`volt_ast::op_width`, ADR-0136)
//! okur; burada ikinci bir genişlik hesabı yoktur. Kol şu iki durumun
//! birinde uyarı almaz, başka her yerde alır:
//!
//! - bağlam hesaplanan genişlikten çok bit okumuyor;
//! - kolun değeri hesaplandığı genişliğe sığıyor.
//!
//! İkisi de okuyanın değeri ve kabulü seçimin genişliğine bağlı değilse
//! geçerlidir ([`ArmRead::bound`]). Bağlı olmadığı bilinen okuyanlar tam
//! sayı hedefi, `uN`/`iN`'e `as`, sabitle karşılaştırma, kaydırma miktarı,
//! `/` ve `%` işleneni ve sabit konumlu seçimdir; başkası bağlı sayılır.
//! Hiçbir gezinin uğramadığı kol da uyarı alır.

use volt_ast::op_width::is_bitwise;
use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};
use volt_diagnostics::{a_an, lstr, Diagnostic, ErrorCode, LabeledSpan};

use super::arith_cut::{combine, Bounds};
use super::literal_tree::{combined_range, division_range, signed_width, Walk};
use super::region::Context;
use super::width::{sign_prefix, MAX_INT_WIDTH};
use super::TypeChecker;
use crate::ty::TypeId;

/// Kollarından biri ya da daha çoğu kesilen seçim.
pub(super) struct CutSelect {
    /// Kesilen kollar, yazıldıkları sırayla.
    arms: Vec<Idx<Expr>>,
    /// Kolların buluştuğu genişlik.
    common: Context,
}

/// Bir sonucun, içindeki kesilen kollar ve bit işlemi işlenenleri
/// (`bitwise_cut`) için okunuşu.
#[derive(Debug, Clone, Copy)]
pub(super) struct ArmRead {
    /// Alttan kaç bit; `u32::MAX`: değerin tamamı.
    pub(super) bits: u32,
    /// Yazıldığı hedefin genişliği. `>> k` okunan biti artırır, bunu
    /// artırmaz (`negation_must_fit`).
    pub(super) target: u32,
    /// Okuyanın değeri ya da kabulü ifadenin doğal genişliğine bağlı.
    pub(super) bound: bool,
    /// Bu genişlikte hesaplanan en dıştaki ifade: genişliği açık bir `let`e
    /// alınacak olan.
    pub(super) top: Idx<Expr>,
    /// Bölge bir `as`'ın kaynağıdır.
    pub(super) cast: Option<CastRead>,
}

/// Bir `as`'ın, kaynağındaki kesilen kollar için okunuşu.
#[derive(Debug, Clone, Copy)]
pub(super) struct CastRead {
    /// Hedefin genişliği: üretici kaynağı bu kadar bitte yazabilir
    /// (`op_width::cast_source_width`, kaba genişlik). Alt bitleri okuyan
    /// işlemde fark yoktur, bölmede vardır.
    pub(super) bits: u32,
    /// Kaynağın yazıldığı genişlik; iletide gösterilir, karar vermez.
    pub(super) written: u32,
}

impl ArmRead {
    pub(super) fn new(top: Idx<Expr>, bits: u32, bound: bool) -> Self {
        ArmRead {
            bits,
            target: bits,
            bound,
            top,
            cast: None,
        }
    }

    pub(super) fn low(self, bits: u32) -> Self {
        ArmRead {
            bits: self.bits.min(bits),
            target: self.target.min(bits),
            ..self
        }
    }
}

impl TypeChecker<'_, '_> {
    /// `select`'in kolları `result` tipinde buluştu; doğal genişliği ondan
    /// büyük kollar kesiliyor.
    pub(super) fn note_cut_arms(&mut self, select: Idx<Expr>, arms: &[Idx<Expr>], result: TypeId) {
        // Üst düzey `const`'ın değerini const-eval kesin hesaplar.
        if self.in_const_item || self.rejected_nest {
            return;
        }
        let Some((signed, _, common)) = self.types.int_range(result) else {
            return;
        };
        let cut: Vec<Idx<Expr>> = arms
            .iter()
            .copied()
            .filter(|a| {
                self.expr_types
                    .get(a)
                    .and_then(|&t| self.types.int_range(t))
                    .is_some_and(|(_, _, natural)| natural > common)
            })
            .collect();
        if cut.is_empty() {
            return;
        }
        let common = Context {
            signed,
            width: u32::from(common),
        };
        self.cut_selects
            .insert(select, CutSelect { arms: cut, common });
    }

    /// Seçim `ctx`'te hesaplanıyor: sonucu değiştirebilecek kesilen kolları
    /// W2018 alır.
    pub(super) fn settle_cut_arms(&mut self, select: Idx<Expr>, ctx: Context, read: ArmRead) {
        if self.walk != Walk::Arms {
            return;
        }
        let Some(cut) = self.cut_selects.remove(&select) else {
            return;
        };
        for arm in cut.arms {
            let harmless = !read.bound && (read.bits <= ctx.width || self.fits_uncut(arm, ctx));
            if !harmless {
                let at = read.cast.map_or(ctx.width, |c| c.written.min(ctx.width));
                self.warn_cut_arm(select, arm, cut.common, at, read.top);
            }
        }
    }

    /// `expr` `at`'ta hesaplanıyor; alt bitleri işlenenlerinin alt
    /// bitlerinden gelir. Üstündeki bitler de okunuyorsa sonuç oraya
    /// sığmalı: sığdığı bilinmiyorsa değer genişliğe bağlıdır.
    pub(super) fn read_arms(&mut self, expr: Idx<Expr>, at: Context, read: ArmRead) -> ArmRead {
        if read.bits <= at.width || read.bound || !self.carries_cut_arm(expr) {
            return read.low(at.width);
        }
        let bound = !self.fits_uncut(expr, at);
        ArmRead { bound, ..read }.low(at.width)
    }

    /// `/` ya da `%` `at`'ta yapılıyor: işlenenlerinin okunuşu. Değer
    /// genişliğe bağlıdır: sonuç oraya ya da v0.2.0'daki doğal genişliğine
    /// sığmıyorsa (işaretli en küçük değer / -1 sarar), ya da `as`'ın kaynağı
    /// olan bölme işlenenlerini kesebilecek kadar dar yazılabiliyorsa.
    pub(super) fn read_division(
        &mut self,
        division: Idx<Expr>,
        operands: [Idx<Expr>; 2],
        at: Context,
        read: ArmRead,
    ) -> [ArmRead; 2] {
        let [lhs, rhs] = operands;
        let mut bound =
            self.leans_on_the_target(lhs, rhs, at) || self.read_arms(division, at, read).bound;
        if !bound && self.carries_cut_arm(division) {
            let own = self.uncut_width(division).unwrap_or(at.width);
            let narrow = read.cast.map_or(at, |c| at.narrowed_to(c.bits));
            bound = (read.bits > own && !self.fits_uncut(division, Context { width: own, ..at }))
                || operands.iter().any(|&o| !self.fits_uncut(o, narrow));
        }
        operands.map(|o| ArmRead {
            cast: read.cast,
            ..ArmRead::new(o, u32::MAX, bound)
        })
    }

    /// `-x`'in tipi esnemez, x'inkinden bir bit geniştir: v0.2.0'daki
    /// genişliği okunduğu yere sığmazsa E2001 olur. Sığdığı, doğrudan
    /// yazıldığı hedefte bilinir. `as` her genişliği kabul eder; W2016
    /// ile W2019 bunu ayırır, W2018 ayırmaz.
    pub(super) fn negation_must_fit(&self, negation: Idx<Expr>, read: ArmRead) -> bool {
        if self.walk.sees_operands() && read.top == negation && read.cast.is_some() {
            return false;
        }
        let written = read.top == negation && read.target != u32::MAX;
        !written || self.uncut_width(negation).is_none_or(|w| w > read.target)
    }

    /// Hiçbir gezinin uğramadığı kesilen kollar. Başka bir hata varsa
    /// söylenmez: hatalı ifadenin bölgesi gezilmemiştir.
    pub(super) fn report_unread_arms(&mut self) {
        if self.cut_selects.is_empty()
            && self.cut_operands.is_empty()
            && self.growing_sums.is_empty()
        {
            return;
        }
        let mut left: Vec<(Idx<Expr>, CutSelect)> = self.cut_selects.drain().collect();
        if self.diagnostics.iter().any(|d| !d.code.is_warning()) {
            self.cut_operands.clear();
            self.growing_sums.clear();
            return;
        }
        self.report_unread_operands();
        left.sort_by_key(|&(e, _)| self.ast.exprs[e].span.start);
        for (select, cut) in left {
            for arm in cut.arms {
                self.warn_cut_arm(select, arm, cut.common, cut.common.width, select);
            }
        }
        self.report_unread_sums();
    }

    fn carries_cut_arm(&self, expr: Idx<Expr>) -> bool {
        let operands = self.walk.sees_operands();
        let sums = self.walk == Walk::Sums;
        if self.cut_selects.is_empty() && !operands {
            return false;
        }
        let mut carries = false;
        volt_ast::visit::walk_expr(self.ast, expr, |e| {
            carries |= self.cut_selects.contains_key(&e)
                || (operands && self.cut_operands.contains_key(&e))
                || (sums && self.growing_sums.contains_key(&e));
        });
        carries
    }

    pub(super) fn fits_uncut(&mut self, expr: Idx<Expr>, at: Context) -> bool {
        self.uncut_bounds(expr)
            .is_some_and(|(lo, hi)| at.holds(lo) && at.holds(hi))
    }

    /// İşaretsiz `&`'nin `other` yanının geçirdiği bit sayısı, kollar
    /// kesilmeden.
    pub(super) fn uncut_mask(&mut self, other: Idx<Expr>) -> u32 {
        self.uncut_bounds(other)
            .filter(|&(lo, _)| lo >= 0)
            .map_or(u32::MAX, |(_, hi)| signed_width(hi) - 1)
    }

    /// Kolları kesilmeseydi `expr`'in değer aralığı; bilinmiyorsa `None`.
    /// Kesilen kol taşımayan ifadede W2016'nın aralığı (ADR-0116); maske ve
    /// sabit miktarlı `>>` ayrıca daraltır (`(a + b) >> 1` 8 bite sığar).
    pub(super) fn uncut_bounds(&mut self, expr: Idx<Expr>) -> Option<Bounds> {
        if matches!(self.walk, Walk::Operands(_))
            && self.cut_operands.get(&expr).is_some_and(|c| c.outgrows)
        {
            return None;
        }
        let ast = self.ast;
        let kind = &ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if *op == BinOp::BitAnd {
                return self.masked_bounds(expr, *lhs, *rhs);
            }
            if *op == BinOp::Shr {
                return self.shifted_bounds(expr, *lhs, *rhs);
            }
        }
        if !self.carries_cut_arm(expr) {
            return self.value_bounds(expr);
        }
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            let l = self.uncut_bounds(*lhs)?;
            let r = self.uncut_bounds(*rhs)?;
            return match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul => {
                    let value = combine(*op, l, r);
                    if self.walk == Walk::Sums {
                        self.wrapped_uncut(expr, value)
                    } else {
                        value
                    }
                }
                BinOp::BitOr | BinOp::BitXor => combined_range(*op, l, r),
                BinOp::Div | BinOp::Rem => division_range(*op, l, r),
                BinOp::BitAnd
                | BinOp::Shl
                | BinOp::Shr
                | BinOp::Eq
                | BinOp::Ne
                | BinOp::Lt
                | BinOp::Gt
                | BinOp::Le
                | BinOp::Ge
                | BinOp::And
                | BinOp::Or
                | BinOp::Imp => None,
            };
        }
        if let ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } = kind
        {
            let (lo, hi) = self.uncut_bounds(*operand)?;
            return Some((hi.checked_neg()?, lo.checked_neg()?));
        }
        if let ExprKind::Unary {
            op: UnOp::BitNot,
            operand,
        } = kind
        {
            // İşaretlide `~x` her genişlikte -1 - x'tir; işaretsizde x'in
            // genişliğine bağlıdır.
            let signed = self.natural_context(*operand)?.signed;
            let (lo, hi) = self.uncut_bounds(*operand).filter(|_| signed)?;
            return Some((!hi, !lo));
        }
        let mut all: Option<Bounds> = None;
        for arm in self.value_arms(expr) {
            let (lo, hi) = self.uncut_bounds(arm)?;
            all = Some(all.map_or((lo, hi), |a| (a.0.min(lo), a.1.max(hi))));
        }
        all
    }

    /// `value`, `expr`'in v0.2.0'daki genişliğine sığmıyorsa orada sarar
    /// (işaretsiz çıkarma).
    fn wrapped_uncut(&self, expr: Idx<Expr>, value: Option<Bounds>) -> Option<Bounds> {
        let ty = self.expr_types.get(&expr)?;
        let (signed, ..) = self.types.int_range(*ty)?;
        let width = self.uncut_width(expr)?;
        let next = Context { signed, width };
        value
            .filter(|&(lo, hi)| next.holds(lo) && next.holds(hi))
            .or_else(|| next.range())
    }

    /// `lhs & rhs`: işaretsizde bir yanın üst sınırı yeter.
    fn masked_bounds(&mut self, expr: Idx<Expr>, lhs: Idx<Expr>, rhs: Idx<Expr>) -> Option<Bounds> {
        let signed = self.natural_context(expr).is_none_or(|c| c.signed);
        let sides = [self.uncut_bounds(lhs), self.uncut_bounds(rhs)];
        if let [Some(l), Some(r)] = sides {
            return combined_range(BinOp::BitAnd, l, r);
        }
        sides
            .into_iter()
            .flatten()
            .find(|&(lo, _)| lo >= 0 && !signed)
            .map(|(_, hi)| (0, hi))
    }

    /// `lhs >> miktar`; sarabilen `lhs`'in aralığı bilinmez.
    fn shifted_bounds(
        &mut self,
        expr: Idx<Expr>,
        lhs: Idx<Expr>,
        amount: Idx<Expr>,
    ) -> Option<Bounds> {
        let signed = self.natural_context(expr).is_none_or(|c| c.signed);
        let (lo, hi) = self
            .uncut_bounds(lhs)
            .filter(|&(lo, _)| signed || lo >= 0)?;
        let by = self
            .constant_value(amount)
            .and_then(|v| v.first().copied())
            .and_then(|v| u32::try_from(v).ok())?
            .min(127);
        Some((lo >> by, hi >> by))
    }

    /// v0.2.0'daki doğal genişlik (ADR-0188 K1, ADR-0198 Karar 1); iletide
    /// gösterilir, karar vermez. Literalin genişliği yoktur. Trit çarpımı
    /// tamsayı yanının genişliğindedir (ADR-0199 Karar 2).
    pub(super) fn uncut_width(&self, expr: Idx<Expr>) -> Option<u32> {
        if let Some(&width) = self.uncut_widths.get(&expr) {
            return Some(width);
        }
        if let Some(side) = self.trit_product_side(expr) {
            return self.uncut_width(side);
        }
        let width = |e: Idx<Expr>| self.uncut_width(e);
        let widest = |a: Idx<Expr>, b: Idx<Expr>| width(a).max(width(b));
        let kind = &self.ast.exprs[expr].kind;
        // `t + u` ve `-t` (Trit) i3 ve i2'dir, işlenenlerinden büyümez.
        if !self.is_trit_arith(expr) {
            if let ExprKind::Binary { op, lhs, rhs } = kind {
                if matches!(
                    op,
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
                ) || is_bitwise(*op)
                {
                    return widest(*lhs, *rhs).map(|w| volt_ast::op_width::result_width(*op, w));
                }
                if matches!(op, BinOp::Shl | BinOp::Shr) {
                    return width(*lhs);
                }
            }
            if let ExprKind::Unary { op, operand } = kind {
                let grown = u32::from(*op == UnOp::Neg);
                return width(*operand).map(|w| w + grown);
            }
            let arms = self.value_arms(expr);
            if !arms.is_empty() {
                return arms.into_iter().filter_map(width).max();
            }
        }
        self.natural_context(expr).map(|c| c.width)
    }

    /// Kollarından birinin içinde `Trit × iN` çarpımı var mı?
    fn has_product_arm(&self, select: Idx<Expr>) -> bool {
        self.value_arms(select)
            .into_iter()
            .any(|arm| self.holds_trit_product(arm))
    }

    pub(super) fn holds_trit_product(&self, expr: Idx<Expr>) -> bool {
        let mut found = false;
        volt_ast::visit::walk_expr(self.ast, expr, |e| {
            found |= self.trit_product(e).is_some();
        });
        found
    }

    /// `arm`, kollarının ortak genişliği `common` olan `select`'in kolu;
    /// `top`, seçimi içeren ve `at` bitte hesaplanan ifade.
    fn warn_cut_arm(
        &mut self,
        select: Idx<Expr>,
        arm: Idx<Expr>,
        common: Context,
        at: u32,
        top: Idx<Expr>,
    ) {
        let ast = self.ast;
        let is_if = |e: Idx<Expr>| matches!(ast.exprs[e].kind, ExprKind::If { .. });
        let form = |e: Idx<Expr>| if is_if(e) { "if" } else { "match" };
        let (kw, p, shared) = (form(select), sign_prefix(common.signed), common.width);
        let natural = self.uncut_width(arm).unwrap_or(shared);
        let wide = self.uncut_width(top).unwrap_or(natural);
        let message = if at > shared {
            // Kol burada kesilmiyor; değişen, seçimin genişliği.
            lstr!(en: "this '{kw}' is {shared} bits wide, the width that the arms share, and this arm is {natural} bits wide; from v0.2.0 the '{kw}' is as wide as its widest arm (#802)";
                  tr: "bu '{kw}' {shared} bit genişliğinde, kolların ortak genişliği; bu kol ise {natural} bit; v0.2.0'dan başlayarak '{kw}' en geniş kolu kadar geniş olacak (#802)")
        } else {
            lstr!(en: "this arm is cut to {shared} bits, the width that the arms share (its natural width is {natural}); from v0.2.0 it keeps its natural width (#802)";
                  tr: "bu kol {shared} bite, kolların ortak genişliğine kesiliyor (doğal genişliği {natural}); v0.2.0'dan başlayarak doğal genişliğini koruyacak (#802)")
        };
        let help = if wide > MAX_INT_WIDTH {
            lstr!(en: "no integer type is {wide} bits wide yet (the widest is {MAX_INT_WIDTH}), so the cut cannot be avoided until the rule changes in v0.2.0; see issue #802";
                  tr: "henüz {wide} bit genişliğinde tam sayı tipi yok (en genişi {MAX_INT_WIDTH}); kesme, kural v0.2.0'da değişene kadar önlenemiyor; bkz. issue #802")
        } else {
            let kind = &ast.exprs[top].kind;
            let sym = if let ExprKind::Binary { op, .. } = kind {
                Some(op.symbol())
            } else if let ExprKind::Unary { op, .. } = kind {
                Some(op.symbol())
            } else {
                None
            };
            let mut help = match sym {
                Some(sym) => {
                    lstr!(en: "put the result of the '{sym}' that reads this '{kw}' in a 'let' with an explicit width: 'let v : {p}{wide} = …' gives the v0.2.0 value now";
                          tr: "bu '{kw}'i okuyan '{sym}' işleminin sonucunu genişliği açık bir 'let'e alın: 'let v : {p}{wide} = …' v0.2.0'ın değerini bugünden verir")
                }
                None => {
                    let kw = form(top);
                    lstr!(en: "put the '{kw}' in a 'let' with an explicit width: 'let v : {p}{wide} = …' gives the v0.2.0 value now";
                          tr: "'{kw}' ifadesini genişliği açık bir 'let'e alın: 'let v : {p}{wide} = …' v0.2.0'ın değerini bugünden verir")
                }
            };
            // Trit çarpımı olan kolda SV seçimi çarpımın genişliğinde
            // hesaplar, okuyan `at`'tan çok bit görebilir (#803): bugünkü
            // değeri koruyan genişlik söylenmez.
            if !self.has_product_arm(select) {
                help.push_str(&lstr!(en: ", 'let v : {p}{at} = …' keeps today's value";
                                     tr: ", 'let v : {p}{at} = …' bugünkü değeri korur"));
            }
            help
        };
        let label = lstr!(en: "{} {natural}-bit arm of an '{kw}' whose arms share {shared} bits", a_an(u64::from(natural));
                          tr: "kollarının ortak genişliği {shared} bit olan bir '{kw}' ifadesinin {natural} bitlik kolu");
        self.cut_places.insert(arm);
        self.push_once(Diagnostic::warning(
            ErrorCode::W2018,
            message,
            LabeledSpan::primary(ast.exprs[arm].span, label),
            help,
        ));
    }
}
