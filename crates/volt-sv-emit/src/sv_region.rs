//! Bir SV bölgesinin gerçek genişliği (#803).
//!
//! Üretici her işlemi dilin verdiği genişlikte yazar (`volt_ast::op_width`):
//! kesme ve yalıtma kararları o genişlikle verilir. Trit çarpımı bundan
//! geniş olabilir: `t * (s + s)` (s : i8) 9 bitte, `t * (s * r)` 16 bitte
//! yazılır (ADR-0145), yanındaki işlem 8 bitte. SV bağlam-belirlenimli bir
//! bölgeyi en geniş üyesinin genişliğinde hesaplar, dar üyeleri örtük
//! genişletir; Verilator buna WIDTHEXPAND, dar hedefe WIDTHTRUNC der ve
//! `volt test` durur.
//!
//! O genişlik kuraldan değil yazılan metinden ölçülür: üretici her düğümden
//! sonra metnin SV genişliğini `written`'a koyar. İçinde Trit çarpımı olan
//! bölge iki kez yazılır ([`Emitter::emit_region`]): ilki genişliği ölçer,
//! ikincisi dar yaprakları oraya açıkça genişletir ([`Emitter::at_region`]).
//! Hiçbir karar bu genişliğe bakmaz: değer, SV'nin aynı metni örtük
//! genişletmeyle hesapladığı değerdir. Kararları buna bağlamak değeri
//! değiştirirdi: `((c ? s : t * (s * r)) + r) as i16` toplamı 9 bite keser,
//! 16 bite değil.
//!
//! Tek istisna çarpımın yanındaki `<<`'dir (#816, #817): sonucu sol
//! işleneninin tipindedir (type-inference.md), geniş bölgede hesaplansa
//! tipin attığı bitler kalır. Sol işleneninde esnek bir çarpım yoksa kendi
//! bölgesidir, tam tipinin genişliğindedir ve dışarıya ondan sonra genişler
//! ([`Emitter::cut_shl`]): `(t * s) << 1` 8 bittir. Çarpım, iN yanının tipi
//! tek genişlik değil bir aralıksa esnektir (`t * (s * r)`, i8..i16); sol
//! işleneninde böyle bir çarpım olan `<<` bölgenin içinde, çarpımın
//! genişliğinde kalır: `(r * (t * (s * 3))) << 1` 16 bittir (#818).

use std::cmp::Ordering;

use volt_ast::op_width::{int_range, is_arith, is_bitwise, value_arms};
use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};

use crate::expr::{is_comparison, Sig};

use crate::Emitter;

/// Metni yazıldıktan sonra boyut dönüşümüyle kesilen ifade: kendi
/// bölgesidir, genişliği dış bölgeye geçmez.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Cut {
    /// Taşıyan işlem keser (`cut_garbling_operand`).
    ByParent,
    /// İfade kendini keser (`cut_if_narrowed`); kesilmeden önceki genişlik.
    Itself(u32),
}

/// Genişliği henüz ölçülmeyen çarpımlı bölge: hiçbir metni genişletmez.
const UNMEASURED: u32 = 1;

