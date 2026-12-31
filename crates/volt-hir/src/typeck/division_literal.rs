//! `/` ve `%`'nin literal işleneni bölmenin yapıldığı genişliğe sığmalı
//! (#786, E2010).
//!
//! Aritmetik sonuç esnektir (ADR-0025): `(a + b) / 256` (u8) u8..u9'dur ve
//! u8 bir hedefte 8 bitte hesaplanır. Literal, işlenen tipine uyarlanırken
//! (§4) aralığın üst ucuna (u9) sığar; bölme 8 bitte yapılınca 256'nın üst
//! biti düşer ve bölen 0 olur. Genişliği bağlam belirler, bağlam da ancak
//! ifadenin tamamı tiplenince bilinir: denetim bu yüzden ifadenin kökünden
//! ayrı bir geçiştir.
//!
//! Bir **bölge**, bağlamı kökünden işlenenlerine akan ifadedir (aritmetik,
//! bit işlemi, `-`, `~`, `if`/`match` kolları). Kökün genişliği yazılan
//! hedeftir (`check`); karşılaştırmanın yanları, kaydırmanın iki yanı,
//! `as`'ın kaynağı, seçimin tabanı ve indeksi, `match`'in sınananı ve tipsiz
//! `let` kendi doğal genişliğinde yeni bir bölgedir (ADR-0025, ADR-0106).
//! Bölgenin içinde işlem `max(kesişimin alt ucu, bağlam)` bitte yapılır;
//! değeri genişliğe bağlı işlem doğal genişliğinde kalır (#117).
//!
//! `+ - * & | ^`'nin sığmayan literali reddedilmez: sonucun alt bitleri
//! düşen üst bitlere bağlı değildir. İki yanı da derleme zamanında bilinen
//! bölmede kesme ancak sonucu değiştiriyorsa hatadır (`(1 & 3) / 10`, u3:
//! 1 / 2 = 1 / 10 = 0).

use std::collections::BTreeSet;

use volt_ast::op_width::{self, is_arith, is_bitwise};
use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};

use super::literal_fold::literal_op;
use super::literal_tree::TreeFault;
use super::region::Context;
use super::width::{sign_prefix, MAX_INT_WIDTH};
use super::TypeChecker;
use crate::resolve::{BuiltinKind, DefKind};
use crate::ty::{Ty, TypeId};

/// Bölmenin literal işleneninin değerleri.
struct OperandValues {
    /// En küçüğü ve en büyüğü.
    range: (i128, i128),
    /// Tek tek; çok değerli işlenende `None`.
    listed: Option<BTreeSet<i128>>,
}

/// Literal işleneni kesilen bölme.
struct CutDivision {
    op: BinOp,
    lhs: Idx<Expr>,
    rhs: Idx<Expr>,
    /// Bölmenin yapıldığı genişlik.
    at: Context,
    /// Bölmeyi saran literal ağacının bağlamı.
    tree: Option<Context>,
}

impl TypeChecker<'_, '_> {
    /// Beklenen tipi `expected` olan ifade tiplendi: somut `uN`/`iN` hedef
    /// bölgenin bağlamıdır. `if` ve `match`'in kolları kendi `check`'lerinde
    /// denetlendi; `arm`: `expr` böyle bir kol.
    pub(super) fn check_division_literals(&mut self, expr: Idx<Expr>, expected: TypeId, arm: bool) {
        if matches!(
            self.ast.exprs[expr].kind,
            ExprKind::If { .. } | ExprKind::Match { .. }
        ) {
            return;
        }
        let Some(ctx) = self.written_context(expected) else {
            return;
        };
        match self.target_region(expr, ctx, arm) {
            (e, at, true) => self.division_region_at(e, at, None),
            (e, at, false) => self.division_region(e, at, None),
        }
        self.read_target(expr, ctx, arm);
    }

    /// Yazılan somut `uN`/`iN` hedefin bağlamı.
    pub(super) fn written_context(&self, expected: TypeId) -> Option<Context> {
        let (width, signed) = if let Ty::UInt { width } = *self.types.ty(expected) {
            (width, false)
        } else if let Ty::SInt { width } = *self.types.ty(expected) {
            (width, true)
        } else {
            return None;
        };
        Some(Context {
            signed,
            width: u32::from(width),
        })
    }

