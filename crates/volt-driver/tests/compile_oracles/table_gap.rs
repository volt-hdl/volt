//! Sabit tablosunun bilinen boşluğu (#790): üretici bir ifadeyi katladı,
//! tip denetiminin tablosunda değeri yok (`a + (1 & 3)`, u16 hedefe). İki
//! değerin farkı değildir ve üretilen SV doğrudur; hedef onu her gece
//! yeniden bulurdu. Böyle bir okuma sayılır, girdi öteki bütün kâhinlerden
//! geçer.
//!
//! Dar kural: iki yanda da değer varsa ve farklıysa, tablo enum kodu
//! vermiyorsa ya da eksik değer blok içi `for`'un bir yinelemesindeyse
//! (#644) bulgu yine bulgudur.

use super::{Finding, Oracle};
use crate::const_shadow;

/// Kuralın beklediği issue. `scripts/ci/known_failures.py` bu satırı okur:
/// issue kapanınca ya da bir PR onu kapatınca denetim düşer. Düzelten PR
/// bu dosyayı, `Report::unrecorded`'ı ve betiklerdeki okumayı kaldırır;
/// `None` ile eksik değer yine bulgudur.
pub const TABLE_GAP_ISSUE: Option<u32> = Some(790);

/// Sayılan sınıf: üreticinin değeri var, tablonunki yok.
pub fn is_unrecorded(f: &const_shadow::Finding) -> bool {
    f.class == const_shadow::Class::B1 && f.reason == const_shadow::B1_REASON
}

/// Bulgu kalanlar ve sayılan eksik değerler. `issue` kapalıysa (`None`)
/// hiçbiri sayılmaz, hepsi bulgudur.
pub fn split(findings: Vec<Finding>, issue: Option<u32>) -> (Vec<Finding>, usize) {
    let all = findings.len();
    let kept: Vec<Finding> = findings
        .into_iter()
        .filter(|f| issue.is_none() || !(f.oracle == Oracle::ConstShadow && f.unrecorded))
        .collect();
    let counted = all - kept.len();
    (kept, counted)
}
