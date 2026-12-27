//! Tipsiz `let`'in tel genişliği (type-inference.md §3.3, ADR-0025).
//!
//! Tip denetimi aritmetik sonuca esnek bir genişlik aralığı verir:
//! `u8 + u8` → `[8, 9]`, `u8 * u8` → `[8, 16]`. Kullanıcıya gösterilen ve
//! ifade bağlamında geçerli olan genişlik aralığın üst ucu (doğal
//! genişlik) olduğundan tipsiz `let` teli o genişlikte bildirilir; dar
//! bir hedefe atama taşma bitini AÇIKÇA atar. Emitter tip denetimi
//! sonuçlarını kullanmadığı için (ADR-0041) aralık burada aynı kurallarla
//! yeniden hesaplanır (`volt_ast::op_width`; tip denetimi de bir literalin
//! kesildiği yeri oradan sorar, ADR-0197).
//!
//! Trit aritmetiği (`-t`, Trit'li çarpım, iki Trit'in toplamı ve farkı)
//! burada hesaplanmaz: genişliği ve işareti tip denetiminin tablosundan
//! okunur (#463, ADR-0145; tablo ADR-0141). Tablo cevap vermezse E2005;
//! üretici kendi hesabına dönmez.

use volt_ast::checked::CheckedValue;
use volt_ast::op_width::{self, Width, WidthFacts, WidthRange};
use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};
use volt_diagnostics::{lstr, ErrorCode};

use crate::expr::{value_arms, Sig};
use crate::scope::Res;
use crate::Emitter;

/// Yalnız soneksiz literallerden oluşan tipsiz `let`in tipi
/// (type-inference.md §5, W2012): `i32`.
const UNSIZED_LITERAL: Sig = Sig {
    width: 32,
    signed: true,
};

