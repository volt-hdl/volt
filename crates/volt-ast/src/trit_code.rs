//! `Trit`'in kodlaması (#436, ADR-0139 §2: kodlama bilgisi tek yerde).
//!
//! `Trit`'in değer kümesi {-1, 0, +1}'dir (ADR-0003); donanımda 2 bitlik
//! ikiye tümleyen sayı olarak saklanır (ADR-0062 Karar 1):
//!
//! | değer | kod  |
//! |-------|------|
//! | 0     | `00` |
//! | +1    | `01` |
//! | -1    | `11` |
//!
//! `10` hiçbir değerin kodu değildir (işaretli okununca -2). Bit sayısı
//! [`crate::bit_width::Scalar`]'da durur ([`WIDTH`] onu okur); işaret ve
//! kod tablosu burada. Kodu, işareti ya da kullanılmayan kodu bilmesi
//! gereken her yer bu modülü okur ve
//! `crates/volt-driver/tests/signal_class_callers_tests.rs`'teki izin
//! listesinde (`ALLOWED_TRIT`) durur: listede olmayan yeni bir okuyan ve
//! kodu elle yazan bir yer o testi düşürür.
//!
//! Modül adıyla kullanılır (`trit_code::POS`); öğeleri tek tek içe
//! aktarmak izin listesi taramasından kaçar ve test onu reddeder.

use crate::bit_width::Scalar;

/// Kodun bit sayısı ([`Scalar::bits`]).
pub const WIDTH: u32 = Scalar::Trit.bits();

/// Kod işaretli (ikiye tümleyen) okunur: SV'de `logic signed [1:0]`.
pub const SIGNED: bool = true;

/// 0'ın kodu.
pub const ZERO: u32 = 0b00;

/// +1'in kodu.
pub const POS: u32 = 0b01;

/// -1'in kodu.
pub const NEG: u32 = 0b11;

/// Hiçbir değerin kodu olmayan desen.
pub const UNUSED: u32 = 0b10;

/// Değer kümesi ve kodları, kod sırasıyla.
pub const TABLE: [(i8, u32); 3] = [(0, ZERO), (1, POS), (-1, NEG)];

/// Değerin kodu; değer kümesinin dışındaki sayı `None`.
pub const fn code_of(value: i8) -> Option<u32> {
    match value {
        0 => Some(ZERO),
        1 => Some(POS),
        -1 => Some(NEG),
        _ => None,
    }
}

/// Kodun değeri; [`UNUSED`] ve [`WIDTH`] bite sığmayan sayı `None`.
pub const fn value_of(code: u32) -> Option<i8> {
    match code {
        ZERO => Some(0),
        POS => Some(1),
        NEG => Some(-1),
        _ => None,
    }
}

/// [`WIDTH`] bitlik desenin işaretli (ikiye tümleyen) okunuşu: geçerli
/// kodda değerin kendisi, [`UNUSED`]'da -2. [`WIDTH`] bite sığmayan sayı
/// `None`.
pub const fn signed_reading(code: u32) -> Option<i8> {
    match code {
        ZERO => Some(0),
        POS => Some(1),
        UNUSED => Some(-2),
        NEG => Some(-1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_is_two_bits_and_signed() {
        assert_eq!(WIDTH, 2);
        assert_eq!(WIDTH, Scalar::Trit.bits());
        // `const` üzerinden okunur: değer derleme zamanında sabittir ve
        // Clippy sabit bir `assert!`'i reddeder.
        let signed = SIGNED;
        assert!(signed);
    }

    /// ADR-0062 Karar 1'in tablosu, elle: +1 = 01, 0 = 00, -1 = 11.
    #[test]
    fn every_value_has_the_code_of_the_decision_table() {
        assert_eq!(code_of(1), Some(0b01));
        assert_eq!(code_of(0), Some(0b00));
        assert_eq!(code_of(-1), Some(0b11));
        assert_eq!((ZERO, POS, NEG, UNUSED), (0b00, 0b01, 0b11, 0b10));
    }

    #[test]
    fn a_number_outside_the_value_set_has_no_code() {
        for value in [-128, -3, -2, 2, 3, 127] {
            assert_eq!(code_of(value), None, "{value}");
        }
    }

    #[test]
    fn every_code_but_the_unused_one_has_its_value() {
        assert_eq!(value_of(0b00), Some(0));
        assert_eq!(value_of(0b01), Some(1));
        assert_eq!(value_of(0b10), None);
        assert_eq!(value_of(0b11), Some(-1));
        for code in [4, 5, 7, u32::MAX] {
            assert_eq!(value_of(code), None, "{code}");
        }
    }

    /// 2 bitlik ikiye tümleyen: 00 → 0, 01 → 1, 10 → -2, 11 → -1.
    #[test]
    fn the_signed_reading_is_twos_complement_on_two_bits() {
        assert_eq!(signed_reading(0b00), Some(0));
        assert_eq!(signed_reading(0b01), Some(1));
        assert_eq!(signed_reading(0b10), Some(-2));
        assert_eq!(signed_reading(0b11), Some(-1));
        for code in [4, 6, u32::MAX] {
            assert_eq!(signed_reading(code), None, "{code}");
        }
    }

    /// Geçerli kodda işaretli okuma değerin kendisidir; tablo kod
    /// sırasındadır ve `code_of` ile `value_of` birbirinin tersidir.
    #[test]
    fn the_table_agrees_with_both_directions() {
        assert_eq!(TABLE, [(0, 0b00), (1, 0b01), (-1, 0b11)]);
        for (value, code) in TABLE {
            assert_eq!(code_of(value), Some(code));
            assert_eq!(value_of(code), Some(value));
            assert_eq!(signed_reading(code), Some(value));
            assert!(code < 1 << WIDTH);
        }
        assert!(TABLE.windows(2).all(|w| w[0].1 < w[1].1));
        let unused: Vec<u32> = (0..1 << WIDTH).filter(|c| value_of(*c).is_none()).collect();
        assert_eq!(unused, [UNUSED]);
    }
}