impl Emitter<'_> {
    /// `write`'ı kendi bölgesinde koşar: dış bölgenin genişliği içeri
    /// geçmez. İkinci değer yazılan metnin genişliğidir.
    pub(crate) fn measured<T>(&mut self, write: impl FnOnce(&mut Self) -> T) -> (T, u32) {
        let region = self.region.take();
        let outer = std::mem::take(&mut self.written);
        let out = write(self);
        self.region = region;
        (out, std::mem::replace(&mut self.written, outer))
    }

    pub(crate) fn in_own_region<T>(&mut self, write: impl FnOnce(&mut Self) -> T) -> T {
        self.measured(write).0
    }

    /// Bölgenin kökü `idx` yazılıyor. Ölçerken iç bölgeler de bir kez
    /// yazılır: genişlikleri ölçülen metinde de aynıdır. `measure`, içinde
    /// çarpım olmayan bölgeyi de ölçtürür.
    ///
    /// `region`, çarpımsız bölgede 0'dır, ölçülen çarpımlı bölgede
    /// [`UNMEASURED`].
    pub(crate) fn emit_region(
        &mut self,
        idx: Idx<Expr>,
        measure: bool,
        mut write: impl FnMut(&mut Self) -> String,
    ) -> String {
        let whole = if self.enclosed {
            None
        } else {
            self.whole_shl_operand(idx)
        };
        let outer = std::mem::replace(&mut self.whole_shl, whole);
        let cast = matches!(self.ast.exprs[idx].kind, ExprKind::Cast { .. });
        let enclosed = std::mem::replace(&mut self.enclosed, !cast);
        let text = self.emit_measured(idx, measure, &mut write);
        self.enclosed = enclosed;
        self.whole_shl = outer;
        text
    }

    /// `emit_region`'ın gövdesi, `whole_shl` kurulmuşken.
    fn emit_measured(
        &mut self,
        idx: Idx<Expr>,
        measure: bool,
        write: &mut impl FnMut(&mut Self) -> String,
    ) -> String {
        let wide = measure || self.holds_trit_product(idx);
        self.region = Some(if wide { UNMEASURED } else { 0 });
        if self.measuring {
            return write(self);
        }
        let cuts = std::mem::take(&mut self.cuts);
        if wide {
            let state = (self.pushed, self.push_arms_of, self.narrowed);
            let loop_width = self.loop_width.len();
            self.measuring = true;
            write(self);
            self.measuring = false;
            self.loop_width.truncate(loop_width);
            (self.pushed, self.push_arms_of, self.narrowed) = state;
            self.region = Some(match self.cuts.get(&idx) {
                Some(&Cut::Itself(width)) => width,
                _ => self.written,
            });
        }
        let text = write(self);
        self.cuts = cuts;
        text
    }

    /// `width` bitlik metin, bölge ondan genişse bölgenin genişliğinde.
    pub(crate) fn at_region(&self, width: u32, text: String) -> String {
        match self.region {
            Some(region) if region > width => format!("{region}'({text})"),
            _ => text,
        }
    }

    /// Kendi bölgesindeki `text` `target` bite dönüştürülür ve bölge
    /// genişse oradan genişler.
    pub(crate) fn cast_at_region(&mut self, target: u32, text: &str) -> String {
        self.written = target;
        self.at_region(target, format!("{target}'({text})"))
    }

    /// Çarpımlı bölgede, kendi tipinde hesaplanan `<<` mi?
    pub(crate) fn is_sized_shl(&mut self, idx: Idx<Expr>) -> bool {
        matches!(self.region, Some(1..)) && self.is_free_shl(idx)
    }

    /// Sol işleneninde esnek bir Trit çarpımı olmayan `<<` mi?
    fn is_free_shl(&mut self, idx: Idx<Expr>) -> bool {
        let ExprKind::Binary {
            op: BinOp::Shl,
            lhs,
            ..
        } = self.ast.exprs[idx].kind
        else {
            return false;
        };
        !self.has_flexible_product(lhs)
    }

    /// Bağlamın içine aktığı parçalarda iN yanı esnek (ADR-0025) bir Trit
    /// çarpımı var mı? Aralığı bilinmeyen yan esnek sayılır.
    fn has_flexible_product(&mut self, idx: Idx<Expr>) -> bool {
        let flexible = self
            .trit_product_int_side(idx)
            .is_some_and(|side| int_range(self, side).is_none_or(|r| r.lo < r.hi));
        flexible
            || region_parts(&self.ast.exprs[idx].kind)
                .into_iter()
                .any(|e| self.has_flexible_product(e))
    }

    /// Kendi bölgesinde yazılmış `own` tipindeki `<<`, dış bölgede.
    pub(crate) fn cut_shl(&self, own: Sig, text: String) -> String {
        match self.region.unwrap_or(0).cmp(&own.width) {
            Ordering::Less | Ordering::Equal => text,
            Ordering::Greater => {
                let sign = if own.signed { "$signed" } else { "$unsigned" };
                self.at_region(own.width, format!("{sign}({text})"))
            }
        }
    }

    /// En dıştaki `idx` işleminin kesilmeden yazılan `<<` işleneni:
    /// yanındaki Trit çarpımı en az onun kadar geniştir. İşlemi 8 bite
    /// indiren çarpımın i8 tipidir, çarpım 16 bittir; `<<` kesilse işlem
    /// de, çarpımıyla birlikte, kesilirdi (`cut_if_narrowed`, #816). Dar
    /// hedef alt bitleri okur: kesilmemesi onu değiştirmez. Bölmenin
    /// işlenenleri dilin kesmesindedir (ADR-0112); başka bir ifadenin
    /// içindeki işlem 0.1.27'deki gibi kesilir.
    fn whole_shl_operand(&mut self, idx: Idx<Expr>) -> Option<Idx<Expr>> {
        let ExprKind::Binary { op, lhs, rhs } = self.ast.exprs[idx].kind else {
            return None;
        };
        if !(is_arith(op) || is_bitwise(op)) || matches!(op, BinOp::Div | BinOp::Rem) {
            return None;
        }
        let (shl, side) = match (
            self.trit_product_int_side(lhs),
            self.trit_product_int_side(rhs),
        ) {
            (Some(side), None) => (rhs, side),
            (None, Some(side)) => (lhs, side),
            (Some(_), Some(_)) | (None, None) => return None,
        };
        if !self.is_free_shl(shl) {
            return None;
        }
        let own = self.natural_sig(shl)?.width;
        let product = self.natural_sig(side)?.width;
        match product.cmp(&own) {
            Ordering::Less => None,
            Ordering::Equal | Ordering::Greater => Some(shl),
        }
    }

    /// `idx`'in başlattığı bölgede bir Trit çarpımı var mı? Karşılaştırmanın
    /// bölgesi iki yanıdır.
    fn holds_trit_product(&self, idx: Idx<Expr>) -> bool {
        if let ExprKind::Binary { op, lhs, rhs } = &self.ast.exprs[idx].kind {
            if is_comparison(*op) {
                return self.has_trit_product(*lhs) || self.has_trit_product(*rhs);
            }
        }
        self.has_trit_product(idx)
    }

    pub(crate) fn has_trit_product(&self, idx: Idx<Expr>) -> bool {
        self.trit_product_int_side(idx).is_some()
            || region_parts(&self.ast.exprs[idx].kind)
                .into_iter()
                .any(|e| self.has_trit_product(e))
    }
}

/// Bağlamın içine aktığı parçalar: işlenenler, kaydırmanın sol işleneni,
/// kollar ve dönüşümün kaynağı.
fn region_parts(kind: &ExprKind) -> Vec<Idx<Expr>> {
    if let ExprKind::Binary { op, lhs, rhs } = kind {
        return if is_arith(*op) || is_bitwise(*op) {
            vec![*lhs, *rhs]
        } else if matches!(op, BinOp::Shl | BinOp::Shr) {
            vec![*lhs]
        } else {
            Vec::new()
        };
    }
    if let ExprKind::Unary {
        op: UnOp::BitNot | UnOp::Neg,
        operand,
    } = kind
    {
        return vec![*operand];
    }
    if let ExprKind::Cast { expr, .. } = kind {
        return vec![*expr];
    }
    value_arms(kind).unwrap_or_default()
}