impl Emitter<'_> {
    /// Tipsiz `let`'in tel imzası (doğal genişlik) ve esnek aralığın alt
    /// ucu. Alt uç saklanır ki zincirli `let`ler tip denetimiyle aynı
    /// ortak genişlikte buluşsun (`let t = s ^ a`, s: u8..u9 → u8).
    pub(crate) fn untyped_let_sig(&mut self, value: Idx<Expr>) -> Option<(Sig, u32)> {
        match op_width::int_range(self, value) {
            Some(range) => Some((range.natural().into(), range.lo)),
            None => self
                .width_of(value)
                .or_else(|| self.is_unsized_literal(value).then_some(UNSIZED_LITERAL))
                .map(|sig| (sig, sig.width)),
        }
    }

    /// Tip denetiminin `IntLit` sonucu veren ifadesi: soneksiz literal,
    /// onun `-`/`~`'i, iki literalin aritmetik, bit ya da kaydırma işlemi,
    /// iki dalı literal olan `if` (#80; W2012 bunu `i32` sayar).
    pub(crate) fn is_unsized_literal(&self, idx: Idx<Expr>) -> bool {
        // `S + 1` (S : Trit generic) Trit aritmetiğidir, literal değil (#626).
        if self.is_trit_literal_arith(idx) {
            return false;
        }
        match &self.ast.exprs[idx].kind {
            ExprKind::IntLit { suffix: None, .. } => true,
            ExprKind::Unary {
                op: UnOp::Neg | UnOp::BitNot,
                operand,
            } => self.is_unsized_literal(*operand),
            ExprKind::Binary { op, lhs, rhs } => {
                matches!(
                    op,
                    BinOp::Add
                        | BinOp::Sub
                        | BinOp::Mul
                        | BinOp::Div
                        | BinOp::Rem
                        | BinOp::BitAnd
                        | BinOp::BitOr
                        | BinOp::BitXor
                        | BinOp::Shl
                        | BinOp::Shr
                ) && self.is_unsized_literal(*lhs)
                    && self.is_unsized_literal(*rhs)
            }
            // Kolları literal olan `if` ve match ifadesi (`value_arms`; kol
            // listesi boş olmaz: `if` iki dallıdır, ifade kolu olmayan match
            // üreticiye gelmeden E0001/E0014 alır).
            kind @ (ExprKind::If { .. } | ExprKind::Match { .. }) => value_arms(kind)
                .unwrap_or_default()
                .into_iter()
                .all(|e| self.is_unsized_literal(e)),
            ExprKind::IntLit {
                suffix: Some(_), ..
            }
            | ExprKind::Unary { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => false,
        }
    }

    /// Literal ağacı (ADR-0197 Karar 1): [`Self::is_unsized_literal`],
    /// yaprağı blok içi döngü değişkeni de olabilir.
    pub(crate) fn is_literal_tree(&self, idx: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[idx].kind;
        if self.is_trit_literal_arith(idx) {
            return false;
        }
        if let ExprKind::Path(_) = kind {
            return matches!(self.resolve(idx), Res::Loop(_));
        }
        if let ExprKind::Unary { op, operand } = kind {
            return *op != UnOp::Not && self.is_literal_tree(*operand);
        }
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            let value = op_width::is_arith(*op)
                || op_width::is_bitwise(*op)
                || matches!(op, BinOp::Shl | BinOp::Shr);
            return value && self.is_literal_tree(*lhs) && self.is_literal_tree(*rhs);
        }
        match value_arms(kind) {
            Some(arms) => arms.into_iter().all(|e| self.is_literal_tree(e)),
            None => self.is_unsized_literal(idx),
        }
    }

    /// İfadenin doğal genişliği (aralığın üst ucu); aralık bilinmiyorsa
    /// kaba genişlik çıkarımı.
    pub(crate) fn natural_sig(&mut self, idx: Idx<Expr>) -> Option<Sig> {
        op_width::natural_width(self, idx).map(Sig::from)
    }

    /// Karşılaştırmanın yapıldığı genişlik (ADR-0106, `volt_ast::op_width`).
    pub(crate) fn comparison_ctx(&mut self, lhs: Idx<Expr>, rhs: Idx<Expr>) -> Option<Sig> {
        op_width::comparison_width(self, lhs, rhs, |e, wide| e.eval_const(wide).is_some())
            .map(Sig::from)
    }

    /// Trit aritmetiği mi (type-inference.md §3.3, §3.4): Trit'in eksisi
    /// (`-t`) ya da en az bir yanı Trit olan çarpım, toplam ve fark (`t * u`,
    /// `t * x`, `x * t`, `t ± u`). Trit ile Trit olmayan bir değişkenin
    /// toplamı tip denetiminde hatadır; literal Trit'in tipini alır
    /// (`t + 1`, §4). Trit'i tanıyan, çarpımın seçici olarak basılıp
    /// basılmayacağına da karar veren `is_trit`'tir (trit.rs).
    fn is_trit_arith(&self, idx: Idx<Expr>) -> bool {
        match &self.ast.exprs[idx].kind {
            ExprKind::Unary {
                op: UnOp::Neg,
                operand,
            } => self.is_trit(*operand),
            ExprKind::Binary {
                op: BinOp::Add | BinOp::Sub | BinOp::Mul,
                lhs,
                rhs,
            } => self.is_trit(*lhs) || self.is_trit(*rhs),
            ExprKind::Unary { .. }
            | ExprKind::Binary { .. }
            | ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => false,
        }
    }

    /// Trit aritmetiğinin aralığı: tip denetiminin ifadeye verdiği
    /// genişlik ve işaret (#463, ADR-0145). Somut tipte aralık tek
    /// genişliktir; esnek işlenenli çarpımda (`t * (a + b)`) tablo doğal
    /// genişliği taşır, alt uç da odur (ADR-0144 §2: aralığı Trit'te
    /// tanımlı değil). Cevap yoksa E2005 ve `None`.
    ///
    /// `Trit × iN`'de okunan, iN yanının değeridir (§3.3: çarpım iN'dir).
    /// Çarpımın kendi kaydı değil: çarpım itilen bir aritmetiğin
    /// işleneniyse tip denetimi ona hedef tipi kaydeder (ADR-0041,
    /// `widen_operands`); çarpım ise iN'de hesaplanır ve sarar (ADR-0145
    /// Karar 8).
    fn checked_trit_range(&mut self, idx: Idx<Expr>) -> Option<WidthRange> {
        let read = self.trit_product_int_side(idx).unwrap_or(idx);
        match self.checked_value(read) {
            Some(CheckedValue::Bits { width, signed }) => {
                Some(WidthRange::exact(Width { width, signed }))
            }
            Some(CheckedValue::Struct(_) | CheckedValue::NoWidth) | None => {
                self.error(
                    ErrorCode::E2005,
                    lstr!(
                        en: "cannot determine the width of this Trit operation";
                        tr: "bu Trit işleminin genişliği belirlenemiyor"
                    ),
                    self.ast.exprs[idx].span,
                    &lstr!(
                        en: "give the operands a type with a width, for example x as i8";
                        tr: "işlenenlere genişliği olan bir tip verin, örneğin x as i8"
                    ),
                );
                None
            }
        }
    }

    /// Tip denetiminin tablosunda ifadenin tipi Trit mi (#468); fn
    /// açılımının kopyası gövdedeki özgün düğümünkini okur
    /// ([`Emitter::checked_value`] gibi).
    pub(crate) fn checked_trit(&self, idx: Idx<Expr>) -> bool {
        let table = self.checked;
        let span = self.ast.exprs[idx].span;
        table.is_trit(idx, span)
            || self
                .inline_notes
                .origins
                .get(&idx)
                .is_some_and(|&origin| table.is_trit(origin, self.ast.exprs[origin].span))
    }

    /// Trit literali taşıyan ama tipi Trit olmayan literal ağacı (#626):
    /// generic `const S : Trit` parametresinin yerine geçen literal Trit'tir
    /// (#468), onunla kurulan `S + 1`, `S - 1`, `S + S` tip denetiminde Trit
    /// aritmetiğidir (§3.3: i3), aynı yerdeki Trit sinyalininki gibi. Böyle
    /// bir ağaç literal değildir: bağlamın genişliğine katlanmaz, karşı
    /// yanın genişliğine uyarlanmaz; genişliği tablodandır (`is_trit_arith`).
    /// Tipi Trit olan ağaç (`S * 1`, `-S`) değeri Trit'in kümesinde kaldığı
    /// için literal gibi yazılmaya devam eder.
    pub(crate) fn is_trit_literal_arith(&self, idx: Idx<Expr>) -> bool {
        !self.checked_trit(idx) && self.holds_trit_literal(idx)
    }

    /// Literal ağacının (tekli `-`/`~` ve ikili işlemler boyunca) bir yaprağı
    /// tablodaki tipi Trit olan literal mi.
    fn holds_trit_literal(&self, idx: Idx<Expr>) -> bool {
        match &self.ast.exprs[idx].kind {
            ExprKind::IntLit { suffix: None, .. } => self.checked_trit(idx),
            ExprKind::Unary {
                op: UnOp::Neg | UnOp::BitNot,
                operand,
            } => self.holds_trit_literal(*operand),
            ExprKind::Binary { lhs, rhs, .. } => {
                self.holds_trit_literal(*lhs) || self.holds_trit_literal(*rhs)
            }
            ExprKind::IntLit { .. }
            | ExprKind::Unary { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => false,
        }
    }

    /// Tipi Trit olan ifadenin tablodaki genişliği ve işareti (#468): generic
    /// `const S : Trit` parametresinin literali ve onunla katlanan literal
    /// ağacı (`S * 1`, `-S`) bağlamı olmayan yerde (seçicinin `S == ...`'i,
    /// karşılaştırma) bu genişlikte yazılır. Trit'in genişliğini üretici
    /// yazmaz, okur (ADR-0139). Tipi Trit olmayan ifade `None`.
    pub(crate) fn checked_trit_sig(&self, idx: Idx<Expr>) -> Option<Sig> {
        if !self.checked_trit(idx) {
            return None;
        }
        match self.checked_value(idx)? {
            CheckedValue::Bits { width, signed } => Some(Sig { width, signed }),
            CheckedValue::Struct(_) | CheckedValue::NoWidth => None,
        }
    }

    /// Tip denetiminin ifadeye verdiği değer (ADR-0141). fn açılımının
    /// kopyası (ADR-0081) gövdedeki özgün düğümün değerini okur: fn generic
    /// değildir, gövde parametrelerin bildirilen tipleriyle bir kez denetlenir.
    pub(crate) fn checked_value(&self, idx: Idx<Expr>) -> Option<CheckedValue> {
        let table = self.checked;
        let span = self.ast.exprs[idx].span;
        table.expr(idx, span).or_else(|| {
            // Köken gövdedeki özgün düğümdür; kopyada aynı indekste durur.
            // Konum kökeninkidir: parametrenin yerine geçen kopya argümanın
            // konumunu taşır (ADR-0081).
            let origin = *self.inline_notes.origins.get(&idx)?;
            table.expr(origin, self.ast.exprs[origin].span)
        })
    }
}

