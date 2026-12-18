//! Tip denetiminin sabit tablosunun üç eksiği (#632, ADR-0171 §5 (b1)).
//!
//! `CheckedTypes::const_value` tip denetiminin değerlendirdiği her sabit
//! değeri taşır; SV üreticisinin katladığı üç biçimde değer yoktu:
//!
//! 1. `~`'nin işleneni: tip denetimi `~`'nin işlenen tipini bildirince
//!    kökün bütün alt ifadelerini önbellekten siliyordu; `~`'ye bağlı
//!    olmayan değerler (sabitten seçimin sınırları) da gidiyordu.
//! 2. Alınmayan `if`/`match` kolu: değerlendirici yalnız alınan kolu
//!    değerlendirir; öteki koldaki literal değerler tabloda yoktu.
//! 3. `as`'ın işlenenindeki literal aritmetiği: değeri yalnız check
//!    kipinde yazılıyordu, `as`'ın işleneni synth kipindedir (#658).
//!
//! Beklenen değerler spec'ten elle: soneksiz literalin değeri yazıldığı
//! sayıdır; literal aritmetiği kesin hesaplanır, `/` sıfıra doğru
//! (const-eval.md §1, §4; type-inference.md §3.6).

use volt_ast::checked::{CheckedConst, CheckedTypes};
use volt_ast::{ExprKind, SourceFile};
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

/// Kaynağın AST'si ve tip denetiminin tablosu; analiz hatasız olmalı.
fn table(src: &str) -> (SourceFile, CheckedTypes) {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "ayrışmalı: {:?}\n{src}",
        parsed.error_codes()
    );
    let result = analyze(&parsed.ast);
    let errors: Vec<_> = result
        .diagnostics
        .iter()
        .filter(|d| !d.code.is_warning())
        .map(|d| d.code.as_str())
        .collect();
    assert!(
        errors.is_empty(),
        "analiz hatasız olmalı: {errors:?}\n{src}"
    );
    let table = result.typeck.checked_types(&parsed.ast);
    (parsed.ast, table)
}

/// Metni `text` olan her ifadenin tablodaki değeri, kaynak sırasıyla.
fn values_of(src: &str, text: &str) -> Vec<Option<CheckedConst>> {
    let (ast, table) = table(src);
    let mut found: Vec<_> = ast
        .exprs
        .iter_idx()
        .filter(|(_, e)| &src[e.span.start as usize..e.span.end as usize] == text)
        .filter(|(_, e)| !matches!(e.kind, ExprKind::Error))
        .map(|(i, e)| (e.span.start, table.const_value(i, e.span)))
        .collect();
    assert!(!found.is_empty(), "`{text}` kaynakta yok");
    found.sort_by_key(|&(start, _)| start);
    found.into_iter().map(|(_, v)| v).collect()
}

/// Tür 1 (`tests/ui/pass/604_narrowing_cast_width_dependent.volt:63`):
/// `~K[7:6]`'da `~`'nin işlenen tipi bildirilince `K[7:6]`'nın sınırları
/// önbellekten silinmemeli; değerleri `~`'nin tipine bağlı değildir.
#[test]
fn the_bounds_of_a_select_under_bit_not_stay_in_the_table() {
    let src = "
const K : u8 = 0xA5
module M {
    in  x : u8
    out y : u8
    y = x >> (~K[7:6] as u2)
}
";
    assert_eq!(values_of(src, "7"), vec![Some(CheckedConst::Int(7))]);
    assert_eq!(values_of(src, "6"), vec![Some(CheckedConst::Int(6))]);
}

/// Tür 1'in karşı yüzü: `~`'ye bağlı değer, işlenen tipiyle yeniden
/// değerlendirilir. K = 0xA5, `K[7:6]` = 0b10 = 2; `~` 2 bitte 3 - 2 = 1
/// (ADR-0167 Karar 3); `as u2` 1.
#[test]
fn a_bit_not_whose_operand_type_is_published_has_that_types_value() {
    let src = "
const K : u8 = 0xA5
module M {
    in  b : bits<4>
    out y : bool
    y = b[~K[7:6]]
}
";
    assert_eq!(values_of(src, "~K[7:6]"), vec![Some(CheckedConst::Int(1))]);
    assert_eq!(values_of(src, "7"), vec![Some(CheckedConst::Int(7))]);
}

