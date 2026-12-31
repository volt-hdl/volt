//! İfade üretimi ve kaba genişlik çıkarımı (sv-mapping.md §5, §6, §10).
//!
//! F0 kuralı: ifade genişliği = operandların en genişi. Gerçek tip
//! çıkarımı (taşma genişlemesi dahil) F2'de HIR'a taşınacak.
//!
//! ADR-0041: genişleme AÇIK basılır. Aritmetik operand, hedef bağlamdan
//! dar ve aynı işaretli bir atom (sinyal, dizi elemanı, örnek çıkışı)
//! ise SystemVerilog boyut dönüşümüyle sarılır: `32'(taps_r[0])`.
//! Literaller doğrudan bağlam genişliğiyle boyutlanır. Böylece
//! Verilator `-Wall` WIDTHEXPAND uyarısı üretmez ve genişleme SV
//! bağlam kurallarına değil metne yazılır.

use std::cmp::Ordering;

use volt_ast::bit_width::Scalar;
use volt_ast::op_width::{self, is_bitwise, Width};
pub(crate) use volt_ast::op_width::{is_arith, value_arms};
use volt_ast::{BinOp, Expr, ExprKind, Idx, LetDecl, MatchArmBody, NumBase, TypeRefKind, UnOp};
use volt_diagnostics::{lstr, ErrorCode};

use crate::scope::Res;
use crate::sv_region::Cut;
use crate::Emitter;

/// Sinyal genişliği ve işareti.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sig {
    pub width: u32,
    pub signed: bool,
}

impl From<Width> for Sig {
    fn from(w: Width) -> Self {
        Sig {
            width: w.width,
            signed: w.signed,
        }
    }
}

impl From<Sig> for Width {
    fn from(s: Sig) -> Self {
        Width {
            width: s.width,
            signed: s.signed,
        }
    }
}

impl Sig {
    /// Tek bitlik işaretsiz sinyal: `bool`, saat ve reset (genişlik
    /// `Scalar`'dan, #436), senkronizör aşaması.
    pub(crate) const BIT: Sig = Sig {
        width: Scalar::Bool.bits(),
        signed: false,
    };

    /// `logic [7:0]` / `logic signed [15:0]` / `logic` (§2).
    pub fn decl_type(&self) -> String {
        match (self.width, self.signed) {
            (1, false) => "logic".to_string(),
            (w, false) => format!("logic [{}:0]", w - 1),
            (w, true) => format!("logic signed [{}:0]", w - 1),
        }
    }

    /// `wire ` bildirimindeki aralık öneki: `[8:0] ` veya boş.
    pub fn wire_prefix(&self) -> String {
        match (self.width, self.signed) {
            (1, false) => String::new(),
            (w, false) => format!("[{}:0] ", w - 1),
            (w, true) => format!("signed [{}:0] ", w - 1),
        }
    }
}

/// Paketlenmiş dizi değeri (`Emitter::packed_view`): eleman imzası, eleman
/// seçiminin tabanı ve dizinin tabandaki ilk biti.
#[derive(Debug, Clone, Copy)]
struct PackedView {
    elem: Sig,
    base: Idx<Expr>,
    offset: u32,
}

/// Bildirilen imza bağlamdan dar ve aynı işaretliyse bağlam kazanır
/// (literal doğrudan hedef genişliğiyle boyutlanır — ADR-0041).
pub(crate) fn widen_sig(declared: Option<Sig>, ctx: Option<Sig>) -> Option<Sig> {
    match (declared, ctx) {
        (Some(d), Some(c)) if c.signed == d.signed && c.width > d.width => Some(c),
        (d, c) => d.or(c),
    }
}

/// SV çıktısında parantez kararı için öncelik — HEDEF dilin tablosu
/// (IEEE 1800-2017 §11.3.2, Tablo 11-2), Volt'unki DEĞİL (ADR-0057).
/// İki tablo tek yerde ayrışır: Volt'ta `&` `^` `|` karşılaştırmadan
/// sıkı bağlanır (ADR-0013 §2.2), SV'de C mirası olarak gevşek. Volt
/// sırası kullanılırsa `(a & b) == 0` parantezsiz basılır ve SV bunu
/// `a & (b == 0)` okur — sessiz yanlış derleme.
pub(crate) fn sv_prec(op: BinOp) -> u8 {
    match op {
        // İmplikasyon SV'de `!a || b` olarak açıldığından || düzeyinde.
        BinOp::Imp => 1,
        BinOp::Or => 1,
        BinOp::And => 2,
        BinOp::BitOr => 3,
        BinOp::BitXor => 4,
        BinOp::BitAnd => 5,
        BinOp::Eq | BinOp::Ne => 6,
        BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => 7,
        BinOp::Shl | BinOp::Shr => 8,
        BinOp::Add | BinOp::Sub => 9,
        BinOp::Mul | BinOp::Div | BinOp::Rem => 10,
    }
}

pub(crate) fn is_comparison(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge
    )
}

pub(crate) const PREC_TERNARY: u8 = 0;
pub(crate) const PREC_UNARY: u8 = 11;
pub(crate) const PREC_ATOM: u8 = 12;

/// Negatif literal (`-16'sd2`) operand konumunda parantezlenir.
fn lit_prec(text: &str) -> u8 {
    if text.starts_with('-') {
        PREC_TERNARY
    } else {
        PREC_ATOM
    }
}

/// İfadenin içinde bulunduğu SV bölgesiyle ilişkisi (`sv_region.rs`).
#[derive(PartialEq, Eq)]
enum Place {
    /// İşlem, kol, dönüşüm, ad ve literal: bağlam içeri akar. Mantık
    /// işleminin yanları `bool`'dur ya da karşılaştırmadır.
    Inside,
    /// Karşılaştırma: iki yanı ayrı bir bölgedir, sonucu 1 bittir.
    Root,
    /// Seçim, çağrı, birleştirme: içindekiler yazıldıkları yerde kendi
    /// bölgelerini başlatır.
    Boundary,
}

fn region_place(kind: &ExprKind) -> Place {
    match kind {
        ExprKind::Binary { op, .. } if is_comparison(*op) => Place::Root,
        ExprKind::Binary { .. }
        | ExprKind::Unary { .. }
        | ExprKind::IntLit { .. }
        | ExprKind::If { .. }
        | ExprKind::Match { .. }
        | ExprKind::Cast { .. }
        // Sabitin adı, alanı ya da elemanı literal olarak yazılabilir.
        | ExprKind::Path(_)
        | ExprKind::Index { .. }
        | ExprKind::Field { .. } => Place::Inside,
        ExprKind::BoolLit(_)
        | ExprKind::StringLit(_)
        | ExprKind::Range { .. }
        | ExprKind::PartSelect { .. }
        | ExprKind::Call { .. }
        | ExprKind::StructLit { .. }
        | ExprKind::ArrayLit(_)
        | ExprKind::TupleLit(_)
        | ExprKind::Concat(_)
        | ExprKind::Todo { .. }
        | ExprKind::Error => Place::Boundary,
    }
}

/// Metninin genişliği işlenenlerininki olan ifade: onu işlenenleri ya da
/// `emit_cast` ölçer. Ötekinin genişliği kendi tipidir.
fn carries_context(kind: &ExprKind) -> bool {
    matches!(kind, ExprKind::Binary { op, .. } if !is_comparison_or_logical(*op))
        || matches!(
            kind,
            ExprKind::Unary {
                op: UnOp::Neg | UnOp::BitNot,
                ..
            } | ExprKind::If { .. }
                | ExprKind::Match { .. }
                | ExprKind::Cast { .. }
        )
}

/// Kendi genişliğini taşıyan ifade bağlamına nasıl uyar (`widen_if_narrow`).
enum Fit {
    /// Metin olduğu gibi kalır.
    Bare,
    /// Bağlamdan dar: boyut dönüşümüyle genişler.
    Widen { signed: bool, target: u32 },
    /// Bağlamdan geniş (`src` bit): boyut dönüşümüyle kesilir.
    Cut { src: u32, target: u32 },
}

/// İşaret farkında metne dokunulmaz.
fn fit_width(own: Sig, target: Sig) -> Fit {
    if own.signed != target.signed {
        return Fit::Bare;
    }
    match own.width.cmp(&target.width) {
        Ordering::Equal => Fit::Bare,
        Ordering::Less => Fit::Widen {
            signed: own.signed,
            target: target.width,
        },
        Ordering::Greater => Fit::Cut {
            src: own.width,
            target: target.width,
        },
    }
}

/// `9'(a)` biçimi: ondalık genişlik + `'(` (boyut dönüşümü).
fn starts_with_size_cast(text: &str) -> bool {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && text[digits..].starts_with("'(")
}

/// Metnin tamamı tek bir boyut dönüşümü mü (`4'($unsigned(~p))`; `4'(x) -
/// 4'(y)` değil)? Dönüşümün parantezi metnin son karakterinde kapanır.
fn is_whole_size_cast(text: &str) -> bool {
    if !starts_with_size_cast(text) {
        return false;
    }
    let open = text.find("'(").expect("starts_with_size_cast") + 1;
    let mut depth = 0usize;
    for (i, b) in text.bytes().enumerate().skip(open) {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1 == text.len();
                }
            }
            _ => {}
        }
    }
    false
}

/// İki literalin aritmetiği, `i128`'de (const-eval.md §4 `checked_*`);
/// taşma ya da bölen 0 `None`. Aritmetik olmayan işleç de `None`.
fn literal_op(op: BinOp, l: i128, r: i128) -> Option<i128> {
    match op {
        BinOp::Add => l.checked_add(r),
        BinOp::Sub => l.checked_sub(r),
        BinOp::Mul => l.checked_mul(r),
        BinOp::Div => l.checked_div(r),
        BinOp::Rem => l.checked_rem(r),
        BinOp::BitAnd
        | BinOp::BitOr
        | BinOp::BitXor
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
    }
}

/// 2^width - 1; 128 bitten genişi `u128`'e sığmaz.
fn ones(width: u32) -> Option<u128> {
    u128::MAX.checked_shr(128u32.checked_sub(width)?)
}

/// [`literal_op`], bit işlemleriyle; taşma `None`. Kaydırmalı ağaç
/// katlanmaz, E2005 alır (ADR-0197 Karar 1).
fn exact_op(op: BinOp, l: i128, r: i128) -> Option<i128> {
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

fn is_shift(op: BinOp) -> bool {
    matches!(op, BinOp::Shl | BinOp::Shr)
}

fn is_comparison_or_logical(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq
            | BinOp::Ne
            | BinOp::Lt
            | BinOp::Gt
            | BinOp::Le
            | BinOp::Ge
            | BinOp::And
            | BinOp::Or
            | BinOp::Imp
    )
}

impl<'a> Emitter<'a> {
    // ═══ Sabit değerlendirme (bits<N>, aralık genişliği) ══════════

    /// Derleme zamanı tam sayı değeri (i128 — negatif sabitler dahil):
    /// ortak değerlendirici (`volt_ast::const_eval`), adlar bu noktanın
    /// kapsam zinciriyle çözülür (scope.rs). Test dili ve düzenler aynı
    /// fonksiyonu üst düzey kapsamla çağırır (#376, ADR-0132).
    /// `const-shadow` özelliğinde (yalnız testler) sonuç, çağıranın yeriyle
    /// birlikte tip denetiminin değeriyle karşılaştırılmak üzere kaydedilir
    /// (ADR-0171); çıktı değişmez.
    #[cfg_attr(feature = "const-shadow", track_caller)]
    pub(crate) fn eval_const(&self, idx: Idx<Expr>) -> Option<i128> {
        // Toplu sabitin yaprağı (ya da kullanım yerine kopyası) bildirimdeki
        // ifadenin değeridir, kök kapsamda (#600).
        let idx = self.const_leaves.get(&idx).map_or(idx, |leaf| leaf.origin);
        let value = volt_ast::const_eval::eval(self.ast, self, idx).ok();
        #[cfg(feature = "const-shadow")]
        self.note_const(idx, None, std::panic::Location::caller(), value);
        value
    }

    /// Tip denetiminin ifadeye verdiği sabit değer (ADR-0141, ADR-0183):
    /// ortak değerlendiricinin yerine tablodan okuyan yerlerin okuyucusu.
    /// Toplu sabitin yaprağı bildirimdeki ifadedir (`eval_const` gibi).
    /// İfade kök AST'nin aynı indeksli ve aynı konumlu düğümüyse onun değeri;
    /// değilse fn açılımının kopyası gövdedeki özgün düğümün değerini okur
    /// ([`Emitter::checked_value`] gibi). Değer bu yinelemenin zinciriyle
    /// okunur: açık döngülerden ifadenin okudukları (#644, ADR-0182). `None`:
    /// tip denetimi bu ifadeye değer vermedi; çağıran bugünkü tanısını verir,
    /// değer tahmin etmez (ADR-0141 Karar 5).
    pub(crate) fn table_const(&self, idx: Idx<Expr>) -> Option<i128> {
        use volt_ast::checked::{CheckedConst, LoopChain};
        let idx = self.const_leaves.get(&idx).map_or(idx, |leaf| leaf.origin);
        let read = LoopChain::reads(self.ast, idx, |e| self.loop_var_declared(e));
        let chain = LoopChain::of(&read, self.loop_vars.iter().map(|l| (l.declared, l.value)));
        let table = self.checked;
        table
            .const_value_in(idx, self.ast.exprs[idx].span, &chain)
            .or_else(|| {
                let origin = *self.inline_notes.origins.get(&idx)?;
                table.const_value_in(origin, self.ast.exprs[origin].span, &chain)
            })
            .map(CheckedConst::as_int)
    }

    /// Sabit gölgesinin kaydı (ADR-0171): fn açılımının kopya düğümü
    /// özgün düğümüyle.
    #[cfg(feature = "const-shadow")]
    pub(crate) fn note_const(
        &self,
        idx: Idx<Expr>,
        site: Option<&'static str>,
        caller: &'static std::panic::Location<'static>,
        value: Option<i128>,
    ) {
        let origin = self.inline_notes.origins.get(&idx).copied();
        // Yineleme zinciri (#644): açık döngüler dıştan içe, okunan
        // değişkenler bu noktanın ad çözümüyle.
        use volt_ast::checked::LoopChain;
        let read = LoopChain::reads(self.ast, idx, |e| self.loop_var_declared(e));
        let chain = LoopChain::of(&read, self.loop_vars.iter().map(|l| (l.declared, l.value)));
        crate::const_shadow::note(self.ast, idx, origin, site, caller, value, chain);
    }

    /// Literal aritmetiğinin tam değeri (#144; type-inference.md §3.3,
    /// §4; const-eval.md §1, §4): yalnız soneksiz literal, döngü
    /// değişkeni (`Res::Loop`) ve `+ - * / %`, tekli `-` taşıyan, en az bir
    /// ikili aritmetik işlemli ağaç. Değer `i128`'de hesaplanır, ara
    /// değerler kesilmez; `/` ve `%` sıfıra doğru. Sığma denetimi (E2010)
    /// ve sıfıra bölme (E2023) tip denetiminindir; bölen 0 ya da taşma
    /// `None` (ağaç olduğu gibi yazılır, tanı zaten verildi). Derinlik
    /// sınırı yoktur: tip denetimi ağacın tamamını katlayıp denetler,
    /// burada kesilen bir ağaç eski yola (her literal bağlamın genişliğinde)
    /// döner ve yanlış değer verirdi.
    #[cfg_attr(feature = "const-shadow", track_caller)]
    pub(crate) fn fold_literal_arith(&self, idx: Idx<Expr>) -> Option<i128> {
        // Generic Trit literaliyle kurulan ve tipi Trit olmayan ağaç (`S +
        // 1`, i3) Trit aritmetiğidir: Trit sinyaliyle aynı yoldan yazılır
        // (#626).
        if !self.has_literal_binary(idx) || self.is_trit_literal_arith(idx) {
            return None;
        }
        let value = self.literal_value(idx);
        #[cfg(feature = "const-shadow")]
        self.note_const(
            idx,
            Some("fold_literal_arith"),
            std::panic::Location::caller(),
            value,
        );
        value
    }