/// Üreticinin genişlik kuralına verdiği olgular (`volt_ast::op_width`).
impl<'a> WidthFacts<'a> for Emitter<'a> {
    fn ast(&self) -> &'a volt_ast::SourceFile {
        self.ast
    }

    fn given_range(&mut self, e: Idx<Expr>) -> Option<Option<WidthRange>> {
        // Toplu sabitin yaprağı skaler sabit gibi bildirilen tipindedir,
        // esnek aralığı yoktur (#600).
        if self.const_leaves.contains_key(&e) {
            return Some(self.width_of(e).map(|s| WidthRange::exact(s.into())));
        }
        self.is_trit_arith(e).then(|| self.checked_trit_range(e))
    }

    fn leaf_range(&mut self, e: Idx<Expr>) -> Option<WidthRange> {
        let sig = self.width_of(e)?;
        // Esnek aralığın alt ucu yalnız tipsiz yerelde ve tipsiz modül
        // `let`'inde vardır; ad kapsam zinciriyle çözülür (scope.rs).
        let lo = if matches!(self.ast.exprs[e].kind, ExprKind::Path(_)) {
            match self.resolve(e) {
                Res::Local(i) => Some(self.proc.locals[i].lo),
                Res::Module => self
                    .module_path(e)
                    .and_then(|n| self.flex_lets.get(n).copied()),
                Res::Loop(_) | Res::Const { .. } | Res::Unbound => None,
            }
        } else {
            None
        };
        Some(WidthRange {
            signed: sig.signed,
            lo: lo.unwrap_or(sig.width).min(sig.width),
            hi: sig.width,
        })
    }

    fn rough_width(&mut self, e: Idx<Expr>) -> Option<Width> {
        self.width_of(e).map(Width::from)
    }

    fn is_written_as_literal(&self, e: Idx<Expr>) -> bool {
        self.const_leaves.contains_key(&e)
    }

    fn is_trit_product(&self, e: Idx<Expr>) -> bool {
        self.trit_product_int_side(e).is_some()
    }

    fn is_folded(&self, e: Idx<Expr>) -> bool {
        self.eval_const(e).is_some()
    }

    fn adapts(&self, e: Idx<Expr>) -> bool {
        // `S + 1` (S : Trit generic) literal değildir: i3'tür (#626);
        // değeri sorulmaz.
        !self.is_trit_literal_arith(e)
            && (matches!(self.ast.exprs[e].kind, ExprKind::IntLit { .. })
                || self.eval_const(e).is_some())
    }
}