    /// Hedefe yazılan `expr`'in bölgesi: ifadesi, genişliği ve işlemin o
    /// genişliğe itilip itilmediği (itilen işlem yalıtılmaz, ADR-0041).
    /// Hedefin kökündeki Trit çarpımı hedefin genişliğindedir, doğal
    /// genişliğinden dar değil (ADR-0145 Karar 8); `arm`: kolda yalıtılır.
    pub(super) fn target_region(
        &self,
        expr: Idx<Expr>,
        ctx: Context,
        arm: bool,
    ) -> (Idx<Expr>, Context, bool) {
        match self.trit_product(expr) {
            Some((side, own)) if !arm => {
                let width = own.width.max(ctx.width);
                (side, Context { width, ..own }, false)
            }
            Some(_) => (expr, ctx, false),
            None => (expr, ctx, self.is_pushed(expr, ctx)),
        }
    }

    /// `expr` doğal genişliğinde yeni bir bölgedir.
    pub(super) fn check_natural_region(&mut self, expr: Idx<Expr>) {
        self.divide_natural_region(expr);
        self.read_whole(expr, expr, true);
    }

    /// Kaydırma miktarı ve dizin: doğal genişliğinde hesaplanır, yalnız değeri okunur.
    fn check_amount_region(&mut self, expr: Idx<Expr>) {
        self.divide_natural_region(expr);
        self.read_whole(expr, expr, false);
    }

    /// Seçimin tabanı ve `trunc`'ın argümanı: doğal genişliğinde
    /// hesaplanır, üstündeki bitler okunmaz. `bound`: hangi bitin okunduğu
    /// tabanın genişliğine bağlı (değişken konum).
    fn check_select_base(&mut self, expr: Idx<Expr>, bound: bool) {
        self.divide_natural_region(expr);
        self.read_within(expr, bound);
    }

    fn divide_natural_region(&mut self, expr: Idx<Expr>) {
        if let Some(ctx) = self.natural_context(expr) {
            self.division_region(expr, ctx, None);
        }
    }