    /// Ağaçta (tekli `-`'lerin altında) bir ikili aritmetik işlem var mı.
    fn has_literal_binary(&self, idx: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[idx].kind;
        if let ExprKind::Binary { op, .. } = kind {
            return is_arith(*op);
        }
        if let ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } = kind
        {
            return self.has_literal_binary(*operand);
        }
        false
    }

    /// `at` genişliğindeki işlemin literal işlenenlerindeki `~`'lerin
    /// bağlamı (ADR-0197 Karar 2): öteki işlenenin tipi, koşullu ifadenin
    /// literal kolunda ifadenin kendi tipi. İşlem ondan genişse `~`
    /// işlemin genişliğinde alınamaz (`(a + ~1) as u16`, #798). İşaretli
    /// `~` her genişlikte -1 - x'tir. İşaretlenen düğümler geri verilir.
    fn mark_inverted_literals(
        &mut self,
        op: BinOp,
        sides: [Idx<Expr>; 2],
        at: Sig,
        pushed: bool,
    ) -> Vec<Idx<Expr>> {
        let mut marked = Vec::new();
        let literal = sides.map(|s| self.is_literal_tree(s));
        if at.signed || is_shift(op) {
            return marked;
        }
        for (i, side) in sides.into_iter().enumerate() {
            if literal[i] && pushed {
                continue;
            }
            let typed = if literal[i] { sides[1 - i] } else { side };
            let Some(range) = op_width::int_range(self, typed) else {
                continue;
            };
            let own = at.width.clamp(range.lo, range.hi);
            self.mark_inverted(side, own, &mut marked);
        }
        marked
    }

    fn mark_inverted(&mut self, idx: Idx<Expr>, width: u32, marked: &mut Vec<Idx<Expr>>) {
        let ast = self.ast;
        let kind = &ast.exprs[idx].kind;
        let literal = self.is_literal_tree(idx);
        if literal && self.has_inversion(idx) {
            self.inverted_at.insert(idx, width);
            marked.push(idx);
        }
        if let ExprKind::Unary { operand, .. } = kind {
            self.mark_inverted(*operand, width, marked);
        } else if let ExprKind::Binary { lhs, rhs, .. } = kind {
            // Literal olmayan işlem işlenenlerini kendisi işaretler.
            if literal {
                self.mark_inverted(*lhs, width, marked);
                self.mark_inverted(*rhs, width, marked);
            }
        }
        for arm in value_arms(kind).unwrap_or_default() {
            self.mark_inverted(arm, width, marked);
        }
    }

    fn has_inversion(&self, idx: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[idx].kind;
        if let ExprKind::Unary { op, operand } = kind {
            return *op == UnOp::BitNot || self.has_inversion(*operand);
        }
        if let ExprKind::Binary { lhs, rhs, .. } = kind {
            return self.has_inversion(*lhs) || self.has_inversion(*rhs);
        }
        value_arms(kind)
            .unwrap_or_default()
            .into_iter()
            .any(|a| self.has_inversion(a))
    }

    /// İşaretlenen literal ağacının kesin değeri; kolu olan ağacın tek
    /// değeri yoktur.
    fn inverted_literal_value(&self, idx: Idx<Expr>, ctx: Option<Sig>) -> Option<i128> {
        let width = self.inverted_below(idx, ctx)?;
        self.exact_literal(idx, width)
    }

    /// İşaretlenen düğümün bağlamı, yazıldığı genişlikten darsa. Kendi
    /// genişliğinde yalıtılan koşullu ifadede `~` olduğu gibi yazılır.
    fn inverted_below(&self, idx: Idx<Expr>, ctx: Option<Sig>) -> Option<u32> {
        let own = *self.inverted_at.get(&idx)?;
        ctx.is_some_and(|c| own < c.width).then_some(own)
    }

    fn exact_literal(&self, idx: Idx<Expr>, width: u32) -> Option<i128> {
        let kind = &self.ast.exprs[idx].kind;
        if let ExprKind::Unary { op, operand } = kind {
            let value = self.exact_literal(*operand, width)?;
            return match op {
                UnOp::BitNot => i128::try_from(ones(width)?).ok()?.checked_sub(value),
                UnOp::Neg => value.checked_neg(),
                UnOp::Not => None,
            };
        }
        if let ExprKind::Binary { op, lhs, rhs } = kind {
            let l = self.exact_literal(*lhs, width)?;
            let r = self.exact_literal(*rhs, width)?;
            return exact_op(*op, l, r);
        }
        self.literal_value(idx)
    }

    fn literal_value(&self, idx: Idx<Expr>) -> Option<i128> {
        let kind = &self.ast.exprs[idx].kind;
        if let ExprKind::IntLit { value, suffix, .. } = kind {
            return suffix.is_none().then(|| i128::try_from(*value).ok())?;
        }
        if let ExprKind::Path(_) = kind {
            return match self.resolve(idx) {
                Res::Loop(v) => Some(v),
                Res::Local(_) | Res::Module | Res::Const { .. } | Res::Unbound => None,
            };
        }
        if let ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } = kind
        {
            return self.literal_value(*operand)?.checked_neg();
        }
        let ExprKind::Binary { op, lhs, rhs } = kind else {
            return None;
        };
        if !is_arith(*op) {
            return None;
        }
        let l = self.literal_value(*lhs)?;
        let r = self.literal_value(*rhs)?;
        literal_op(*op, l, r)
    }

    // ═══ Genişlik çıkarımı (kaba) ═════════════════════════════════

    /// İfadenin genişliği ve işareti. `width-shadow` özelliğinde (yalnız
    /// testler) sonuç tip denetiminin genişliğiyle karşılaştırılmak üzere
    /// kaydedilir (#407, ADR-0136); çıktı değişmez.
    pub(crate) fn width_of(&mut self, idx: Idx<Expr>) -> Option<Sig> {
        let sig = self.own_width(idx);
        #[cfg(feature = "width-shadow")]
        crate::width_shadow::note(self.ast, idx, sig);
        sig
    }

    fn own_width(&mut self, idx: Idx<Expr>) -> Option<Sig> {
        let ast = self.ast;
        // Toplu sabitin yaprağı skaler sabit gibi bildirilen tipindedir (#600).
        if let Some(ty) = self.const_leaves.get(&idx).map(|leaf| leaf.ty) {
            return self.sig_of_typeref(ty, ast.exprs[idx].span);
        }
        match &ast.exprs[idx].kind {
            ExprKind::IntLit { suffix, .. } => suffix
                .map(suffix_sig)
                .or_else(|| self.checked_trit_sig(idx)),
            ExprKind::BoolLit(_) => Some(Sig::BIT),
            ExprKind::Path(path) if path.segments.len() >= 2 => self.enum_variant_sig(path),
            ExprKind::Path(path) => {
                let ty = match self.resolve(idx) {
                    Res::Local(i) => return Some(self.proc.locals[i].sig),
                    Res::Module => return self.symbols.get(&path.segments.first()?.text).copied(),
                    // Döngü değişkeni bağlamla boyutlanan literal gibidir.
                    Res::Loop(_) | Res::Unbound => return None,
                    // Üst düzey const: genişlik bildirilen tipinden gelir.
                    Res::Const { ty, .. } => ty,
                };
                if matches!(
                    ast.types[crate::alias::resolve(ast, ty)].kind,
                    TypeRefKind::Array { .. }
                ) {
                    return None; // dizi sabiti: yalnız indeksle kullanılır
                }
                let span = ast.exprs[idx].span;
                self.sig_of_typeref(ty, span)
            }
            ExprKind::Binary { op, lhs, rhs } => {
                if is_comparison_or_logical(*op) {
                    return Some(Sig::BIT);
                }
                // Kaydırma sonucu SOL operandın genişlik ve işaretini taşır
                // (ADR-0036) — miktar operandı sonucu etkilemez. İşaret bilgisi
                // doğru olmalı ki `(x as i32) >> n` üstündeki `as u32` cast'i
                // $unsigned sınırını üretsin (SV bağlam sızıntısına karşı).
                if matches!(op, BinOp::Shl | BinOp::Shr) {
                    let lhs = *lhs;
                    return self.width_of(lhs);
                }
                let (lhs, rhs) = (*lhs, *rhs);
                if let Some(sig) = self.trit_sum_sig(*op, lhs, rhs) {
                    return Some(sig);
                }
                match (self.width_of(lhs), self.width_of(rhs)) {
                    (Some(l), Some(r)) => Some(Sig {
                        width: l.width.max(r.width),
                        signed: l.signed && r.signed,
                    }),
                    (Some(s), None) | (None, Some(s)) => Some(s),
                    (None, None) => None,
                }
            }
            ExprKind::Unary { op: UnOp::Not, .. } => Some(Sig::BIT),
            ExprKind::Unary { operand, .. } => {
                let operand = *operand;
                self.width_of(operand)
            }
            // Dizi tabanında indeks ELEMANI seçer (ADR-0035); dizi sabiti
            // de eleman imzasını taşır (ADR-0041); bit seçimi 1 bittir.
            ExprKind::Index { base, .. } => {
                let base = *base;
                if let Some(name) = self.module_path(base) {
                    if self.array_dims.contains_key(name) {
                        return self.symbols.get(name).copied();
                    }
                }
                // Paketlenmiş dizi: eleman imzası (ADR-0056, `packed_view`).
                if let Some(view) = self.packed_view(base) {
                    return Some(view.elem);
                }
                if let Some(name) = self.const_array_at(base) {
                    if let Some((sig, _, _)) = self.array_const_info(name) {
                        return Some(sig);
                    }
                }
                Some(Sig {
                    width: 1,
                    signed: false,
                })
            }
            ExprKind::Range { hi, lo, .. } => {
                let (hi, lo) = (self.eval_const(*hi)?, self.eval_const(*lo)?);
                Some(Sig {
                    width: (hi.saturating_sub(lo) + 1) as u32,
                    signed: false,
                })
            }
            ExprKind::PartSelect { width, .. } => {
                let w = self.eval_const(*width)?;
                Some(Sig {
                    width: w as u32,
                    signed: false,
                })
            }
            ExprKind::Cast { ty, .. } => {
                let span = ast.exprs[idx].span;
                let ty = *ty;
                self.sig_of_typeref(ty, span)
            }
            // `if` ve match ifadesi: ilk genişliği bilinen kol (ADR-0083,
            // `value_arms`).
            ExprKind::If { .. } | ExprKind::Match { .. } => value_arms(&ast.exprs[idx].kind)
                .unwrap_or_default()
                .into_iter()
                .find_map(|e| self.width_of(e)),
            // Yerleşik primitif ya da kullanıcı modülü örneği portu.
            ExprKind::Field { base, field } => {
                let (base, field) = (*base, field.text.clone());
                self.builtin_field_sig(base, &field)
                    .or_else(|| self.user_field_sig(base, &field))
            }
            // prev(x[, N]) (ADR-0040: `prev(x: T) -> T`): tip denetiminin
            // argümana verdiği genişlik ve işaret, yardımcı register'ınkiyle
            // aynı kaynaktan (#413). `prev_sig` öteki çağrılara cevap vermez.
            ExprKind::Call { .. } => self.prev_sig(idx),
            ExprKind::Error => None,
            // Struct indirgemesinin birleştirmesi (ADR-0077): yaprak
            // genişliklerinin toplamı, işaretsiz.
            ExprKind::Concat(parts) => {
                let tys: Vec<_> = parts.iter().map(|&(_, t)| t).collect();
                let mut width = 0;
                for t in tys {
                    width += self.leaf_sig(t, ast.exprs[idx].span)?.width;
                }
                Some(Sig {
                    width,
                    signed: false,
                })
            }
            // Paketlenmiş diziye yazılan literal bütün vektördür (#135);
            // dizi register'ınınki unpacked'tır, genişliği yoktur.
            ExprKind::ArrayLit(_) => self.packed_lits.get(&idx).map(|&(elem, len)| Sig {
                width: elem.width * len,
                signed: false,
            }),
            // F1 parser yapıları — SV üretimi sonraki aşamalarda
            ExprKind::StringLit(_)
            | ExprKind::StructLit { .. }
            | ExprKind::TupleLit(_)
            | ExprKind::Todo { .. } => None,
        }
    }

    /// Yerleşik primitif alan erişiminin genişliği: taban tek segmentli
    /// bir örnek adıysa port tablosundan okunur (ADR-0027/0029).
    pub(crate) fn builtin_field_sig(&self, base: Idx<Expr>, field: &str) -> Option<Sig> {
        use volt_ast::builtin::PortKind;
        let inst = self.module_path(base)?;
        let info = self.builtin_insts.get(inst)?;
        let port = info.prim.port(field)?;
        Some(match port.kind {
            PortKind::Data => info.data,
            PortKind::Bool | PortKind::Clock => Sig::BIT,
            PortKind::Addr => Sig {
                width: info.dim.trailing_zeros(),
                signed: false,
            },
            PortKind::Dim => Sig {
                width: info.dim as u32,
                signed: false,
            },
            PortKind::Taps => Sig {
                width: info.dim as u32 * info.data.width,
                signed: false,
            },
        })
    }

    // ═══ Paketlenmiş dizi elemanı (ADR-0056) ══════════════════════

    /// `e` paketlenmiş bir dizi değeri mi: modülün paketlenmiş port, tel ve
    /// register dizisi; kullanıcı modülü örneğinin dizi tipli çıkışı
    /// (`u.v`, struct çıkışının dizi alanı `u.o_a`); struct'ın dizi
    /// yaprağının ham değerden dilimi (`raw[7:0]`, struct indirgemesinin
    /// notu); kolları paketlenmiş dizi olan `if`/`match`; paketlenmiş
    /// dizinin `prev()`'i. Eleman seçimi bunların hepsinde elemanı
    /// seçer (#618).
    fn packed_view(&mut self, e: Idx<Expr>) -> Option<PackedView> {
        let ast = self.ast;
        let whole = |elem| PackedView {
            elem,
            base: e,
            offset: 0,
        };
        match &ast.exprs[e].kind {
            ExprKind::Path(_) => {
                let name = self.module_path(e)?;
                self.packed_arrays.get(name).map(|&(elem, _)| whole(elem))
            }
            ExprKind::Field { base, field } => {
                let inst = crate::path_single(ast, *base)?;
                let info = self.user_insts.get(inst)?;
                info.arrays.get(&field.text).map(|&(elem, _)| whole(elem))
            }
            ExprKind::Range { base, lo, .. } => {
                let elem_ty = *self.struct_notes.array_slices.get(&e)?;
                let elem = self.sig_of_typeref(elem_ty, ast.exprs[e].span)?;
                let offset = u32::try_from(self.eval_const(*lo)?).ok()?;
                Some(PackedView {
                    elem,
                    base: *base,
                    offset,
                })
            }
            kind @ (ExprKind::If { .. } | ExprKind::Match { .. }) => value_arms(kind)
                .unwrap_or_default()
                .into_iter()
                .find_map(|arm| self.packed_view(arm))
                .map(|view| whole(view.elem)),
            ExprKind::Call { callee, args } if self.is_prev_call(*callee) => {
                let view = self.packed_view(*args.first()?)?;
                Some(whole(view.elem))
            }
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Index { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => None,
        }
    }

    /// Paketlenmiş dizinin `index` elemanı (ADR-0056): seçilebilen adda
    /// `a[W*i +: W]` (literal indekste katlanır), bileşik değerde
    /// `W'((v) >> W*i)`; işaretli eleman `$signed(...)` ile sarılır ki
    /// part-select'in işaretsizliği sızmasın.
    fn emit_packed_element(&mut self, view: PackedView, index: Idx<Expr>) -> String {
        let width = view.elem.width;
        let i = self.emit_plain(index);
        let start = crate::packed_start(&i, width, view.offset);
        let sel = if self.is_selectable_base(view.base) {
            let b = self.emit_prec(view.base, None, PREC_ATOM, false);
            format!("{b}[{start} +: {width}]")
        } else {
            self.cut_value(view.base, i128::from(width), start)
        };
        if view.elem.signed {
            format!("$signed({sel})")
        } else {
            sel
        }
    }

    // ═══ Açık genişleme (ADR-0041) ════════════════════════════════

    /// Genişletme sarmalanabilir atom mu: modül sinyali, dizi elemanı,
    /// örnek çıkışı, `prev()`. Literal ve sabitler bağlamla boyutlanır,
    /// cast kendi genişliğini taşır, bileşik ifadeye bağlam içeri akar.
    fn is_widen_atom(&self, idx: Idx<Expr>) -> bool {
        match &self.ast.exprs[idx].kind {
            ExprKind::Path(_) => self
                .module_path(idx)
                .is_some_and(|n| self.symbols.contains_key(n)),
            // Dizi sabiti elemanı literale katlanır — sarılmaz.
            ExprKind::Index { base, .. } => self.const_array_at(*base).is_none(),
            ExprKind::Field { .. } => true,
            ExprKind::Call { callee, .. } => self.is_prev_call(*callee),
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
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

    /// `text` (idx'in çıktısı) hedef bağlamdan dar ve aynı işaretliyse
    /// açıkça genişletilir (ADR-0041, ADR-0106 §6):
    /// - atom (sinyal, dizi elemanı, alan, `prev()`) ve değeri bağlamdan
    ///   etkilenmeyen kendi genişlikli ifade (seçim, dönüşüm, birleştirme):
    ///   `W'(text)`;
    /// - değeri bağlama göre DEĞİŞEN kendi genişlikli ifade (kaydırma, `~`):
    ///   `W'($unsigned(text))` / `W'($signed(text))`. SV'de boyut dönüşümü
    ///   içini hedef genişlikte hesaplar (Verilator 5.052'de ölçüldü:
    ///   `12'(a << 4)`, a = 8'hFF → `ff0`; Volt'ta `a << 4` u8'dir, `0f0`);
    ///   `$unsigned`/`$signed` argümanı kendi genişliğinde hesaplanır.
    fn widen_if_narrow(&mut self, idx: Idx<Expr>, text: String, ctx: Option<Sig>) -> String {
        let kind = &self.ast.exprs[idx].kind;
        // Aynı genişlikte, aynı işaretli dönüşüm bileşik işlenenini çıplak
        // basar (`p & q | r`): boyut dönüşümü bağlamı içeri iterdi,
        // Verilator içteki örtük genişlemeye WIDTHEXPAND verir (#123).
        // Böyle dönüşümlerden oluşan zincir de (`e as bits<8> as u8`, #303).
        let bare_cast = match kind {
            ExprKind::Cast { .. } => self.is_bare_cast(idx, &text),
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => false,
        };
        let isolate = bare_cast
            || matches!(
                kind,
                ExprKind::Binary {
                    op: BinOp::Shl | BinOp::Shr,
                    ..
                } | ExprKind::Unary {
                    op: UnOp::BitNot,
                    ..
                }
            );
        let self_sized = matches!(
            kind,
            ExprKind::Range { .. }
                | ExprKind::PartSelect { .. }
                | ExprKind::Cast { .. }
                | ExprKind::Concat(_)
        );
        // ADR-0081 ikame kipi: açılmış fn'in tipsiz `let`'i tel kipindeki
        // telin (`<fn>_<k>_<let>`) yerindedir; o tel gibi atomdur ve
        // genişliği doğal genişliğidir. Esnek aralığın kesişimine daraltan
        // işlem onu da daraltır (`8'(9'(a + b)) | c`, ADR-0025, #132).
        let inlined_let = self.inline_notes.self_sized.contains(&idx);
        let atom = self.is_widen_atom(idx) || self.is_local_path(idx) || inlined_let;
        if !(atom || isolate || self_sized) {
            return text;
        }
        let own = if isolate || inlined_let {
            self.natural_sig(idx)
        } else {
            self.width_of(idx)
        };
        let fit = self.fit_to(idx, own, ctx);
        match fit {
            Fit::Widen { signed, target } if isolate => {
                let sign = if signed { "$signed" } else { "$unsigned" };
                self.cast_at_region(target, &format!("{sign}({text})"))
            }
            Fit::Widen { target, .. } => self.cast_at_region(target, &text),
            // Doğal genişlikteki tipsiz `let` dar hedefe: taşma biti
            // bilerek atılır (ADR-0025), kesme açık yazılır. Kendi
            // genişliğini taşıyan ifade (kaydırma, seçim, dönüşüm) de: SV'de
            // geniş işlenen bağlamı genişletirdi (`(p | q << 4) == t`, #117).
            Fit::Cut { src, target } => {
                let cut = self.size_cast(target, src, &text);
                self.written = target;
                self.at_region(target, cut)
            }
            // Taşıyan işlem keser ve genişletir (`cut_garbling_operand`).
            Fit::Bare if matches!(self.cuts.get(&idx), Some(Cut::ByParent)) => text,
            // Bölgenin genişliğine genişler (#803).
            Fit::Bare => self.at_region(self.written, text),
        }
    }

    /// `widen_if_narrow`'un kaydırma ve `~` için kararı, metin yazılmadan:
    /// boyut dönüşümü alan işlenen kendi bölgesindedir. Öteki ifade ya
    /// bölgenin içindedir ya da kendi bölgesini kendisi kurar.
    fn fit(&mut self, idx: Idx<Expr>, ctx: Option<Sig>) -> Fit {
        let isolates = matches!(
            self.ast.exprs[idx].kind,
            ExprKind::Binary {
                op: BinOp::Shl | BinOp::Shr,
                ..
            } | ExprKind::Unary {
                op: UnOp::BitNot,
                ..
            }
        );
        let own = if isolates {
            self.natural_sig(idx)
        } else if matches!(self.ast.exprs[idx].kind, ExprKind::Cast { .. }) {
            self.width_of(idx)
        } else {
            None
        };
        self.fit_to(idx, own, ctx)
    }

    /// `own` genişliğindeki `idx` bağlamına nasıl uyar? Geniş bir Trit
    /// çarpımının yanındaki `<<` kesilmez (`whole_shl_operand`): tipinin
    /// genişliğindedir ve oradan genişler (`cut_shl`).
    fn fit_to(&self, idx: Idx<Expr>, own: Option<Sig>, ctx: Option<Sig>) -> Fit {
        match (own, ctx) {
            (Some(own), Some(ctx)) => match fit_width(own, ctx) {
                Fit::Cut { .. } if self.whole_shl == Some(idx) => Fit::Bare,
                fit @ (Fit::Bare | Fit::Widen { .. } | Fit::Cut { .. }) => fit,
            },
            _ => Fit::Bare,
        }
    }

    /// `text` (`idx` dönüşümünün çıktısı) sınırsız bir bileşik ifade mi?
    /// Aynı genişlikte ve aynı işaretli dönüşüm işlenenini olduğu gibi
    /// basar; böyle dönüşümlerden oluşan zincir (`e as bits<8> as u8`,
    /// `e as i8 as i8`) de en içteki işlenenin metnidir (#303). En içteki
    /// işlenen kendi genişliğini taşıyorsa (ad, alan, seçim, birleştirme,
    /// literal) metin sınırlıdır; zincirde iş yapan bir dönüşüm metni bir
    /// sınırla başlatır: `$signed(`/`$unsigned(` (işaret), `{`
    /// (birleştirme), `N'(` (boyut dönüşümü). Daha geniş bağlamda çıplak
    /// metin SV'de bağlam genişliğinde hesaplanırdı: çağıran onu
    /// `$signed`/`$unsigned` ile yalıtır.
    fn is_bare_cast(&self, idx: Idx<Expr>, text: &str) -> bool {
        let mut root = idx;
        while let ExprKind::Cast { expr, .. } = self.ast.exprs[root].kind {
            root = expr;
        }
        root != idx
            && !matches!(
                self.ast.exprs[root].kind,
                ExprKind::Path(_)
                    | ExprKind::Field { .. }
                    | ExprKind::Index { .. }
                    | ExprKind::Range { .. }
                    | ExprKind::PartSelect { .. }
                    | ExprKind::Concat(_)
                    | ExprKind::IntLit { .. }
            )
            && !text.starts_with('$')
            && !text.starts_with('{')
            && !starts_with_size_cast(text)
    }

    /// Bit düzeyi operand bağlamdan farklı genişlikteyse (tipsiz `let`in
    /// esnek aralığı, ADR-0025) boyut dönüşümüyle uydurulur.
    fn fit_bitwise_operand(
        &mut self,
        op: BinOp,
        operand: Idx<Expr>,
        text: String,
        ctx: Option<Sig>,
    ) -> String {
        // Kaydırmanın sol işleneni kendi genişliğindedir; geniş bir Trit
        // çarpımının yanında (`(r >> 2) & (t * (s * r))`) SV onu bölgenin
        // genişliğinde okur (#803).
        if is_bitwise(op) || is_shift(op) {
            self.widen_if_narrow(operand, text, ctx)
        } else {
            text
        }
    }

    /// Süreç yereline (blok `let`i) başvuru mu?
    fn is_local_path(&self, idx: Idx<Expr>) -> bool {
        matches!(self.resolve(idx), Res::Local(_))
    }

    /// `value` paketlenmiş bir diziye yazılıyor (ADR-0056): `array` hedefin
    /// eleman imzası ve uzunluğudur (`packed_arrays`, `port_array`, struct
    /// yaprağı); paketlenmiş dizi olmayan hedefte `None`. Hedefin biçimini
    /// yazma yeri bilir, literal bilmez (#135): değerin kendisi ya da
    /// `if`/`match` kolu olan dizi literali burada işaretlenir. İndeksli
    /// hedefin (`xs[0] = v`) değeri skalerdir, içinde işaretlenecek literal
    /// yoktur.
    pub(crate) fn note_packed(&mut self, value: Idx<Expr>, array: Option<(Sig, u32)>) {
        let Some(array) = array else { return };
        let kind = &self.ast.exprs[value].kind;
        if let ExprKind::ArrayLit(_) = kind {
            self.packed_lits.insert(value, array);
        }
        for arm in value_arms(kind).unwrap_or_default() {
            self.note_packed(arm, Some(array));
        }
    }

    /// Atama konumu (assign / let / `<=` / `=` / port bağlama): RHS
    /// hedef imzasıyla basılır, dar atom ya da kaydırma sonucu sarılır.
    pub(crate) fn emit_assigned(&mut self, idx: Idx<Expr>, target: Option<Sig>) -> String {
        self.with_inferred_target(false, |e| e.emit_target(idx, target))
    }

    /// `let`'in değeri: tipsizse telin genişliği ifadenin kendi doğal
    /// genişliğidir, hedef değil (`let v = a + ~1`, a : u8: `~1` 254'tür).
    pub(crate) fn emit_let_value(&mut self, decl: &LetDecl, sig: Sig) -> String {
        self.with_inferred_target(decl.ty.is_none(), |e| e.emit_target(decl.value, Some(sig)))
    }

    /// Hedefe yazılan değer kendi SV bölgesidir. Bölge hedeften genişse
    /// (`y = t * (s + s)`, y ve s : i8; #803) sonuç hedefe açıkça kesilir:
    /// atama da o bitleri alırdı.
    fn emit_target(&mut self, idx: Idx<Expr>, target: Option<Sig>) -> String {
        self.in_own_region(|e| {
            let text = e.emit_assigned_prec(idx, target, PREC_TERNARY);
            e.cut_to_target(text, target)
        })
    }

    fn cut_to_target(&mut self, text: String, target: Option<Sig>) -> String {
        match target {
            Some(target) if self.written > target.width => {
                self.size_cast(target.width, self.written, &text)
            }
            _ => text,
        }
    }

    pub(crate) fn with_inferred_target<T>(
        &mut self,
        inferred: bool,
        write: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = std::mem::replace(&mut self.inferred_target, inferred);
        let text = write(self);
        self.inferred_target = outer;
        text
    }

    /// `emit_assigned`, üst işlecin önceliğiyle (`if`'in kolu üçlünün
    /// içinde yazılır).
    fn emit_assigned_prec(
        &mut self,
        idx: Idx<Expr>,
        target: Option<Sig>,
        parent_prec: u8,
    ) -> String {
        // Hedefe yazılan `if`/`match` ifadesi (ADR-0177 Karar 1, #667):
        // check kipi beklenen tipi kollarına iter (type-inference.md §4);
        // ifade bütünüyle doğal genişliğinde yalıtılmaz, her kolu
        // `emit_arm` ile yazılır.
        if target.is_some()
            && matches!(
                self.ast.exprs[idx].kind,
                ExprKind::If { .. } | ExprKind::Match { .. }
            )
        {
            self.push_arms_of = Some(idx);
            let text = self.emit_prec(idx, target, parent_prec, false);
            self.push_arms_of = None;
            return self.widen_if_narrow(idx, text, target);
        }
        // ADR-0041 itmesi: en üstteki aritmetik işlem, işlenenler hedefe
        // sığıyorsa hedef genişlikte yapılır (işlenenler `emit_operand`'da
        // yalıtılır). Başka bir ifade daha geniş hedefe doğal değeriyle
        // girer (#117).
        if self.pushes_into(idx, target) {
            // Literal işlenen hedefin tipindedir (ADR-0197 Karar 2).
            self.pushed = (!self.inferred_target).then_some(idx);
        } else if let Some(text) = self.isolate_if_dependent(idx, target) {
            return text;
        }
        let text = self.emit_fitted(idx, target, parent_prec, false);
        self.widen_if_narrow(idx, text, target)
    }

    /// Hedefe yazılan `if` ya da `match` ifadesinin kolu (ADR-0177): Trit
    /// çarpımı kendi iN'inde sarar (ADR-0145 Karar 8, "seçim"), hedefe
    /// itilmez, yalıtılır; öteki kol atama konumu gibi hedefe itilir
    /// (type-inference.md §4, §5; ADR-0041). Kök konumdaki match'in `case`
    /// kolu (ADR-0083 Karar 10.1, #662) ve `if`'in, iç match'in kolu
    /// (#667) buradan yazılır.
    pub(crate) fn emit_arm(&mut self, idx: Idx<Expr>, target: Option<Sig>) -> String {
        self.in_own_region(|e| {
            let text = e.emit_arm_prec(idx, target, PREC_TERNARY);
            e.cut_to_target(text, target)
        })
    }

    /// `emit_arm`, üst işlecin önceliğiyle.
    pub(crate) fn emit_arm_prec(
        &mut self,
        idx: Idx<Expr>,
        target: Option<Sig>,
        parent_prec: u8,
    ) -> String {
        if self.trit_product_int_side(idx).is_some() {
            if let Some(text) = self.isolate_if_dependent(idx, target) {
                return text;
            }
        }
        self.emit_assigned_prec(idx, target, parent_prec)
    }

    /// Check kipinde itme (ADR-0041): aritmetik işlemin literal olmayan
    /// her işleneni hedefle aynı işaretli ve doğal genişliği hedefe sığıyor.
    /// Literal ağacı (`852 - x` içinde `34090 / 40`, `a - (1 | 2)`) da
    /// literaldir: tip denetimi onu `IntLit` sayar ve iter (#144, #789).
    fn pushes_into(&mut self, idx: Idx<Expr>, target: Option<Sig>) -> bool {
        target.is_some_and(|t| {
            op_width::is_pushed(self, idx, t.into(), |e, o| {
                matches!(e.ast.exprs[o].kind, ExprKind::IntLit { .. }) || e.is_literal_tree(o)
            })
        })
    }

    /// Aritmetik/tekli/ternary operandı: bağlamla basılır, dar atom sarılır.
    pub(crate) fn emit_operand(
        &mut self,
        idx: Idx<Expr>,
        ctx: Option<Sig>,
        parent_prec: u8,
        is_right: bool,
    ) -> String {
        if let Some(text) = self.isolate_if_dependent(idx, ctx) {
            return text;
        }
        let text = self.emit_fitted(idx, ctx, parent_prec, is_right);
        self.widen_if_narrow(idx, text, ctx)
    }

    /// `emit_prec`; `widen_if_narrow`'un boyut dönüşümüyle yalıtacağı işlenen
    /// kendi SV bölgesindedir.
    fn emit_fitted(
        &mut self,
        idx: Idx<Expr>,
        ctx: Option<Sig>,
        parent_prec: u8,
        is_right: bool,
    ) -> String {
        if matches!(self.fit(idx, ctx), Fit::Bare) {
            return self.emit_prec(idx, ctx, parent_prec, is_right);
        }
        let (text, written) = self.measured(|e| e.emit_prec(idx, ctx, parent_prec, is_right));
        self.written = written;
        text
    }

    // ═══ İfade üretimi ════════════════════════════════════════════

    // Bir ifadeyi bağlamıyla yazan `emit_prec` bu modüle özeldir (#689):
    // bağlamı ifadeden geniş olan bir yazma yeri SV'de ifadeyi hedefin
    // genişliğinde hesaplatır (`a << 4`, a : u8, 12 bitlik hedefte `ff0`;
    // Volt'ta `0f0`, #686, #687). Dışarıdaki yazma yeri konumunu adıyla
    // seçer: hedefe yazılan değer `emit_assigned`, işlenen `emit_operand`,
    // `if`/`match` kolu `emit_arm`, bağlamsız konum `emit_plain`, 1 bitlik
    // koşul `emit_cond`, bağlamı ifadenin kendi tipi olan konum
    // `emit_in_own_type`.

    /// 1 bitlik koşul (`if`, kontrat, etkinleştirme): ifade `bool`'dur,
    /// bağlam onun kendi genişliğidir. Dış parantez yok.
    pub(crate) fn emit_cond(&mut self, idx: Idx<Expr>) -> String {
        let one_bit = Some(Sig {
            width: 1,
            signed: false,
        });
        self.emit_prec(idx, one_bit, PREC_TERNARY, false)
    }

    /// Bağlamı ifadenin KENDİ tipi olan konum: `own`, tip denetiminin bu
    /// ifadeye verdiği genişlik ve işarettir (`match` sınananı, desen
    /// literali, `prev()` argümanı); `None` bağlamsız konumdur. Daha geniş
    /// bir hedefin imzası buraya verilmez: o konum `emit_assigned`'dır.
    /// Dış parantez yok.
    pub(crate) fn emit_in_own_type(&mut self, idx: Idx<Expr>, own: Option<Sig>) -> String {
        self.emit_in_own_type_prec(idx, own, PREC_TERNARY)
    }

    /// `emit_in_own_type`, üst işlecin önceliğiyle.
    pub(crate) fn emit_in_own_type_prec(
        &mut self,
        idx: Idx<Expr>,
        own: Option<Sig>,
        parent_prec: u8,
    ) -> String {
        self.emit_prec(idx, own, parent_prec, false)
    }

    /// İndeks/aralık/kaydırma miktarı gibi konumlar: literal ve sabit
    /// ifadeler çıplak yazılır (`taps_r[i - 1]` → `taps_r[3]`).
    pub(crate) fn emit_plain(&mut self, idx: Idx<Expr>) -> String {
        // Öz-belirlenimli konum kendi Yosys bölgesidir: içindeki daraltan
        // boyut dönüşümü dış ifadenin bayrağına geçmez (#604).
        let outer = std::mem::take(&mut self.narrowed);
        let text = self.in_own_region(|e| e.emit_plain_text(idx));
        self.narrowed = outer;
        text
    }

    fn emit_plain_text(&mut self, idx: Idx<Expr>) -> String {
        match &self.ast.exprs[idx].kind {
            ExprKind::IntLit { value, .. } => value.to_string(),
            // Döngü değişkeni çıplak sayı; başka her ad (yerel, modül adı,
            // const) kendi biçimiyle (scope.rs, ADR-0081 hijyen).
            ExprKind::Path(_) => match self.resolve(idx) {
                Res::Loop(v) => v.to_string(),
                Res::Local(_) | Res::Module | Res::Const { .. } | Res::Unbound => {
                    self.emit_prec(idx, None, PREC_ATOM, false)
                }
            },
            ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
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
            | ExprKind::Error => match self.eval_const(idx) {
                Some(v) => v.to_string(),
                None => self.emit_self_sized(idx),
            },
        }
    }

    /// Öz-belirlenimli konum (indeks, parça seçimi başlangıcı, kaydırma
    /// miktarı): bağlam yoktur, SV ifadeyi işlenenlerinin genişliğinde
    /// hesaplar. Değer doğal genişliğinde olmalı (`p[(a + b) +: 4]` taşmayı
    /// okur, #117): işlenenler doğal genişliğe genişletilir; değeri
    /// genişliğe bağlı ağaç `$unsigned`/`$signed` sınırıyla yalıtılır
    /// (araç indeksi daha geniş hesaplayabilir).
    fn emit_self_sized(&mut self, idx: Idx<Expr>) -> String {
        let nat = self.natural_sig(idx);
        let text = self.emit_prec(idx, nat, PREC_ATOM, false);
        match nat {
            Some(n)
                if self.tree_width_dependent(idx)
                    && !matches!(self.ast.exprs[idx].kind, ExprKind::Path(_)) =>
            {
                let sign = if n.signed { "$signed" } else { "$unsigned" };
                format!("{sign}({text})")
            }
            _ => text,
        }
    }

    /// `width_dependent`, bağlamın içeri aktığı ağaç boyunca
    /// (`volt_ast::op_width`).
    pub(crate) fn tree_width_dependent(&mut self, idx: Idx<Expr>) -> bool {
        op_width::tree_width_dependent(self, idx)
    }

    /// `narrowed` (#604): düğüm yazılmadan önce sıfırlanır, işlenenlerin boyut
    /// dönüşümleri onu kurar, düğümden sonra dış bölgeninkiyle birleşir.
    /// Sonucu 1 bit olan düğüm (karşılaştırma, mantık işlemi, `!`)
    /// işlenenlerini kendi bölgesinde hesaplar: genişlik üst bölgeye geçmez.
    ///
    /// Modüle özeldir: dışarıdaki yazma yeri konumunu adlı bir girişle
    /// seçer (`emit_cond`'un üstündeki not, #689).
    fn emit_prec(
        &mut self,
        idx: Idx<Expr>,
        ctx: Option<Sig>,
        parent_prec: u8,
        is_right_operand: bool,
    ) -> String {
        let region = self.region;
        let place = region_place(&self.ast.exprs[idx].kind);
        let cut = self.cuts.get(&idx).copied();
        let shl = if cut.is_none() && self.is_sized_shl(idx) {
            self.natural_sig(idx)
        } else {
            None
        };
        if place != Place::Inside || cut.is_some() || shl.is_some() {
            self.region = None;
        }
        let text = if place != Place::Boundary && self.region.is_none() {
            self.emit_region(idx, shl.is_some(), |e| {
                e.emit_prec_text(idx, ctx, parent_prec, is_right_operand)
            })
        } else {
            self.emit_prec_text(idx, ctx, parent_prec, is_right_operand)
        };
        self.region = region;
        if place == Place::Root {
            self.written = 1;
        }
        if let Some(own) = shl {
            return self.cut_shl(own, text);
        }
        text
    }

    /// `emit_prec`, bölgesi bilinirken. `written` metnin SV genişliğidir,
    /// karşılaştırmada iki yanınki.
    fn emit_prec_text(
        &mut self,
        idx: Idx<Expr>,
        ctx: Option<Sig>,
        parent_prec: u8,
        is_right_operand: bool,
    ) -> String {
        let ast = self.ast;
        let span = ast.exprs[idx].span;
        // ADR-0081 ikame kipi: tipsiz fn `let`i tel kipindeki telinin
        // genişliğinde hesaplanır.
        if self.inline_notes.self_sized.contains(&idx) && self.self_sizing.insert(idx) {
            let sig = self.natural_sig(idx);
            let inner = self.in_own_region(|e| e.emit_prec(idx, sig, PREC_TERNARY, false));
            self.self_sizing.remove(&idx);
            self.written = sig.map_or(0, |s| s.width);
            return match sig {
                Some(sig) => format!("{}'({inner})", sig.width),
                None => inner,
            };
        }
        let outer = std::mem::take(&mut self.narrowed);
        // #600: toplu sabitin yaprağı skaler sabit gibi değeriyle yazılır.
        let leaf = self.const_leaves.get(&idx).cloned();
        // #144: literal aritmetiği tam değeriyle katlanır ve bağlamın
        // literali olarak yazılır; işlenenler ayrı ayrı kesilmez.
        let folded = self
            .fold_literal_arith(idx)
            .or_else(|| self.inverted_literal_value(idx, ctx));
        let leaf_text = leaf.is_some() || folded.is_some();
        let (text, my_prec) = match &ast.exprs[idx].kind {
            _ if leaf.is_some() => {
                let leaf = leaf.expect("koşul yaprağı denetledi");
                // Katlanamayan yaprak E0003 aldı; ifade yazılmaz.
                let text = self
                    .write_const_value(&leaf.name, leaf.ty, leaf.origin, ctx, span)
                    .unwrap_or_else(|| "'0".to_string());
                let prec = lit_prec(&text);
                (text, prec)
            }
            _ if folded.is_some() => {
                let value = folded.expect("koşul katlanmış değeri denetledi");
                // Generic Trit literaliyle katlanan ağaç (`S * 1`) Trit'tir (#468).
                let sig = widen_sig(self.checked_trit_sig(idx), ctx);
                let text = self.fmt_int_of(idx, value, NumBase::Dec, sig, span);
                let prec = lit_prec(&text);
                (text, prec)
            }
            ExprKind::IntLit {
                value,
                suffix,
                base,
            } => {
                let own = suffix
                    .map(suffix_sig)
                    .or_else(|| self.checked_trit_sig(idx));
                let sig = widen_sig(own, ctx);
                let text = self.fmt_int_of(idx, LitValue::pos(*value), *base, sig, span);
                let prec = lit_prec(&text);
                (text, prec)
            }
            ExprKind::BoolLit(true) => ("1'b1".to_string(), PREC_ATOM),
            ExprKind::BoolLit(false) => ("1'b0".to_string(), PREC_ATOM),
            ExprKind::Path(path) if self.enum_variant_of_path(path).is_some() => {
                let name = self.emit_enum_variant(path).unwrap_or_default();
                (name, PREC_ATOM)
            }
            // Blok `let`'i: sürecin yeniden adlandırılmış yereli (ADR-0083).
            ExprKind::Path(_) if self.is_local_path(idx) => match self.resolve(idx) {
                Res::Local(i) => {
                    self.note_local_use(i, ctx);
                    (self.proc.locals[i].sv.clone(), PREC_ATOM)
                }
                Res::Loop(_) | Res::Module | Res::Const { .. } | Res::Unbound => {
                    unreachable!("is_local_path yalnız yerele bağlanan yolu geçirir")
                }
            },
            ExprKind::Path(path) => {
                // Üst düzey const referansı boyutlandırılmış literale
                // katlanır — üretilen RTL'de tanımsız isim kalmaz. Ad kapsam
                // zinciriyle çözülür: açılmış fn gövdesindeki const
                // çağıranın aynı adlı sinyaline bağlanmaz (scope.rs).
                match self.fold_const_path(idx, ctx, span) {
                    Some(folded) => {
                        let prec = lit_prec(&folded);
                        (folded, prec)
                    }
                    None => {
                        if let Some(name) = self.module_path(idx) {
                            self.note_let_use(name, ctx);
                        }
                        let name = path
                            .segments
                            .iter()
                            .map(|n| n.text.clone())
                            .collect::<Vec<_>>()
                            .join("::");
                        (name, PREC_ATOM)
                    }
                }
            }
            // `-K` literaldir: değer işaretiyle biçimlenir, en küçük negatif
            // değer örüntüsüyle (`1'sh1`, #116).
            ExprKind::Unary {
                op: UnOp::Neg,
                operand,
            } if matches!(
                ast.exprs[*operand].kind,
                ExprKind::IntLit { suffix: None, .. }
            ) =>
            {
                let ExprKind::IntLit { value, base, .. } = ast.exprs[*operand].kind else {
                    unreachable!()
                };
                // `-S` (S : Trit generic, #468) Trit genişliğindedir.
                let sig = widen_sig(self.checked_trit_sig(*operand), ctx);
                let text = self.fmt_int_of(idx, LitValue::neg(value), base, sig, span);
                // Tekli `-` önceliği (eski `-8'sd3` yazımıyla aynı parantezler).
                let prec = if text.starts_with('-') {
                    PREC_UNARY
                } else {
                    PREC_ATOM
                };
                (text, prec)
            }
            // Kolları olan literalin `~`'si, bağlamından geniş bir işlemde:
            // 2^N - 1 - x (ADR-0197 Karar 4).
            ExprKind::Unary {
                op: UnOp::BitNot,
                operand,
            } if self.inverted_below(idx, ctx).is_some() => {
                let own = self.inverted_below(idx, ctx).unwrap_or_default();
                let ones = match (ones(own), ctx) {
                    (None, Some(c)) => format!("{}'($unsigned(~{own}'d0))", c.width),
                    (ones, _) => {
                        let ones = LitValue::pos(ones.unwrap_or_default());
                        self.fmt_int(ones, NumBase::Dec, ctx, span)
                    }
                };
                let prec = sv_prec(BinOp::Sub);
                let inner = self.emit_operand(*operand, ctx, prec, true);
                self.written = self.written.max(ctx.map_or(0, |c| c.width));
                (format!("{ones} - {inner}"), prec)
            }
            ExprKind::Unary { op, operand } => {
                let operand = *operand;
                let sym = op.symbol();
                let mut own = None;
                let inner = if matches!(op, UnOp::Not) {
                    self.emit_prec(operand, None, PREC_UNARY, false)
                } else if matches!(op, UnOp::BitNot) {
                    // `~x` x'in genişliğindedir: daha geniş bağlam içeri
                    // itilmez (`~(12'(a))` üst bitleri de çevirirdi); dış
                    // genişletme `widen_if_narrow`'da (ADR-0106 §6).
                    own = self.natural_sig(operand);
                    let inner_ctx = match (own, ctx) {
                        (Some(o), Some(c)) if c.width > o.width => Some(o),
                        _ => ctx,
                    };
                    self.emit_operand(operand, inner_ctx, PREC_UNARY, false)
                } else {
                    self.emit_operand(operand, ctx, PREC_UNARY, false)
                };
                // Yosys (0.66) tekli işleçten hemen sonraki boyut
                // dönüşümünü (`-9'(a)`, `~9'(a)`) "Static cast with zero or
                // negative size" ile reddeder; parantez anlamı değiştirmez
                // (ADR-0079 §1.3).
                // `-(-x)` SV'de `--` (azaltma) olurdu (#118).
                let text =
                    if starts_with_size_cast(&inner) || (sym == "-" && inner.starts_with('-')) {
                        format!("{sym}({inner})")
                    } else {
                        format!("{sym}{inner}")
                    };
                // `~` işleneninin genişliğindedir; işlenen daha geniş bir
                // işleneni daraltan boyut dönüşümü taşıyorsa Yosys onu o
                // genişlikte hesaplardı (#604). İşlenen kendisinden dar bir
                // bağlamda yazıldıysa (`x & ~(a * b)`) kesilmez: çağıran onu
                // o dar genişliğe keser, buradaki geniş dönüşüm ise dar
                // işlenenleri geniş bağlama sokardı (#627).
                let written_narrower =
                    matches!((own, ctx), (Some(o), Some(c)) if c.width < o.width);
                let cut = if written_narrower {
                    None
                } else {
                    self.cut_if_narrowed(idx, &text, own)
                };
                match cut {
                    Some(cut) => (cut, PREC_ATOM),
                    None => (text, PREC_UNARY),
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let (op, lhs, rhs) = (*op, *lhs, *rhs);
                // Trit * x → çarpansız seçici (ADR-0003, bkz. trit.rs).
                let mul_ctx = (op == BinOp::Mul)
                    .then(|| self.arith_ctx(idx, ctx))
                    .and_then(|c| self.try_emit_trit_mul(lhs, rhs, c));
                match mul_ctx {
                    Some(text) => (text, PREC_TERNARY),
                    None => self.emit_binary(idx, op, lhs, rhs, ctx),
                }
            }
            ExprKind::Index { base, index } => {
                let (base, index) = (*base, *index);
                let packed = self.packed_view(base);
                match self.try_emit_const_array_index(base, index, ctx, span) {
                    Some(folded) => {
                        let prec = lit_prec(&folded);
                        (folded, prec)
                    }
                    None if packed.is_some() => {
                        let view = packed.expect("packed");
                        (self.emit_packed_element(view, index), PREC_ATOM)
                    }
                    None => match self.select_from_value(base, index, None) {
                        Some(text) => (text, PREC_ATOM),
                        None if self.is_scalar_base(base) => (self.scalar_select(base), PREC_ATOM),
                        None => {
                            let b = self.emit_prec(base, None, PREC_ATOM, false);
                            let i = self.sized_index(base, index);
                            (format!("{b}[{i}]"), PREC_ATOM)
                        }
                    },
                }
            }
            ExprKind::Range { base, hi, lo } => {
                let (base, hi, lo) = (*base, *hi, *lo);
                match self.select_from_value(base, hi, Some(lo)) {
                    Some(text) => (text, PREC_ATOM),
                    None if self.is_scalar_base(base) => (self.scalar_select(base), PREC_ATOM),
                    None => {
                        let b = self.emit_prec(base, None, PREC_ATOM, false);
                        let hi = self.emit_plain(hi);
                        let lo = self.emit_plain(lo);
                        (format!("{b}[{hi}:{lo}]"), PREC_ATOM)
                    }
                }
            }
            ExprKind::PartSelect {
                base,
                start,
                width,
                ascending,
            } => {
                let (base, start, width, asc) = (*base, *start, *width, *ascending);
                match self.part_select_from_value(base, start, width, asc) {
                    Some(text) => (text, PREC_ATOM),
                    None if self.is_scalar_base(base) => (self.scalar_select(base), PREC_ATOM),
                    None => {
                        let b = self.emit_prec(base, None, PREC_ATOM, false);
                        let s = self.sized_index(base, start);
                        let w = self.emit_plain(width);
                        let op = if asc { "+:" } else { "-:" };
                        (format!("{b}[{s} {op} {w}]"), PREC_ATOM)
                    }
                }
            }
            ExprKind::Field { base, field } => {
                let base = *base;
                let name = field.text.clone();
                // Yerleşik primitif ya da kullanıcı modülü çıkışı:
                // `f.rd_data` → `f_rd_data`.
                match self.module_path(base).filter(|inst| {
                    self.builtin_insts.contains_key(*inst) || self.user_insts.contains_key(*inst)
                }) {
                    Some(inst) => (format!("{inst}_{name}"), PREC_ATOM),
                    None => {
                        let b = self.emit_prec(base, None, PREC_ATOM, false);
                        (format!("{b}.{name}"), PREC_ATOM)
                    }
                }
            }
            // prev(x[, N]) (ADR-0040): $past ya da yardımcı reg.
            ExprKind::Call { callee, args } if self.is_prev_call(*callee) => {
                let args = args.clone();
                (self.emit_prev(idx, &args, ctx), PREC_ATOM)
            }
            // ADR-0090 §3: köprü yalnız modül düzeyinde, bağlamanın ya da
            // atamanın bütün sağ tarafıyken üretilir.
            ExprKind::Call { .. } if crate::is_sync_call(self.ast, idx) => {
                self.future(
                    span,
                    &lstr!(
                        en: "sync() inside an expression or a block (write it at module level as the whole right-hand side: 'let s = sync(x, clk)' or 's = sync(x, clk)')";
                        tr: "ifade ya da blok içinde sync() (modül düzeyinde sağ tarafın tamamı olarak yazın: 'let s = sync(x, clk)' ya da 's = sync(x, clk)')"
                    ),
                );
                ("1'b0".to_string(), PREC_ATOM)
            }
            ExprKind::Call { .. } => {
                self.future(
                    span,
                    &lstr!(
                        en: "function calls inside expressions";
                        tr: "ifade içinde fonksiyon çağrıları"
                    ),
                );
                ("1'b0".to_string(), PREC_ATOM)
            }
            ExprKind::Cast { expr, ty } => {
                let (expr, ty) = (*expr, *ty);
                (self.emit_cast(idx, expr, ty, span), PREC_ATOM)
            }
            ExprKind::If {
                cond,
                then_expr,
                else_expr,
            } => {
                let (cond, then_expr, else_expr) = (*cond, *then_expr, *else_expr);
                let one_bit = Some(Sig::BIT);
                // Hedefe yazılan `if`in kolları itilir (ADR-0177, #667);
                // işlenen olan `if` kollarını işlenen gibi yalıtır.
                let push = self.push_arms_of == Some(idx);
                let c = self.in_own_region(|e| e.emit_prec(cond, one_bit, PREC_UNARY, false));
                // Koşul kendi Yosys bölgesidir; iki kol bir bölgedir (#604).
                self.narrowed = 0;
                let t = if push {
                    self.emit_arm_prec(then_expr, ctx, PREC_UNARY)
                } else {
                    self.emit_operand(then_expr, ctx, PREC_UNARY, false)
                };
                let t_narrowed = std::mem::take(&mut self.narrowed);
                let t_written = std::mem::take(&mut self.written);
                // İç içe ternary parantezlenir (§5.4)
                let e = if matches!(ast.exprs[else_expr].kind, ExprKind::If { .. }) {
                    let inner = if push {
                        self.emit_arm_prec(else_expr, ctx, PREC_TERNARY)
                    } else {
                        self.emit_prec(else_expr, ctx, PREC_TERNARY, false)
                    };
                    format!("({inner})")
                } else if push {
                    self.emit_arm_prec(else_expr, ctx, PREC_UNARY)
                } else {
                    self.emit_operand(else_expr, ctx, PREC_UNARY, false)
                };
                let e_narrowed = self.narrowed;
                let width = ctx.or_else(|| self.natural_sig(idx));
                let e_written = self.written;
                let (t, t_written) =
                    self.cut_garbling_operand(then_expr, (t, t_written), width, e_narrowed);
                let (e, e_written) =
                    self.cut_garbling_operand(else_expr, (e, e_written), width, t_narrowed);
                self.written = t_written.max(e_written);
                self.narrowed = t_narrowed.max(e_narrowed);
                (format!("{c} ? {t} : {e}"), PREC_TERNARY)
            }
            // İç konum → üçlü zincir (ADR-0083 Karar 10.2).
            ExprKind::Match { .. } => self.emit_match_ternary(idx, ctx),
            ExprKind::Error => ("1'b0".to_string(), PREC_ATOM), // parse tanısı zaten var
            // Struct yaprakları MSB'den (ADR-0077 Karar 3/5): her öğe kendi
            // yaprak genişliğinde yazılır (literal yaprak boyutlanır).
            // Skaler yaprağın değeri o yaprağa yazılan değerdir (check
            // kipi, type-inference.md §4): yapraktan dar değer açıkça
            // genişletilir, genişliğe bağlı olan önce kendi genişliğinde
            // yalıtılır. Birleştirmenin öğesi SV'de öz-belirlenimlidir: dar
            // yazılan öğe sonraki yaprakları kaydırırdı (#686). Dizi yaprağı
            // paketlenmiş vektördür (ADR-0056): literali iç birleştirmedir,
            // elemanları bu koldan geçer; `if`/`match` kolundaki literal
            // `note_packed` ile işaretlenir (#135).
            ExprKind::Concat(parts) => {
                let parts = parts.clone();
                let items: Vec<String> = parts
                    .iter()
                    .map(|&(e, t)| {
                        let sig = self.leaf_sig(t, span);
                        let leaf = crate::alias::resolve(self.ast, t);
                        if matches!(self.ast.types[leaf].kind, TypeRefKind::Array { .. }) {
                            let array = self.array_reg_sig(t, span);
                            self.note_packed(e, array);
                            self.emit_prec(e, sig, PREC_TERNARY, false)
                        } else {
                            self.emit_assigned(e, sig)
                        }
                    })
                    .collect();
                (format!("{{{}}}", items.join(", ")), PREC_ATOM)
            }
            // Dizi literali, hedefin biçimiyle. Eleman her iki biçimde de
            // eleman tipine yazılan değerdir: `emit_assigned` (#687).
            // - Paketlenmiş dizi (port, tel, struct'ın dizi alanı; ADR-0056):
            //   vektörün birleştirmesi, eleman 0 alt bitlerde (#135): liste
            //   → {xN-1, ..., x0}, tekrar → {N{v}}. Eleman imzası yazma
            //   yerinin notundadır (`packed_lits`); bağlam bütün vektördür.
            // - Dizi register'ı (ADR-0035, unpacked): tekrar →
            //   '{default: v}, liste → '{a, b, ...}; bağlam eleman
            //   imzasıdır.
            ExprKind::ArrayLit(volt_ast::ArrayLitKind::Repeat { value, .. }) => {
                let value = *value;
                let text = match self.packed_lits.get(&idx).copied() {
                    Some((elem, len)) => {
                        let v = self.emit_assigned(value, Some(elem));
                        format!("{{{len}{{{v}}}}}")
                    }
                    None => {
                        let v = self.emit_assigned(value, ctx);
                        format!("'{{default: {v}}}")
                    }
                };
                (text, PREC_ATOM)
            }
            ExprKind::ArrayLit(volt_ast::ArrayLitKind::List(items)) => {
                let items = items.clone();
                let packed = self.packed_lits.get(&idx).copied();
                let elem = packed.map_or(ctx, |(elem, _)| Some(elem));
                let mut parts: Vec<String> =
                    items.iter().map(|&i| self.emit_assigned(i, elem)).collect();
                let text = if packed.is_some() {
                    parts.reverse();
                    format!("{{{}}}", parts.join(", "))
                } else {
                    format!("'{{{}}}", parts.join(", "))
                };
                (text, PREC_ATOM)
            }
            // SV eşlemesi henüz olmayan ifade türleri (ADR-0070: türün adı).
            ExprKind::StringLit(_)
            | ExprKind::StructLit { .. }
            | ExprKind::TupleLit(_)
            | ExprKind::Todo { .. } => {
                let what = match &self.ast.exprs[idx].kind {
                    ExprKind::StringLit(_) => {
                        lstr!(en: "string literals in hardware"; tr: "donanımda string literalleri")
                    }
                    ExprKind::StructLit { .. } => {
                        lstr!(en: "struct literals"; tr: "struct literalleri")
                    }
                    ExprKind::TupleLit(_) => {
                        lstr!(en: "tuple literals"; tr: "tuple literalleri")
                    }
                    ExprKind::Todo { .. } => {
                        lstr!(en: "'todo!()' in hardware"; tr: "donanımda 'todo!()'")
                    }
                    ExprKind::IntLit { .. }
                    | ExprKind::BoolLit(_)
                    | ExprKind::Path(_)
                    | ExprKind::Binary { .. }
                    | ExprKind::Unary { .. }
                    | ExprKind::Index { .. }
                    | ExprKind::Range { .. }
                    | ExprKind::PartSelect { .. }
                    | ExprKind::Field { .. }
                    | ExprKind::Call { .. }
                    | ExprKind::Cast { .. }
                    | ExprKind::If { .. }
                    | ExprKind::Match { .. }
                    | ExprKind::ArrayLit(_)
                    | ExprKind::Concat(_)
                    | ExprKind::Error => {
                        unreachable!("dış kol yalnız StringLit/StructLit/TupleLit/Todo geçirir")
                    }
                };
                // ADR-0077: struct literali yalnız indirgenemeyen bir
                // sinyalin (struct dizisi, generic struct, bundle) içinde
                // kalır — o sinyal E0003'ünü aldı; ikinci tanı kaskaddır.
                let cascade = matches!(self.ast.exprs[idx].kind, ExprKind::StructLit { .. })
                    && self.diagnostics.iter().any(|d| d.code == ErrorCode::E0003);
                if !cascade {
                    self.future(span, &what);
                }
                ("1'b0".to_string(), PREC_ATOM)
            }
        };

        let kind = &ast.exprs[idx].kind;
        if matches!(kind, ExprKind::Binary { op, .. } if is_comparison_or_logical(*op))
            || matches!(kind, ExprKind::Unary { op: UnOp::Not, .. })
        {
            self.narrowed = 0;
        }
        self.narrowed = self.narrowed.max(outer);
        // Genişlik yalnız çarpımlı bölgede okunur.
        if !self.measuring && self.region.unwrap_or(0) == 0 {
            self.written = 0;
        } else if leaf_text || matches!(kind, ExprKind::IntLit { .. }) {
            self.written = ctx.or_else(|| self.width_of(idx)).map_or(0, |s| s.width);
        } else if !carries_context(kind) && region_place(kind) != Place::Root {
            self.written = self.width_of(idx).map_or(0, |s| s.width);
        }

        // Sol-birleşmeli operatörlerde eşit öncelikli SAĞ operand parantezlenir
        let needs_paren =
            my_prec < parent_prec || (my_prec == parent_prec && is_right_operand && my_prec > 0);
        if needs_paren && my_prec < PREC_ATOM {
            format!("({text})")
        } else {
            text
        }
    }

    /// İkili operatör. Aritmetikte etkin bağlam = max(kendi genişliğim,
    /// dış bağlam) — SV bağlam-belirlenimli semantiğin metne dökümü;
    /// dar atom operandlar `W'(x)` ile açıkça genişletilir (ADR-0041).
    /// Metin ve önceliği: #604'ün kestiği işlem bir boyut dönüşümüdür.
    fn emit_binary(
        &mut self,
        idx: Idx<Expr>,
        op: BinOp,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
        ctx: Option<Sig>,
    ) -> (String, u8) {
        let prec = sv_prec(op);
        let operand_ctx = match op {
            // Karşılaştırma iki yanın doğal genişliğinde (ADR-0106).
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                self.comparison_ctx(lhs, rhs)
            }
            BinOp::And | BinOp::Or | BinOp::Imp => Some(Sig::BIT),
            // Kaydırmada sol operanda dış bağlam itilmez (ADR-0036); sol
            // operand doğal genişliğindedir (`(a + b) >> n` taşmayı okur, #117).
            BinOp::Shl | BinOp::Shr => self.natural_sig(lhs),
            BinOp::Add
            | BinOp::Sub
            | BinOp::Mul
            | BinOp::Div
            | BinOp::Rem
            | BinOp::BitAnd
            | BinOp::BitOr
            | BinOp::BitXor => self.arith_ctx(idx, ctx),
        };
        // İmplikasyonun SV ifade karşılığı yok — `!a || b` açılımı
        // (ADR-0034); sol operand ! altında kalsın diye parantezlenir.
        if op == BinOp::Imp {
            let l = self.emit_prec(lhs, operand_ctx, PREC_UNARY, false);
            let r = self.emit_prec(rhs, operand_ctx, prec, true);
            return (format!("!{l} || {r}"), prec);
        }
        let pushed = self.pushed.take() == Some(idx);
        let marked = operand_ctx.map_or_else(Vec::new, |at| {
            self.mark_inverted_literals(op, [lhs, rhs], at, pushed)
        });
        let widen = is_arith(op) || is_comparison(op);
        let l = if widen {
            self.emit_operand(lhs, operand_ctx, prec, false)
        } else if let Some(text) = self.isolate_if_dependent(lhs, operand_ctx) {
            text
        } else {
            let text = if is_bitwise(op) {
                self.emit_fitted(lhs, operand_ctx, prec, false)
            } else {
                self.emit_prec(lhs, operand_ctx, prec, false)
            };
            let text = self.paren_comparison_under_bitwise(op, lhs, text);
            self.fit_bitwise_operand(op, lhs, text, operand_ctx)
        };
        let l_narrowed = std::mem::take(&mut self.narrowed);
        let l_written = std::mem::take(&mut self.written);
        let r = if let Some(k) = self.clamped_signed_shift(op, lhs, rhs) {
            k.to_string()
        } else if matches!(op, BinOp::Shl | BinOp::Shr) {
            let inner = self.emit_plain(rhs);
            // kaydırma miktarı atom değilse parantezle
            if matches!(&self.ast.exprs[rhs].kind, ExprKind::Binary { .. }) {
                format!("({inner})")
            } else {
                inner
            }
        } else if widen {
            self.emit_operand(rhs, operand_ctx, prec, true)
        } else if let Some(text) = self.isolate_if_dependent(rhs, operand_ctx) {
            text
        } else {
            let text = self.emit_fitted(rhs, operand_ctx, prec, true);
            let text = self.paren_comparison_under_bitwise(op, rhs, text);
            self.fit_bitwise_operand(op, rhs, text, operand_ctx)
        };
        for e in marked {
            self.inverted_at.remove(&e);
        }
        let r_narrowed = std::mem::take(&mut self.narrowed);
        let r_written = std::mem::take(&mut self.written);
        // #604: iki işlenen bir Yosys bölgesidir; biri daraltan boyut
        // dönüşümü taşıyorsa öbürü onun genişliğinde hesaplanırdı. Kaydırma
        // miktarı kendi bölgesidir (`emit_plain`, r_narrowed 0).
        let (l, r) = if matches!(op, BinOp::Shl | BinOp::Shr) {
            self.written = l_written;
            (l, r)
        } else {
            let (l, l_written) =
                self.cut_garbling_operand(lhs, (l, l_written), operand_ctx, r_narrowed);
            let (r, r_written) =
                self.cut_garbling_operand(rhs, (r, r_written), operand_ctx, l_narrowed);
            self.written = l_written.max(r_written);
            (l, r)
        };
        self.narrowed = l_narrowed.max(r_narrowed);
        // İşaretli sağ kaydırma aritmetiktir (ADR-0036): SV'de
        // `>>` her zaman mantıksal; işaret ancak `>>>` ile korunur.
        let sym = if op == BinOp::Shr && self.width_of(lhs).is_some_and(|s| s.signed) {
            ">>>"
        } else {
            op.symbol()
        };
        let text = format!("{l} {sym} {r}");
        match self.cut_if_narrowed(idx, &text, operand_ctx) {
            Some(cut) => (cut, PREC_ATOM),
            None => (text, prec),
        }
    }

    /// İşaretli `>>`'nin genişlik kadar ya da fazla sabit miktarı (ADR-0120,
    /// #302): sol operand SV'de doğal genişliğinde (w) hesaplanır; sabit
    /// K ≥ w ise miktar `w - 1` yazılır. IEEE 1800-2017 §11.4.10'a göre
    /// değer aynıdır (bütün bitler işaret biti); Verilator 5.050–5.052 ise
    /// sabit K ≥ C++ kelime genişliğinde negatif değere 0 verir, 5.054
    /// 64 bitten geniş bileşik değerde `…0001` (w mod 32 = 1). `w - 1` her
    /// sürümde kelime genişliğinden küçüktür. İşaretsiz `>>`, `<<`, K < w
    /// ve çalışma anı miktarı için `None`: miktar yazıldığı gibi kalır.
    fn clamped_signed_shift(&mut self, op: BinOp, lhs: Idx<Expr>, rhs: Idx<Expr>) -> Option<u32> {
        if op != BinOp::Shr || !self.width_of(lhs).is_some_and(|s| s.signed) {
            return None;
        }
        let w = self.natural_sig(lhs)?.width;
        let k = self.shift_amount(rhs)?;
        (k >= i128::from(w)).then(|| w - 1)
    }

    /// Kaydırma miktarının derleme zamanı değeri: sabit değerlendirmenin
    /// gördüğü her şey ve işaretsiz bir tipe `as` dönüşümü (`64 as u8`;
    /// tip denetimi W2013'ü dönüşümün değeriyle verir). Dönüşüm hedefin
    /// genişliğine keser (type-inference.md §3.6, ADR-0115; `300 as u8` =
    /// 44). İşaretli hedef `None`: işaretli miktarın anlamı tanımsız.
    fn shift_amount(&mut self, rhs: Idx<Expr>) -> Option<i128> {
        if let Some(k) = self.eval_const(rhs) {
            return Some(k);
        }
        let ExprKind::Cast { expr, ty } = self.ast.exprs[rhs].kind else {
            return None;
        };
        let k = self.shift_amount(expr)?;
        let span = self.ast.exprs[rhs].span;
        let target = self.sig_of_typeref(ty, span)?;
        if target.signed {
            return None;
        }
        // uN en fazla 64 bittir; `min` yalnız i128 kaydırmasını taşmadan korur.
        let k = k.rem_euclid(1i128 << target.width.min(126));
        #[cfg(feature = "const-shadow")]
        self.note_const(
            rhs,
            Some("shift_amount (as)"),
            std::panic::Location::caller(),
            Some(k),
        );
        Some(k)
    }

    /// Bileşik bir değerin bit ya da aralık seçimi (`(a + 1)[3:0]`,
    /// `(a + b)[8]`): SystemVerilog yalnız bir sinyali seçebilir,
    /// `(a + 8'd1)[3:0]` sözdizimi hatasıdır. Değer doğal genişliğinde
    /// hesaplanır, alt sınır kadar kaydırılır ve boyut dönüşümüyle
    /// kesilir: `4'(9'(a) + 9'd1)`, `1'((9'(a) + 9'(b)) >> 8)`. Seçim
    /// işaretsizdir (`$unsigned`). Taban seçilebilir bir adsa (sinyal,
    /// dizi elemanı, alan, seçim) `None`: eski biçim kalır. (ADR-0106 §4)
    fn select_from_value(
        &mut self,
        base: Idx<Expr>,
        hi: Idx<Expr>,
        lo: Option<Idx<Expr>>,
    ) -> Option<String> {
        if self.is_selectable_base(base) && (lo.is_some() || !self.index_width_mismatch(base, hi)) {
            return None;
        }
        // Bit seçimi değişken indeksle de olur; aralığın iki ucu sabittir.
        let (width, shift) = match lo {
            Some(lo) => {
                let (h, l) = (self.eval_const(hi)?, self.eval_const(lo)?);
                (h.checked_sub(l)? + 1, self.emit_plain(lo))
            }
            None => (1, self.emit_plain(hi)),
        };
        Some(self.cut_value(base, width, shift))
    }

    /// Seçimin tabanı SystemVerilog'da doğrudan seçilebilir bir ad mı
    /// (sinyal, dizi elemanı, alan, seçim)? Katlanan sabit seçilemez.
    fn is_selectable_base(&self, base: Idx<Expr>) -> bool {
        // Tek boyutlu paketlenmiş vektörün seçimi yeniden seçilemez
        // (`a[7:0][3:0]` geçersiz SV) ve bileşik değerin seçimi boyut
        // dönüşümüdür (`70'(...)[69:0]` geçersiz, #119); seçilebilen
        // yalnız ad, alan ve unpacked dizinin elemanıdır.
        let selectable = match &self.ast.exprs[base].kind {
            ExprKind::Path(_) | ExprKind::Field { .. } => true,
            ExprKind::Index { base: b, .. } => self
                .module_path(*b)
                .is_some_and(|n| self.array_dims.contains_key(n)),
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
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
        };
        selectable && self.eval_const(base).is_none()
    }

    /// 1 bitlik değer SV'de skaler `logic`tir: `x[0]`, `x[0:0]` ve
    /// `x[0 +: 1]` geçersizdir, seçim değerin kendisidir (#120). Unpacked
    /// dizinin adı (eleman seçimi) bu kurala girmez.
    /// 1 bitlik tabandan seçim: değerin kendisi, seçim işaretsizdir
    /// (`i1` taban `$unsigned`, yoksa parça seçimi başlangıcında 1, -1
    /// okunur).
    fn scalar_select(&mut self, base: Idx<Expr>) -> String {
        let text = self.emit_prec(base, None, PREC_ATOM, false);
        if self.width_of(base).is_some_and(|s| s.signed) {
            format!("$unsigned({text})")
        } else {
            text
        }
    }

    /// Vektörün adres genişliği (`clog2`); 1 bitlik taban ve bilinmeyen
    /// genişlik `None`.
    fn address_width(&mut self, base: Idx<Expr>) -> Option<u32> {
        let len = match self.module_path(base).and_then(|n| self.array_dims.get(n)) {
            Some(n) => *n,
            None => self.width_of(base)?.width,
        };
        (len >= 2).then(|| 32 - (len - 1).leading_zeros())
    }

    /// Değişken indeksin genişliği vektörün adres genişliğinden farklı mı?
    /// Verilator böyle bir indekse WIDTH uyarısı verir (varsayılan olarak
    /// ölümcül, #123); 32 bitlik (tamsayı) indeks uyarılmaz. Unpacked
    /// dizinin elemanı (`regs[i]`) burada değil, `sized_index`'te.
    fn index_width_mismatch(&mut self, base: Idx<Expr>, index: Idx<Expr>) -> bool {
        if self.eval_const(index).is_some()
            || self
                .module_path(base)
                .is_some_and(|n| self.array_dims.contains_key(n))
        {
            return false;
        }
        match (self.address_width(base), self.natural_sig(index)) {
            (Some(need), Some(s)) => s.width != need && s.width != 32,
            _ => false,
        }
    }

    /// Unpacked dizinin değişken indeksi dizinin adres genişliğinde
    /// (Verilator WIDTH, #123): `regs[5'(i)]`. Sınır dışı indeks x'tir
    /// (ADR-0035). Vektör seçiminde genişliği uymayan indeks kaydırmaya
    /// iner (`select_from_value`): açık genişletilmiş başlangıçlı parça
    /// seçimi (`p[7'(i) +: 69]`) Verilator 5.053'te iç hataya yol açar
    /// (V3DfgPeephole "Out of range select").
    fn sized_index(&mut self, base: Idx<Expr>, index: Idx<Expr>) -> String {
        let text = self.emit_plain(index);
        let array = self
            .module_path(base)
            .is_some_and(|n| self.array_dims.contains_key(n));
        if !array || self.eval_const(index).is_some() {
            return text;
        }
        match (self.address_width(base), self.natural_sig(index)) {
            (Some(need), Some(s)) if s.width != need && s.width != 32 => {
                format!("{need}'({text})")
            }
            _ => text,
        }
    }

    fn is_scalar_base(&mut self, base: Idx<Expr>) -> bool {
        if self
            .module_path(base)
            .is_some_and(|n| self.array_dims.contains_key(n))
        {
            return false;
        }
        self.width_of(base).is_some_and(|s| s.width == 1)
    }

    /// Bileşik değerden indexed part-select (#112): `(a + b)[i +: 4]` →
    /// `4'((9'(a) + 9'(b)) >> i)`, `(a + b)[i -: 4]` →
    /// `4'((9'(a) + 9'(b)) >> (i - 4'd3))`. Genişlik sabittir; başlangıç
    /// değişken olabilir. Taban seçilebilir bir adsa `None`.
    fn part_select_from_value(
        &mut self,
        base: Idx<Expr>,
        start: Idx<Expr>,
        width: Idx<Expr>,
        ascending: bool,
    ) -> Option<String> {
        if self.is_selectable_base(base) && !self.index_width_mismatch(base, start) {
            return None;
        }
        let width = self.eval_const(width).filter(|&w| w >= 1)?;
        let shift = if ascending {
            self.emit_plain(start)
        } else {
            let down = width - 1;
            match self.eval_const(start) {
                Some(s) => (s - down).to_string(),
                None if down == 0 => self.emit_plain(start),
                None => {
                    let s = self.emit_plain(start);
                    // Sabit, başlangıcın genişliğinde yazılır (Verilator
                    // -Wall WIDTHEXPAND vermez); sığmıyorsa fark sabitin
                    // genişliğinde (`(5'(s) - 5'd27)`, s : u1, #123):
                    // başlangıç sabitten küçükse seçim zaten sınır dışı (x).
                    let need = 128 - (down as u128).leading_zeros();
                    match self.natural_sig(start) {
                        Some(sig) if sig.width < 127 && down < (1i128 << sig.width) => {
                            format!("({s} - {}'d{down})", sig.width)
                        }
                        Some(sig) if sig.width < need => {
                            // Verilator boyut dönüşümünün içindeki literal
                            // işlemini (`p & (7 & 7)`) dönüşümün genişliğine
                            // göre denetler (WIDTHEXPAND); birleştirmenin
                            // işleneni kendi genişliğindedir.
                            let wide = if matches!(self.ast.exprs[start].kind, ExprKind::Path(_)) {
                                format!("{need}'({s})")
                            } else {
                                format!("{{{}'d0, {s}}}", need - sig.width)
                            };
                            format!("({wide} - {need}'d{down})")
                        }
                        _ => format!("({s} - {down})"),
                    }
                }
            }
        };
        Some(self.cut_value(base, width, shift))
    }

    /// Değeri doğal genişliğinde hesaplar, `shift` kadar sağa kaydırır ve
    /// `width` bite keser; seçim işaretsizdir.
    fn cut_value(&mut self, base: Idx<Expr>, width: i128, shift: String) -> String {
        let natural = self.natural_sig(base);
        let value = self.in_own_region(|e| e.emit_prec(base, natural, PREC_TERNARY, false));
        let shifted = if shift == "0" {
            value
        } else {
            format!("({value}) >> {shift}")
        };
        // Doğal genişliği bilinmeyen değer en geniş sayılır (#604).
        let cut = self.size_cast(width, natural.map_or(u32::MAX, |s| s.width), &shifted);
        if natural.is_some_and(|s| s.signed) {
            format!("$unsigned({cut})")
        } else {
            cut
        }
    }

    /// Aritmetik/bit düzeyi operand bağlamı: işlemin yapıldığı genişlik
    /// (`volt_ast::op_width`, tip denetimiyle ortak kural).
    fn arith_ctx(&mut self, idx: Idx<Expr>, ctx: Option<Sig>) -> Option<Sig> {
        op_width::operation_width(self, idx, ctx.map(Width::from)).map(Sig::from)
    }

    /// Bit düzeyi operatörün karşılaştırma operandı: SV tablosu parantez
    /// İSTEMEZ (`a & b == 0` zaten `a & (b == 0)` okunur) ama iki dilin
    /// ayrıştığı tek düzey burası olduğundan okur hangi tabloyu aklında
    /// tutarsa tutsun aynı ağacı görsün diye parantez basılır (ADR-0057).
    fn paren_comparison_under_bitwise(
        &self,
        parent: BinOp,
        operand: Idx<Expr>,
        text: String,
    ) -> String {
        let comparison = matches!(
            &self.ast.exprs[operand].kind,
            ExprKind::Binary { op, .. } if is_comparison(*op)
        );
        if is_bitwise(parent) && comparison {
            format!("({text})")
        } else {
            text
        }
    }

    /// Üst düzey const referansını boyutlandırılmış literale katlar.
    /// Modül sinyalleri, örnekler ve döngü değişkeni aynı adı gölgeler;
    /// döngü değişkeni bağlamla boyutlanan literal olur; dizi sabiti
    /// çıplak kullanılamaz (E2005 — sessiz sızıntı yasak).
    fn fold_const_path(
        &mut self,
        idx: Idx<Expr>,
        ctx: Option<Sig>,
        span: volt_span::Span,
    ) -> Option<String> {
        if let Res::Loop(v) = self.resolve(idx) {
            #[cfg(feature = "const-shadow")]
            self.note_const(
                idx,
                Some("fold_const_path (loop)"),
                std::panic::Location::caller(),
                Some(v),
            );
            return Some(self.fmt_int_of(idx, v, NumBase::Dec, ctx, span));
        }
        let (name, ty, value_idx) = self.const_path(idx)?;
        if matches!(
            self.ast.types[crate::alias::resolve(self.ast, ty)].kind,
            TypeRefKind::Array { .. }
        ) {
            self.error(
                ErrorCode::E2005,
                lstr!(
                    en: "constant array '{name}' cannot be used as a value; index it (e.g. {name}[i])";
                    tr: "'{name}' sabit dizisi değer olarak kullanılamaz; indeksleyin (ör. {name}[i])"
                ),
                span,
                &lstr!(
                    en: "a whole-array constant is only valid as a register initializer";
                    tr: "bütün dizi sabiti yalnız register başlangıç değeri olabilir"
                ),
            );
            return None;
        }
        // Enum tipli const kullanım yerinde varyant adıyla iner (ADR-0074).
        if self.enum_of_type(ty).is_some() {
            return Some(self.emit_prec(value_idx, None, PREC_ATOM, false));
        }
        // Skaler const SV'de bildirilmez; katlanamazsa çıplak ad tanımsız
        // kalırdı ("Volt tamam, çıktı geçersiz") — açık tanı (ADR-0083).
        self.write_const_value(name, ty, value_idx, ctx, span)
    }

    /// Bir sabitin değerini (`value_idx`, kök kapsamda) bildirilen tipi
    /// `ty`'nin genişliğinde (bağlam daha genişse bağlamınkinde) literal
    /// olarak yazar: skaler `const` ve toplu sabitin yaprağı (#600) aynı
    /// yoldan. Katlanamayan değerde E0003 ve `None`.
    pub(crate) fn write_const_value(
        &mut self,
        name: &str,
        ty: Idx<volt_ast::TypeRef>,
        value_idx: Idx<Expr>,
        ctx: Option<Sig>,
        span: volt_span::Span,
    ) -> Option<String> {
        let Some(value) = self.eval_const(value_idx) else {
            let what = lstr!(
                en: "constant '{name}' whose value the SystemVerilog emitter cannot fold";
                tr: "değeri SystemVerilog üreticisinin katlayamadığı '{name}' sabiti"
            );
            // `as`, `~`, `clog2` (#422): ileti aynı, reason nedeni söyler.
            match crate::unfoldable::find(self.ast, &*self, value_idx, Some(name)) {
                Some(found) => self.refuse_unfoldable(
                    ErrorCode::E0003,
                    lstr!(
                        en: "not supported yet: {what}";
                        tr: "henüz desteklenmiyor: {what}"
                    ),
                    span,
                    &found,
                    crate::unfoldable::Target::Const(name),
                ),
                None => self.future(span, &what),
            }
            return None;
        };
        let base = if let ExprKind::IntLit { base, .. } = &self.ast.exprs[value_idx].kind {
            *base
        } else {
            NumBase::Dec
        };
        let declared = self.sig_of_typeref(ty, span);
        let sig = widen_sig(declared, ctx);
        Some(self.fmt_int(value, base, sig, span))
    }

    /// Zero/sign-extend veya daraltma (§6). Basit isimde ADR-0036'nın
    /// `{{n{x[msb]}}, x}` / `x[w-1:0]` biçimleri korunur; bileşik
    /// operandda SV boyut dönüşümü `W'(expr)` basılır (ADR-0041).
    fn emit_cast(
        &mut self,
        cast_idx: Idx<Expr>,
        operand: Idx<Expr>,
        ty: Idx<volt_ast::TypeRef>,
        span: volt_span::Span,
    ) -> String {
        let Some(target) = self.sig_of_typeref(ty, span) else {
            return self.emit_prec(operand, None, PREC_ATOM, false);
        };
        // ADR-0081 ikame kipi: argüman/sonuç parametre ya da dönüş
        // tipinin genişliğinde hesaplanır — SV boyut dönüşümü işleneni
        // atama bağlamında (hedef genişlikte) değerlendirir.
        if self.inline_notes.sized_casts.contains(&cast_idx) {
            let inner =
                self.in_own_region(|e| e.emit_prec(operand, Some(target), PREC_TERNARY, false));
            self.written = target.width;
            let source = self.natural_sig(operand).map_or(0, |s| s.width);
            return self.size_cast(target.width, source, &inner);
        }
        // Basit ad SV'de seçilebilen addır: literale katlanan ad (const,
        // döngü değişkeni, ikame edilen argüman) bileşik işlenen gibi boyut
        // dönüşümüyle yazılır; SV literalden bit seçemez (#595:
        // `(-8'sd1)[2:0]` geçersiz, `3'(-8'sd1)` 7).
        let simple = matches!(&self.ast.exprs[operand].kind, ExprKind::Path(_))
            && self.is_selectable_base(operand);
        // Kaynak doğal genişliğindedir (ADR-0025: `as` aralığı doğal
        // genişliğe sabitler): bileşik işlenen o genişlikte hesaplanır,
        // `(a - b) as u16` borç bitini, `(x + x) as u7` taşmayı görür (#117).
        // Değeri genişlikten bağımsız işlenende (taşmasız `+`, `*`, bit
        // işlemi) boyut dönüşümünün bağlamı yeter ve kaba genişlik eski
        // metni korur.
        let nat = if simple {
            self.width_of(operand)
        } else {
            self.natural_sig(operand)
        };
        // Değeri genişlikten bağımsız ağaçta kaba genişlik yeter (boyut
        // dönüşümü bağlamı kurar, eski metin korunur), yalnız kaba genişlik
        // hedefe eşitken değil: `(x + y) as i25` (x, y : i25) doğal
        // genişlikte (i26) daraltmadır, dönüşüm düşmemeli.
        let tree_dep = !simple && self.tree_width_dependent(operand);
        let src = if simple {
            nat
        } else {
            op_width::cast_source_width(self, operand, nat.map(Width::from), target.into())
                .map(Sig::from)
        };
        // Soneksiz literal (`0 as bits<8>`) ve parantezli negatifi
        // (`(-1) as u8`, ADR-0115): hedef genişliğinde boyutlandırılmış
        // literal — ara genişlik yoktur (ADR-0051); sığmayan değer hedefin
        // alt bitleridir (`fmt_int`'in örüntü kuralları).
        let literal = |e: Idx<Expr>| {
            matches!(
                self.ast.exprs[e].kind,
                ExprKind::IntLit { suffix: None, .. }
            )
        };
        let negated_literal = matches!(
            self.ast.exprs[operand].kind,
            ExprKind::Unary { op: UnOp::Neg, operand: o } if literal(o)
        );
        // Blok içi döngü değişkeni ve onunla kurulan literal aritmetiği de
        // her yinelemede soneksiz literaldir (const-eval.md §8, #652):
        // modül düzeyi açılımın literali gibi hedef genişliğinde yazılır.
        let loop_literal = self.is_loop_literal(operand) && self.literal_value(operand).is_some();
        // Literal aritmetiği de tek bir soneksiz literaldir (type-inference.md
        // §3.6: değeri tam hesaplanır, #658): `(3 + 4) as u8` `7 as u8` gibi
        // yazılır.
        if src.is_none()
            && (matches!(self.ast.exprs[operand].kind, ExprKind::IntLit { .. })
                || negated_literal
                || loop_literal
                || self.fold_literal_arith(operand).is_some())
        {
            return self.emit_prec(operand, Some(target), PREC_ATOM, false);
        }
        // Aynı genişlikte, aynı işaretli dönüşüm işlenenini olduğu gibi
        // bırakır: işlenen dış bölgenin içindedir. Öteki dönüşüm sınırdır.
        let same_width = src.is_some_and(|s| s.width == target.width);
        let bare = same_width && !tree_dep && src.is_some_and(|s| s.signed == target.signed);
        // Trit çarpımı işleneni tipinden geniş hesaplatabilir (#825): böyle
        // işlenen kendi bölgesinde ölçülür, genişse hedefe kesilir.
        let product = self.has_trit_product(operand);
        let transparent = bare && !product;
        let (mut inner, written) = if transparent {
            let text = self.emit_prec(operand, src, PREC_ATOM, false);
            (text, self.written)
        } else {
            self.measured(|e| e.emit_prec(operand, src, PREC_ATOM, false))
        };
        // İşaret değiştiren dönüşüm (`$signed(...)`) işleneninin genişliğini
        // taşır.
        self.written = if same_width { written } else { target.width };
        if self.written > target.width {
            // Bölgenin ölçüsüne girmez: yanındaki çarpım tipine kesilmez
            // (`yosys_width`).
            if !self.measuring {
                self.narrowed = self.narrowed.max(written);
            }
            inner = format!("{}'({inner})", target.width);
            self.written = target.width;
        }
        // Kesilmeyen çıplak metni daha geniş dış bölge kendi genişliğinde
        // hesaplardı.
        if bare && product {
            return self.cut_shl(target, inner);
        }

        let Some(src) = src else {
            // Değeri katlanamayan enum (#498): E0003 enum'un bildiriminde;
            // genişlik o yüzden bilinmez, ikinci bir tanı yanıltır.
            if let Some(decl) = self.enum_of_expr(operand) {
                if self.refuse_unfoldable_enum(decl) {
                    return inner;
                }
            }
            self.error(
                ErrorCode::E2005,
                lstr!(
                    en: "cannot determine the width of the cast source";
                    tr: "dönüşüm kaynağının genişliği belirlenemiyor"
                ),
                span,
                &lstr!(
                    en: "specify the operand's type explicitly";
                    tr: "operandın tipini açıkça belirtin"
                ),
            );
            return inner;
        };

        // Enum kodu sıfır genişletmeyle çıkar: `N'(e)` (ADR-0074 kural 5).
        if self.enum_of_expr(operand).is_some() {
            return if target.width > src.width {
                // Genişleten boyut dönüşümü işleneni hedef genişlikte hesaplar.
                // Tek `?:`'nin kollarını Verilator sessizce genişletir; iç içe
                // `?:`'de (3+ kollu `match`, `else if`, kolu `if`/`match` olan
                // koşul) içteki kolun enum sabitine WIDTHEXPAND verir (#634).
                // Öz-belirlenimli sınır işleneni enum genişliğinde tutar; değer
                // aynıdır (sıfır genişletme). Tek `?:`'li ve yaprak kollu
                // (ad, alan, seçim, çağrının teli) işlenenin metni değişmez.
                let leaf = |e: Idx<Expr>| {
                    matches!(
                        self.ast.exprs[e].kind,
                        ExprKind::Path(_)
                            | ExprKind::Field { .. }
                            | ExprKind::Index { .. }
                            | ExprKind::Call { .. }
                    )
                };
                let single = match &self.ast.exprs[operand].kind {
                    ExprKind::If {
                        then_expr,
                        else_expr,
                        ..
                    } => leaf(*then_expr) && leaf(*else_expr),
                    ExprKind::Match { arms, .. } => {
                        arms.len() == 2
                            && arms
                                .iter()
                                .all(|a| matches!(a.body, MatchArmBody::Expr(b) if leaf(b)))
                    }
                    // Ad (sinyal, varyant), `prev()` ve örnek çıkışı tek
                    // atomdur; enum dalına başka biçim gelmez.
                    ExprKind::IntLit { .. }
                    | ExprKind::BoolLit(_)
                    | ExprKind::StringLit(_)
                    | ExprKind::Path(_)
                    | ExprKind::Binary { .. }
                    | ExprKind::Unary { .. }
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
                    | ExprKind::Error => true,
                };
                let inner = if single {
                    inner
                } else {
                    format!("$unsigned({inner})")
                };
                format!("{}'({inner})", target.width)
            } else {
                inner
            };
        }
        // Bileşik işlenen değeri genişliğe bağlıysa (`~`, kaydırma,
        // işaretsiz çıkarma, kesilen esnek işlenen) genişleten boyut
        // dönüşümü ve dış bağlam (aynı genişlikte, aynı işaretli dönüşüm
        // işlenenini olduğu gibi bırakır) onu daha geniş hesaplardı:
        // öz-belirlenimli sınırla yalıtılır. Daraltmada ve işaret
        // değişiminde gerekmez (boyut dönüşümü işleneni doğal genişliğinde
        // görür; `$signed`/`$unsigned` zaten sınırdır).
        // İşlenen aynı genişlik dönüşümlerinden oluşan bir zincirse metni
        // çıplak bileşik ifadedir (#303): işaretli kaynağı genişleten boyut
        // dönüşümü (`11'(…)`) onu hedef genişlikte hesaplardı. İşaretsiz
        // kaynak birleştirmeyle genişler; birleştirmenin öğesi zaten
        // öz-belirlenimlidir.
        let bare_chain =
            target.width > src.width && src.signed && self.is_bare_cast(operand, &inner);
        let isolate = bare_chain
            || (tree_dep
                && (target.width > src.width
                    || (target.width == src.width && target.signed == src.signed)));
        let inner = if isolate {
            let sign = if src.signed { "$signed" } else { "$unsigned" };
            format!("{sign}({inner})")
        } else {
            inner
        };
        // SV ifadesinin işareti hedefin işareti olmalı (#115): birleştirme
        // ve dilim işaretsizdir, boyut dönüşümü kaynağın işaretini taşır.
        let fix_sign = |text: String, sv_signed: bool| -> String {
            match (target.signed, sv_signed) {
                (true, false) => format!("$signed({text})"),
                (false, true) => format!("$unsigned({text})"),
                _ => text,
            }
        };
        // Kendi genişliğini taşıyan kaynak (ad, alan, seçim, birleştirme,
        // literal, dönüşüm) birleştirmeyle sıfır genişletilir; bileşik
        // ifade birleştirmede kendi (kaba) genişliğinde hesaplanırdı
        // (`{{8{1'b0}}, (a - b)}` borç bitini kaybeder, #117).
        let self_sized = matches!(
            &self.ast.exprs[operand].kind,
            ExprKind::Path(_)
                | ExprKind::Field { .. }
                | ExprKind::Index { .. }
                | ExprKind::Range { .. }
                | ExprKind::PartSelect { .. }
                | ExprKind::Concat(_)
                | ExprKind::IntLit { .. }
                | ExprKind::Cast { .. }
        );
        // Değeri genişlikten bağımsız bileşik işlenen hedef genişlikte
        // basılır, atomları açıkça genişletilerek: `W'(a + b)` SV'de içini
        // W bitte hesaplar ama Verilator içteki örtük genişlemeye WIDTHEXPAND
        // verir (varsayılan olarak ölümcül, #123).
        if target.width > src.width && !simple && !self_sized && !tree_dep {
            let ctx = Sig {
                width: target.width,
                signed: src.signed,
            };
            let text = self.in_own_region(|e| e.emit_prec(operand, Some(ctx), PREC_ATOM, false));
            // Boyut dönüşümü sınırdır: dışta ikinci bir dönüşüm
            // (`x as i13 as i40`) bağlamı içeri itmesin.
            return fix_sign(format!("{}'({text})", target.width), src.signed);
        }
        if target.width > src.width {
            let n = target.width - src.width;
            match (src.signed, simple, self_sized) {
                // sign-extend: {{N{a[msb]}}, a} — basit isimde
                (true, true, _) => fix_sign(
                    format!("{{{{{n}{{{inner}[{}]}}}}, {inner}}}", src.width - 1),
                    false,
                ),
                (false, _, true) => fix_sign(format!("{{{{{n}{{1'b0}}}}, {inner}}}"), false),
                _ => fix_sign(format!("{}'({inner})", target.width), src.signed),
            }
        } else if target.width == src.width {
            // Aynı genişlikte işaret DEĞİŞİYORSA no-op değildir (ADR-0036):
            // $signed/$unsigned sarmalayıcısı hem karşılaştırma/kaydırma
            // semantiğini kurar hem de SV işaret-bağlamı sızıntısını kesen
            // öz-belirlenimli (self-determined) bir sınır oluşturur.
            if target.signed && !src.signed {
                format!("$signed({inner})")
            } else if !target.signed && src.signed {
                format!("$unsigned({inner})")
            } else {
                inner
            }
        } else if simple {
            // daraltma: basit isim dilimlenir
            fix_sign(format!("{inner}[{}:0]", target.width - 1), false)
        } else {
            let cut = self.size_cast(target.width, src.width, &inner);
            fix_sign(cut, src.signed)
        }
    }

    /// Değeri hesaplandığı genişliğe bağlı mı (#117; `volt_ast::op_width`).
    pub(crate) fn width_dependent(&mut self, idx: Idx<Expr>) -> bool {
        op_width::width_dependent(self, idx)
    }

    /// Boyut dönüşümü (#604): `width'(text)`, işlenen `source` bit. IEEE
    /// 1800 dönüşüme kendi genişliğini verir; Yosys 0.66 işlenenin
    /// genişliğini de bağlama katar (genişlik tespiti işleneni bağlamla
    /// birlikte tarar), bağlamın işlemi o genişlikte hesaplanır
    /// (`~(2'((8'hA5) >> 6))` 8 bitte). Dönüşüm değerini doğru keser.
    /// `narrowed` o genişliği (işlenenin içindeki daha geniş bir dönüşümün
    /// genişliği de bağlama geçer) bölgedeki işlemlere taşır: daraltan
    /// dönüşümde daha geniş hesaplanınca değişen işlem kendi genişliğine
    /// kesilir (`cut_if_narrowed`, `cut_garbling_operand`). İşlenen
    /// dönüşümden geniş değilse genişlik bağlamda zaten vardır.
    fn size_cast(&mut self, width: impl std::fmt::Display, source: u32, text: &str) -> String {
        self.narrowed = self.narrowed.max(source);
        format!("{width}'({text})")
    }

    /// Kendi genişliğinden daha geniş hesaplanınca alt bitlerinin
    /// genişletilmişi olmayan bir sonuç veren işlem (#604; `width_dependent`
    /// alt kümesi): işaretsiz `~` (üst bitler 1 olur), işaretsiz `-` (borç
    /// yukarı taşar), `<<` (dışarı kayan bit kalır), esnek işlenenli `+`,
    /// `-`, `*` ve Trit çarpımı (doğal genişlikte sarmaz). `>>` sıfır ya da
    /// işaretle genişletilmiş doğru değeri doğru kaydırır; `&`, `|`, `^`
    /// genişletilmiş işlenenlerden genişletilmiş sonucu verir; işaretli `~`
    /// işaret genişletmesinden sonra da aynı değerdir (Yosys 0.66'da
    /// ölçüldü).
    fn garbles_wider(&mut self, idx: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[idx].kind;
        if matches!(kind, ExprKind::Binary { op, .. } if *op == BinOp::Shr || is_bitwise(*op)) {
            return false;
        }
        if matches!(
            kind,
            ExprKind::Unary {
                op: UnOp::BitNot,
                ..
            }
        ) {
            return !self.natural_sig(idx).is_some_and(|s| s.signed);
        }
        self.width_dependent(idx)
    }

    /// `garbles_wider`, ifadenin Yosys bölgesi boyunca: bağlamın içeri
    /// aktığı işlenenler (aritmetik ve bit işlemi, kaydırmanın sol işleneni,
    /// `-` ve `~`, `if`/`match` kolları, `as`). Seçim, karşılaştırma,
    /// birleştirme ve çağrı kendi bölgesidir. `as` yalıtılmadan da
    /// yazılabildiği için (aynı genişlik, #303) içine bakılır.
    fn region_garbles(&mut self, idx: Idx<Expr>) -> bool {
        if self.garbles_wider(idx) {
            return true;
        }
        let ast = self.ast;
        match &ast.exprs[idx].kind {
            ExprKind::Binary { op, lhs, rhs } if is_arith(*op) || is_bitwise(*op) => {
                let (lhs, rhs) = (*lhs, *rhs);
                self.region_garbles(lhs) || self.region_garbles(rhs)
            }
            ExprKind::Binary {
                op: BinOp::Shl | BinOp::Shr,
                lhs,
                ..
            } => {
                let lhs = *lhs;
                self.region_garbles(lhs)
            }
            ExprKind::Unary {
                op: UnOp::Neg | UnOp::BitNot,
                operand,
            } => {
                let operand = *operand;
                self.region_garbles(operand)
            }
            ExprKind::Cast { expr, .. } => {
                let expr = *expr;
                self.region_garbles(expr)
            }
            ExprKind::If { .. } | ExprKind::Match { .. } => value_arms(&ast.exprs[idx].kind)
                .unwrap_or_default()
                .into_iter()
                .any(|e| self.region_garbles(e)),
            ExprKind::Binary { .. }
            | ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Unary { .. }
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => false,
        }
    }

    /// Bir bölgeyi paylaşan işlenenlerden biri daraltan boyut dönüşümü
    /// taşıyorsa Yosys öbürlerini de o dönüşümün işleneninin genişliğinde
    /// (`beside`, öbür işlenenlerin `narrowed`'ı) hesaplar (#604): bu
    /// genişlik bölgenin genişliğinden büyükse, daha geniş hesaplanınca
    /// değişen işlem taşıyan işlenen bölgenin genişliğine kesilir. Boyut
    /// dönüşümü işlenenini Yosys'te de kendi bölgesinde hesaplar; bütünüyle
    /// boyut dönüşümü olan metin zaten yalıtılmıştır.
    pub(crate) fn cut_garbling_operand(
        &mut self,
        operand: Idx<Expr>,
        (text, written): (String, u32),
        width: Option<Sig>,
        beside: u32,
    ) -> (String, u32) {
        match width.map(|w| self.yosys_width(operand, w.width)) {
            Some(w) if beside > w && !is_whole_size_cast(&text) && self.region_garbles(operand) => {
                if self.measuring {
                    self.cuts.insert(operand, Cut::ByParent);
                }
                (self.at_region(w, format!("{w}'({text})")), w)
            }
            _ => (text, written),
        }
    }

    /// İşlenenlerindeki daraltan boyut dönüşümü Yosys'te bölgeyi işlemin
    /// genişliğinden (`width`) daha geniş yapıyorsa (`narrowed`), daha geniş
    /// hesaplanınca değişen işlem kendi genişliğine kesilir (#604):
    /// `2'(~(2'((8'hA5) >> 6)))`. Yosys dış dönüşümün içini daha geniş
    /// hesaplasa da alt bitler doğrudur; dönüşüm onları keser. IEEE 1800'de
    /// işlem zaten bu genişliktedir, dönüşüm değeri değiştirmez. `None`:
    /// kesilmez.
    fn cut_if_narrowed(
        &mut self,
        idx: Idx<Expr>,
        text: &str,
        width: Option<Sig>,
    ) -> Option<String> {
        match width.map(|w| self.yosys_width(idx, w.width)) {
            Some(w) if self.narrowed > w && self.garbles_wider(idx) => {
                if self.measuring {
                    self.cuts.insert(idx, Cut::Itself(self.written));
                }
                self.written = w;
                Some(format!("{w}'({text})"))
            }
            _ => None,
        }
    }

    /// Yosys'e karşı kesilen `idx`'in genişliği. Ölçülürken de kesilen kendi
    /// tipine (`own`) kesilir. Ölçüden sonra kesileni, bir Trit çarpımını
    /// kesen `as` (#825) kestirir: SV onu bölgenin genişliğinde hesaplar,
    /// orada kesmek değerini değiştirmez.
    fn yosys_width(&self, idx: Idx<Expr>, own: u32) -> u32 {
        if self.measuring || self.cuts.contains_key(&idx) {
            own
        } else {
            own.max(self.region.unwrap_or(0))
        }
    }

    /// Daha geniş bağlama giren değeri genişliğe bağlı işlenen (#117):
    /// doğal genişliğinde hesaplanır ve `W'($unsigned(...))` /
    /// `W'($signed(...))` ile yalıtılır. Kaydırma ve `~` zaten
    /// `widen_if_narrow`'da yalıtılır (ADR-0106 §6).
    fn isolate_if_dependent(&mut self, idx: Idx<Expr>, ctx: Option<Sig>) -> Option<String> {
        let ctx = ctx?;
        let kind = &self.ast.exprs[idx].kind;
        if matches!(
            kind,
            ExprKind::Binary {
                op: BinOp::Shl | BinOp::Shr,
                ..
            } | ExprKind::Unary {
                op: UnOp::BitNot,
                ..
            }
        ) {
            return None;
        }
        let nat = self.natural_sig(idx)?;
        if nat.width >= ctx.width || nat.signed != ctx.signed || !self.width_dependent(idx) {
            return None;
        }
        let inner = self.in_own_region(|e| e.emit_prec(idx, Some(nat), PREC_TERNARY, false));
        let sign = if nat.signed { "$signed" } else { "$unsigned" };
        Some(self.cast_at_region(ctx.width, &format!("{sign}({inner})")))
    }

    /// Sayısal literal boyutlandırma (§10). Negatif değer `-16'sd2`.
    /// Değer işaret ve büyüklüktür (#207): 2^128 - 1'e kadar her literal
    /// kendi değeriyle yazılır, doyurulmaz.
    pub(crate) fn fmt_int(
        &mut self,
        value: impl Into<LitValue>,
        base: NumBase,
        sig: Option<Sig>,
        span: volt_span::Span,
    ) -> String {
        let value = value.into();
        let Some(sig) = sig else {
            self.error(
                ErrorCode::E2005,
                lstr!(
                    en: "cannot determine the width of the literal '{value}'";
                    tr: "'{value}' literalinin genişliği belirlenemiyor"
                ),
                span,
                &lstr!(
                    en: "assign to a target type or add a suffix (e.g. 42u8)";
                    tr: "hedef tipe atayın veya sonek ekleyin (ör. 42u8)"
                ),
            );
            return value.to_string();
        };
        let LitValue { neg, mag } = value;
        // Literal bağlamının genişliğinde yazılır, bölge genişse oradan
        // genişler (#803): sığmayanın kesilmiş örüntüsü de öyle.
        if self.region.is_some() {
            let text = self.in_own_region(|e| e.fmt_int(value, base, Some(sig), span));
            return self.at_region(sig.width, text);
        }
        let w = sig.width;
        let minus = if neg { "-" } else { "" };
        // İşaretli bağlamda her taban işaretli yazılır: işaretsiz bir
        // işlenen SV'de bütün işlemi işaretsiz yapar (#116).
        let s = if sig.signed { "s" } else { "" };
        // W bitlik örüntünün maskesi; büyüklük en çok 128 bittir.
        let wmask = if w >= 128 {
            u128::MAX
        } else {
            (1u128 << w) - 1
        };
        // Bağlamdan geniş pozitif literal (esnek işlenenin yanındaki
        // literal, daha dar bit işlemi bağlamında): SV onu zaten keser;
        // kesilmiş örüntüyle yazılır, Verilator WIDTHTRUNC vermez (#123).
        let max = match (sig.signed, w) {
            (true, w) if w <= 128 => wmask >> 1,
            _ => wmask,
        };
        if !neg && mag > max {
            let pattern = mag & wmask;
            return format!("{w}'{s}h{pattern:X}");
        }
        // `-W'sdM`, M = 2^(W-1) iken `W'sdM` kendisi negatiftir; daha geniş
        // bağlamda genişleyip olumsuzlanınca pozitif olurdu (#116): en
        // küçük negatif değer örüntüsüyle yazılır (`8'sh80`). Örüntü
        // -M'nin W bitlik ikiye tümleyenidir.
        if sig.signed && neg && mag > max {
            let pattern = mag.wrapping_neg() & wmask;
            return format!("{w}'sh{pattern:X}");
        }
        match base {
            NumBase::Hex => format!("{minus}{w}'{s}h{mag:X}"),
            NumBase::Bin => format!("{minus}{w}'{s}b{mag:b}"),
            NumBase::Oct => format!("{minus}{w}'{s}o{mag:o}"),
            NumBase::Dec => format!("{minus}{w}'{s}d{mag}"),
        }
    }
}

/// Literal değeri, işaret ve büyüklük olarak (#207). `IntLit`'in değeri
/// 2^128 - 1'e kadar `u128`'dir (ast-nodes.md), `-K` onun negatifidir:
/// ikisi de `i128`'e sığmayabilir. Ne doyurulur ne sarılır.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LitValue {
    neg: bool,
    mag: u128,
}

impl LitValue {
    pub(crate) fn pos(mag: u128) -> Self {
        Self { neg: false, mag }
    }

    /// `-mag`; `-0` sıfırdır.
    pub(crate) fn neg(mag: u128) -> Self {
        Self { neg: mag != 0, mag }
    }
}

impl From<i128> for LitValue {
    fn from(v: i128) -> Self {
        Self {
            neg: v < 0,
            mag: v.unsigned_abs(),
        }
    }
}

impl std::fmt::Display for LitValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.neg {
            write!(f, "-{}", self.mag)
        } else {
            write!(f, "{}", self.mag)
        }
    }
}

fn suffix_sig(suffix: volt_ast::IntSuffix) -> Sig {
    use volt_ast::IntSuffix::*;
    match suffix {
        U8 => Sig {
            width: 8,
            signed: false,
        },
        U16 => Sig {
            width: 16,
            signed: false,
        },
        U32 => Sig {
            width: 32,
            signed: false,
        },
        U64 => Sig {
            width: 64,
            signed: false,
        },
        I8 => Sig {
            width: 8,
            signed: true,
        },
        I16 => Sig {
            width: 16,
            signed: true,
        },
        I32 => Sig {
            width: 32,
            signed: true,
        },
        I64 => Sig {
            width: 64,
            signed: true,
        },
    }
}