/// Okunan genişlik: bağlam telden darsa yalnız alt bitler okunur.
fn demand(width: u32, ctx: Option<Sig>) -> u32 {
    match ctx {
        Some(c) if c.width < width => c.width,
        _ => width,
    }
}

/// Taşma biti hiç okunmayan esnek `let` bildirimi: Verilator -Wall
/// UNUSEDSIGNAL susturmasıyla sarılır (struct yaprağıyla aynı biçim).
pub(crate) fn silence_unused_carry(ind: &str, name: &str, line: &str) -> String {
    format!(
        "{ind}// carry bit of '{name}' unused in this module (ADR-0025)\n\
         {ind}// verilator lint_off UNUSEDSIGNAL\n\
         {line}\n\
         {ind}// verilator lint_on UNUSEDSIGNAL"
    )
}

impl Emitter<'_> {
    /// Modül `let`ine başvuru: esnekse okunan genişlik kaydedilir.
    pub(crate) fn note_let_use(&mut self, name: &str, ctx: Option<Sig>) {
        if !self.flex_lets.contains_key(name) || self.local(name).is_some() {
            return;
        }
        let Some(sig) = self.symbols.get(name).copied() else {
            return;
        };
        let read = demand(sig.width, ctx);
        let entry = self.flex_demand.entry(name.to_string()).or_insert(0);
        *entry = (*entry).max(read);
    }

    /// Süreç yereline (`proc.locals[i]`) başvuru: okunan genişlik
    /// kaydedilir.
    pub(crate) fn note_local_use(&mut self, i: usize, ctx: Option<Sig>) {
        let local = &mut self.proc.locals[i];
        local.read = local.read.max(demand(local.sig.width, ctx));
    }

    /// Gövde üretildikten sonra: taşma biti hiç okunmayan modül
    /// `let`lerinin bildirimleri susturulur.
    pub(crate) fn silence_unread_carries(&mut self, chunks: &mut [String]) {
        for (name, line) in std::mem::take(&mut self.flex_decls) {
            let Some(sig) = self.symbols.get(&name).copied() else {
                continue;
            };
            if self.flex_demand.get(&name).copied().unwrap_or(0) >= sig.width {
                continue;
            }
            let wrapped = silence_unused_carry("    ", &name, &line);
            if let Some(chunk) = chunks.iter_mut().find(|c| c.lines().any(|l| l == line)) {
                *chunk = chunk
                    .lines()
                    .map(|l| if l == line { wrapped.as_str() } else { l })
                    .collect::<Vec<_>>()
                    .join("\n");
            }
        }
    }
}