    /// `expr` tiplendi: işlenenleri bağlamını almayan biçimlerin
    /// işlenenleri kendi bölgeleridir.
    pub(super) fn check_inner_regions(&mut self, expr: Idx<Expr>) {
        let ast = self.ast;
        let kind = &ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if matches!(op, BinOp::Shl | BinOp::Shr) {
                // Sol işlenenin okunan bitleri kaydırmanın kendi bölgesinden
                // gelir (`read_shift`).
                self.divide_natural_region(*lhs);
                self.check_amount_region(*rhs);
            } else if is_comparison(*op) {
                self.check_comparison_regions(*lhs, *rhs);
                self.read_comparison(expr, *lhs, *rhs);
            }
        } else if let ExprKind::Cast { expr: inner, .. } = kind {
            self.divide_natural_region(*inner);
            self.read_cast(expr, *inner);
        } else if let ExprKind::Index { base, index } = kind {
            self.check_select_base(*base, !self.is_constant_tree(*index));
            self.check_amount_region(*index);
        } else if let ExprKind::Range { base, .. } = kind {
            self.check_select_base(*base, false);
        } else if let ExprKind::PartSelect { base, start, .. } = kind {
            self.check_select_base(*base, !self.is_constant_tree(*start));
            self.check_amount_region(*start);
        } else if let ExprKind::Call { callee, args } = kind {
            // Kullanıcı fonksiyonunun argümanı `check` ile, parametresinin
            // genişliğinde denetlendi.
            let user = self
                .res
                .resolutions
                .get(callee)
                .is_some_and(|&d| matches!(self.res.def_kind(d), DefKind::Function));
            let truncates = self.res.resolutions.get(callee).is_some_and(|&d| {
                matches!(self.res.def_kind(d), DefKind::Builtin(BuiltinKind::Trunc))
            });
            if truncates {
                for &arg in args {
                    self.check_select_base(arg, false);
                }
            } else if !user {
                for &arg in args {
                    self.check_natural_region(arg);
                }
            }
        }
    }

    fn check_comparison_regions(&mut self, lhs: Idx<Expr>, rhs: Idx<Expr>) {
        if let Some(ctx) = self.comparison_context(lhs, rhs) {
            self.division_region(lhs, ctx, None);
            self.division_region(rhs, ctx, None);
        }
    }

    /// `tree`: içinde bulunulan literal ağacının bağlamı (ADR-0197 Karar 2).
    fn division_region(&mut self, expr: Idx<Expr>, outer: Context, tree: Option<Context>) {
        // Üst düzey `const`'ın değerini const-eval kesin hesaplar; SV'ye
        // değer yazılır, bölme değil.
        if self.in_const_item {
            return;
        }
        if let Some((side, own)) = self.trit_product(expr) {
            self.division_region(side, own, tree);
            return;
        }
        self.division_region_at(expr, self.isolated(expr, outer), tree);
    }

    /// `expr`'in işlemi `ctx` bağlamında yapılıyor (yalıtım uygulandı).
    fn division_region_at(&mut self, expr: Idx<Expr>, ctx: Context, tree: Option<Context>) {
        if self.in_const_item {
            return;
        }
        let ast = self.ast;
        let tree = self.tree_written_at(expr, ctx).or(tree);
        let kind = &ast.exprs[expr].kind;
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if !is_arith(*op) && !is_bitwise(*op) {
                return;
            }
            let at = self.operation_context(expr, ctx);
            if matches!(op, BinOp::Div | BinOp::Rem) {
                // Yalnız `+ - * / %` ve `-`'den kurulan literal ifadesi kesin
                // değerle katlanır (#144): bölme SV'ye yazılmaz.
                if self.is_literal_expr(expr) {
                    return;
                }
                self.check_division(*op, *lhs, *rhs, at, tree);
            }
            self.division_region(*lhs, at, tree);
            self.division_region(*rhs, at, tree);
        } else if let ExprKind::Unary { op, operand } = kind {
            let inner = match op {
                UnOp::Not => return,
                UnOp::BitNot => self.inverted_context(*operand, ctx),
                UnOp::Neg => ctx,
            };
            self.division_region(*operand, inner, tree);
        } else {
            for arm in self.value_arms(expr) {
                self.division_region(arm, ctx, tree);
            }
        }
    }

    /// `if` ve `match` ifadesinin değer kolları; başka biçimde boş.
    pub(super) fn value_arms(&self, expr: Idx<Expr>) -> Vec<Idx<Expr>> {
        op_width::value_arms(&self.ast.exprs[expr].kind).unwrap_or_default()
    }

    /// Yaprakları literal, döngü değişkeni ya da `const` olan ağaç.
    pub(super) fn is_constant_tree(&self, expr: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Binary { lhs, rhs, .. } = kind {
            return self.is_constant_tree(*lhs) && self.is_constant_tree(*rhs);
        }
        if let ExprKind::Unary { operand, .. } = kind {
            return self.is_constant_tree(*operand);
        }
        matches!(kind, ExprKind::IntLit { .. })
            || self.is_const_path(expr)
            || self.loop_var_range(expr).is_some()
    }

    /// `lhs op rhs` (`/` ya da `%`) `at`'ta yapılıyor: sığmayan literal
    /// işlenende E2010.
    fn check_division(
        &mut self,
        op: BinOp,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
        at: Context,
        tree: Option<Context>,
    ) {
        let l = self.division_operand_values(lhs, at, tree);
        let r = self.division_operand_values(rhs, at, tree);
        let fits = |v: &Option<OperandValues>| {
            v.as_ref()
                .is_none_or(|v| at.holds(v.range.0) && at.holds(v.range.1))
        };
        if fits(&l) && fits(&r) {
            return;
        }
        // Değerleri listelenemeyen (çok değerli) işlenen "bilinmiyor"dur:
        // kesmenin sonucu değiştirmediği gösterilemez.
        let listed = |v: Option<OperandValues>| v.map(|v| v.listed);
        let (l, r) = (listed(l), listed(r));
        let known = (
            l.unwrap_or_else(|| self.constant_value(lhs)),
            r.unwrap_or_else(|| self.constant_value(rhs)),
        );
        if let (Some(l), Some(r)) = &known {
            // Bölen `~255` (u8) gibi bağlamında 0 ise bölmenin sonucu yoktur:
            // kesmenin zararsız olduğu gösterilemez.
            let inverted_to_zero = r.contains(&0) && self.inverts(rhs);
            if !inverted_to_zero && !cut_changes(op, l, r, at) {
                return;
            }
        }
        let cut = CutDivision {
            op,
            lhs,
            rhs,
            at,
            tree,
        };
        self.report_cut_literal(&cut, lhs, known.1.is_some());
        self.report_cut_literal(&cut, rhs, known.0.is_some());
    }

    /// Literal işlenenin değerleri; `~`'si ağacın yazıldığı bağlamda
    /// (ADR-0197 Karar 4), bölmenin genişliğinde değil. Literal değilse ya
    /// da değeri hesaplanamıyorsa `None`.
    fn division_operand_values(
        &self,
        operand: Idx<Expr>,
        at: Context,
        tree: Option<Context>,
    ) -> Option<OperandValues> {
        let written = self.tree_written_at(operand, at).or(tree).unwrap_or(at);
        match self.literal_values(operand, written) {
            Ok(values) => Some(OperandValues {
                range: (*values.first()?, *values.last()?),
                listed: Some(values),
            }),
            Err(TreeFault::TooMany) => Some(OperandValues {
                range: self
                    .value_range(operand, at, Some(written))
                    .unwrap_or((i128::MIN, i128::MAX)),
                listed: None,
            }),
            Err(TreeFault::NotATree | TreeFault::Overflow) => None,
        }
    }

    /// Değeri bilinen `const` ağacının değeri.
    pub(super) fn constant_value(&mut self, expr: Idx<Expr>) -> Option<BTreeSet<i128>> {
        if !self.is_constant_tree(expr) {
            return None;
        }
        self.const_eval_keeping(expr, &[])
            .map(|v| BTreeSet::from([v]))
    }

    /// Üretici `expr`'i derleme zamanında hesaplıyor mu: `~`'nin değeri
    /// genişliğe bağlıdır, hesaplanmaz. Yalnız biçime bakar: burada
    /// hesaplanan değer sabit tablosuna yazılırdı (ADR-0171).
    pub(super) fn is_folded_value(&self, expr: Idx<Expr>) -> bool {
        !self.inverts(expr) && self.is_constant_tree(expr)
    }

    /// `expr`'in içinde `~` var mı.
    fn inverts(&self, expr: Idx<Expr>) -> bool {
        let ast = self.ast;
        let mut inverts = false;
        volt_ast::visit::walk_expr(ast, expr, |e| {
            inverts |= matches!(
                ast.exprs[e].kind,
                ExprKind::Unary {
                    op: UnOp::BitNot,
                    ..
                }
            );
        });
        inverts
    }

    /// Sığmayan literalin tanısı; `if`/`match`'te sığmayan kolun yerinde.
    /// `alone`: öteki işlenen de derleme zamanında biliniyor.
    fn report_cut_literal(&mut self, cut: &CutDivision, operand: Idx<Expr>, alone: bool) {
        let arms = self.value_arms(operand);
        if !arms.is_empty() {
            for arm in arms {
                self.report_cut_literal(cut, arm, alone);
            }
            return;
        }
        let ast = self.ast;
        let at = cut.at;
        let Some(value) = self
            .division_operand_values(operand, at, cut.tree)
            .and_then(|v| match v.listed {
                Some(values) => values.into_iter().find(|&x| !at.holds(x)),
                None => [v.range.1, v.range.0].into_iter().find(|&x| !at.holds(x)),
            })
        else {
            return;
        };
        let ((min, max), span) = (at.bounds(), ast.exprs[operand].span);
        // İletide literalin kendisi: 2^127 ve üstü i128'e sığmaz.
        let shown = match self.literal_sign_mag(operand) {
            Some((true, m)) => format!("-{m}"),
            Some((false, m)) => m.to_string(),
            None => value.to_string(),
        };
        let (width, sym, p) = (at.width, cut.op.symbol(), sign_prefix(at.signed));
        let kept = at.shown_cut(value);
        let holds = |w: u32| {
            let wide = Context {
                signed: at.signed,
                width: w,
            };
            wide.holds(value)
        };
        // `width` bite sığmayan değer daha dar olana da sığmaz.
        let wider = [8, 16, 32, 64].into_iter().find(|&w| holds(w));
        let help = match wider {
            None => {
                lstr!(en: "no integer type holds this literal (the widest is {MAX_INT_WIDTH} bits); use a smaller one";
                      tr: "bu literali tutan bir tam sayı tipi yok (en genişi {MAX_INT_WIDTH} bit); daha küçüğünü kullanın")
            }
            Some(w) if alone => {
                lstr!(en: "compute it at a width that holds the literal: put the result of this '{sym}' in a 'let' with an explicit width, e.g. 'let v : {p}{w} = …'";
                      tr: "literali tutan bir genişlikte hesaplayın: bu '{sym}' işleminin sonucunu genişliği açık bir 'let'e alın, ör. 'let v : {p}{w} = …'")
            }
            Some(w) => {
                let form = self.widened_division(cut, w);
                lstr!(en: "compute it at a width that holds the literal: widen the other operand and narrow the result, e.g. '{form}'";
                      tr: "literali tutan bir genişlikte hesaplayın: öteki işleneni genişletip sonucu daraltın, ör. '{form}'")
            }
        };
        let diag = Diagnostic::error(
            ErrorCode::E2010,
            lstr!(en: "literal {shown} does not fit in the {width} bits at which this '{sym}' is computed ({min}..={max})";
                  tr: "literal {shown}, bu '{sym}' işleminin yapıldığı {width} bite sığmıyor ({min}..={max})"),
            LabeledSpan::primary(
                span,
                lstr!(en: "cut to {width} bits, this would be {kept}"; tr: "{width} bite kesilince {kept} olurdu"),
            ),
            help,
        )
        .with_note(
            NoteKind::Reason,
            lstr!(en: "an operation is computed at the width of the value it is written to, and '{sym}' reads every bit of its operands";
                  tr: "işlem, yazıldığı değerin genişliğinde hesaplanır ve '{sym}' işlenenlerinin her bitini okur"),
        );
        self.push_once(diag);
    }

    /// Yardımın biçimi: kullanıcının bölmesi, adları en az `width` bite
    /// genişletilip sonucu bölmenin genişliğine daraltılmış.
    fn widened_division(&self, cut: &CutDivision, width: u32) -> String {
        // Öteki işlenenin tam değeri de sığmalı (`a * b` u8'lerde 16 bit).
        let width = [cut.lhs, cut.rhs]
            .into_iter()
            .filter_map(|e| self.natural_context(e))
            .fold(width, |w, own| w.max(own.width));
        let width = [8, 16, 32].into_iter().find(|&w| w >= width).unwrap_or(64);
        let ty = format!("{}{width}", sign_prefix(cut.at.signed));
        let (l, r) = (
            self.widened_text(cut.lhs, &ty, cut.at),
            self.widened_text(cut.rhs, &ty, cut.at),
        );
        let (sym, p, narrow) = (cut.op.symbol(), sign_prefix(cut.at.signed), cut.at.width);
        format!("({l} {sym} {r}) as {p}{narrow}")
    }

    /// `expr`'in adları `ty`'ye genişletilmiş metni; literal ağacı değeriyle.
    /// Ad, literal ve `+ - * / % & | ^` dışındaki biçimin yerine `x` yazılır.
    fn widened_text(&self, expr: Idx<Expr>, ty: &str, at: Context) -> String {
        let written = self.tree_written_at(expr, at).unwrap_or(at);
        if let Some(v) = self
            .literal_values(expr, written)
            .ok()
            .filter(|v| v.len() == 1)
            .and_then(|v| v.first().copied())
        {
            return v.to_string();
        }
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Path(path) = kind {
            let names: Vec<&str> = path.segments.iter().map(|s| s.text.as_str()).collect();
            return format!("{} as {ty}", names.join("::"));
        }
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            if is_arith(*op) || is_bitwise(*op) {
                let l = self.widened_text(*lhs, ty, at);
                let r = self.widened_text(*rhs, ty, at);
                let text = format!("{l} {} {r}", op.symbol());
                return format!("({text})");
            }
        }
        format!("x as {ty}")
    }
}

/// Bölme kesilmiş işlenenlerle başka bir sonuç veriyor mu.
fn cut_changes(op: BinOp, l: &BTreeSet<i128>, r: &BTreeSet<i128>, at: Context) -> bool {
    l.iter().any(|&a| {
        r.iter().any(|&b| {
            let exact = literal_op(op, a, b).map(|v| at.cut(v));
            let written = literal_op(op, at.cut(a), at.cut(b)).map(|v| at.cut(v));
            // Bölen kaynakta 0 ise ikisi de `None`: kesme değil, sıfıra bölme.
            exact != written
        })
    })
}

fn is_comparison(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge
    )
}
