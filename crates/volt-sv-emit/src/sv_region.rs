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
//! Tek istisna `<<`'dir (#816): sonucu sol işleneninin tipindedir
//! (type-inference.md), geniş bölgede hesaplansa tipin attığı bitler kalır.
//! Çarpımlı bölgede `<<` kendi bölgesidir, tam tipinin genişliğindedir ve
//! dışarıya ondan sonra genişler ([`Emitter::cut_shl`]).

use std::cmp::Ordering;

use volt_ast::op_width::{is_arith, is_bitwise, value_arms};
use volt_ast::{BinOp, Expr, ExprKind, Idx, UnOp};

use crate::expr::{is_comparison, Sig, PREC_UNARY};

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

    pub(crate) fn in_product_region(&self) -> bool {
        self.region.unwrap_or(0) > 0
    }

    pub(crate) fn is_shl(&self, idx: Idx<Expr>) -> bool {
        matches!(
            self.ast.exprs[idx].kind,
            ExprKind::Binary { op: BinOp::Shl, .. }
        )
    }

    /// Çarpımlı bölgedeki `<<`'nin tipi; ötekilerde `None`.
    pub(crate) fn sized_shl(&mut self, idx: Idx<Expr>) -> Option<Sig> {
        let wide = self.is_shl(idx)
            && match self.region {
                Some(_) => self.in_product_region(),
                None => self.has_trit_product(idx),
            };
        if wide {
            self.natural_sig(idx)
        } else {
            None
        }
    }

    /// Kendi bölgesinde yazılmış `<<`, dış bölgede. İçindeki çarpım onu
    /// tipinden geniş yaptıysa (`src`) tipine kesilir ve `src`'ye geri
    /// genişler: yanındaki işlemlerin genişliği değişmez.
    pub(crate) fn cut_shl(&mut self, own: Sig, text: String) -> String {
        let src = self.written;
        match src.cmp(&own.width) {
            Ordering::Greater => {
                return self.at_region(src, format!("{src}'({}'({text}))", own.width));
            }
            Ordering::Less | Ordering::Equal => {}
        }
        if self.measuring {
            self.written = own.width;
            return text;
        }
        match self.region.unwrap_or(0).cmp(&own.width) {
            Ordering::Less | Ordering::Equal => text,
            Ordering::Greater => {
                let sign = if own.signed { "$signed" } else { "$unsigned" };
                self.at_region(own.width, format!("{sign}({text})"))
            }
        }
    }

    /// Trit çarpımının tamsayı yanı. Çarpım bu yanın tipindedir ve orada
    /// sarar (ADR-0145 Karar 8): içinde çarpım olan `<<` `cut_shl`'nin geri
    /// genişlettiği genişlikte değil, tipinde (bağlam genişse orada) kalır.
    pub(crate) fn emit_product_side(&mut self, x: Idx<Expr>, ctx: Option<Sig>) -> String {
        let own = match (self.is_shl(x), self.has_trit_product(x)) {
            (true, true) => self.natural_sig(x),
            _ => None,
        };
        let Some(own) = own else {
            return self.emit_operand(x, ctx, PREC_UNARY, false);
        };
        let (text, written) = self.measured(|e| e.emit_operand(x, ctx, PREC_UNARY, false));
        let width = ctx.map_or(own.width, |c| c.width.max(own.width));
        self.written = width;
        let text = match written.cmp(&width) {
            Ordering::Greater => format!("{width}'({text})"),
            Ordering::Less | Ordering::Equal => text,
        };
        self.cut_shl(Sig { width, ..own }, text)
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

    fn has_trit_product(&self, idx: Idx<Expr>) -> bool {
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