/// Tür 2 (`tests/ui/pass/600_aggregate_const_leaf_values.volt:56`, `:61`):
/// alınmayan kolun literal değeri tabloda. A = 255: `A + 1 > 255` doğru,
/// `else` kolu alınmaz; `A == 255` doğru, `_` kolu alınmaz. Alınan kolun
/// değeri (256 / 4 = 64) zaten değerlendiricinin önbelleğindedir.
#[test]
fn a_literal_in_an_untaken_arm_has_its_value() {
    let src = "
struct P {
    a : u8
}
const A : u8 = 255
const QS : P = if A + 1 > 255 { P { a: (A + 1) / 4 } } else { P { a: 0 } }
const QMS : P = match A == 255 { true => P { a: (A + 1) / 4 }, _ => P { a: 0 } }
module M {
    out y : u8
    y = QS.a + QMS.a
}
";
    use CheckedConst::Int;
    assert_eq!(values_of(src, "0"), vec![Some(Int(0)), Some(Int(0))]);
    assert_eq!(values_of(src, "(A + 1) / 4"), vec![Some(Int(64)); 2]);
}

/// Tür 2: alınmayan koldaki literal aritmetiği de kesin değeriyle; sabit
/// adı taşıyan ifade literal değildir, değeri tablo hesaplamaz.
#[test]
fn literal_arithmetic_in_an_untaken_arm_has_its_exact_value() {
    let src = "
const A : u8 = 255
const C : u8 = if A == 0 { (7 - 1) / 4 } else { 3 }
module M {
    out y : u8
    y = C
}
";
    use CheckedConst::Int;
    assert_eq!(values_of(src, "(7 - 1) / 4"), vec![Some(Int(1))]);
    assert_eq!(values_of(src, "7 - 1"), vec![Some(Int(6))]);
    assert_eq!(values_of(src, "3"), vec![Some(Int(3))]);
}

/// Tür 3 (`tests/ui/pass/658_literal_arith_cast.volt`): `as`'ın işleneni
/// olan literal aritmetiğinin ve alt ifadelerinin değeri. Elle: 3 + 4 = 7;
/// 0 - 3 = -3; 7 / 2 = 3 (sıfıra doğru); (2 * 3) - 1 = 5.
#[test]
fn literal_arithmetic_under_a_cast_has_its_value() {
    let src = "
module M {
    out a : u8
    out e : u8
    out g : u4
    out c : u4
    a = (3 + 4) as u8
    e = (0 - 3) as i8 as u8
    g = (7 / 2) as u4
    c = ((2 * 3) - 1) as u4
}
";
    use CheckedConst::Int;
    assert_eq!(values_of(src, "3 + 4"), vec![Some(Int(7))]);
    assert_eq!(values_of(src, "0 - 3"), vec![Some(Int(-3))]);
    assert_eq!(values_of(src, "7 / 2"), vec![Some(Int(3))]);
    assert_eq!(values_of(src, "(2 * 3) - 1"), vec![Some(Int(5))]);
    assert_eq!(values_of(src, "2 * 3"), vec![Some(Int(6))]);
    assert_eq!(values_of(src, "4"), vec![Some(Int(4))]);
}

/// Tür 3'ün sınırı: işleneni çalışma anı değeri okuyan `as`'ın değeri
/// yoktur; tablo hesap yapmaz (ADR-0171 §2).
#[test]
fn a_cast_of_a_signal_expression_has_no_value() {
    let src = "
module M {
    in  x : u8
    out y : u8
    y = (x + 1) as u8
}
";
    assert_eq!(values_of(src, "x + 1"), vec![None]);
    assert_eq!(values_of(src, "(x + 1) as u8"), vec![None]);
}
