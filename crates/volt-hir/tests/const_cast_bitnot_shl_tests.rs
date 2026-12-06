//! Tip denetiminin sabit değerlendiricisinde `as`, `~` ve `<<` (#422,
//! ADR-0167 Karar 2, 3 ve 4).
//!
//! - `as` sabit değerlendirmede de dönüşümdür: `as uN` ve `as bits<N>`
//!   değeri 2^N modunda keser, `as iN` ikiye tümleyende sarar, genişletme
//!   değeri korur; işaretli değerin işaretsiz hedefi bit örüntüsünü
//!   işaretsiz okur (type-inference.md §3.6, ADR-0115). Önce değer cast'te
//!   değişmiyordu: `x << (9 as u3)` "miktar 9" W2013'ünü, `x[K as u3]`
//!   (K : i8 = -1) "index -1" E2006'sını alıyordu.
//! - `~x`, x'in tipinin genişliğindedir: `uN` için 2^N - 1 - x; işaretli
//!   tipte ve soneksiz literalde -x - 1. Tipi bilinmeyen bileşik işlenende
//!   değer verilmez, denetim atlanır. Önce `~K` (K : u8 = 5) -6 idi ve
//!   300 bitlik `x[~K]` "index -6" E2006'sını alıyordu (donanımda 250).
//! - `<<` değer biti kaybederse taşmadır (E2022, const-eval.md §4 "taşma
//!   hatadır"). Önce `1 << 127` i128'in işaret bitine kayıyordu: `x >> (1
//!   << 127)` "invalid shift amount: -2^127" E2024'ünü alıyordu.
//!
//! Beklenen değerler spec'ten elle hesaplandı; her birinin hesabı yanında.

use volt_hir::{analyze, ConstEvaluator, ConstValue};
use volt_syntax::{parse, FileId};

/// `src`'deki `name` sabitinin değeri ve değerlendirmenin tanı kodları.
fn eval(src: &str, name: &str) -> (ConstValue, Vec<String>) {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "ayrışmalı: {:?}\n{src}",
        parsed.error_codes()
    );
    let res = volt_hir::resolve_file(&parsed.ast);
    assert!(
        res.diagnostics.iter().all(|d| d.code.is_warning()),
        "çözümleme hatasız olmalı: {:?}",
        res.error_codes()
    );
    let mut ev = ConstEvaluator::new(&parsed.ast, &res);
    let (def, _) = res.def_by_name(name).expect("sabit tanımlı olmalı");
    let value = ev.eval_const_def(def);
    let codes = ev
        .diagnostics
        .iter()
        .map(|d| d.code.as_str().to_string())
        .collect();
    (value, codes)
}

/// Tanısız değerlendirilen sabitin değeri.
fn value(src: &str, name: &str) -> ConstValue {
    let (v, codes) = eval(src, name);
    assert!(codes.is_empty(), "tanı beklenmiyor: {codes:?}\n{src}");
    v
}

fn int(src: &str, name: &str) -> i128 {
    match value(src, name) {
        ConstValue::Int(n) => n,
        other => panic!("tamsayı bekleniyor, bulunan {other:?}\n{src}"),
    }
}

/// Tam analizin (tip denetimi dahil) tanıları, sıralı kodlar ve metinler.
fn analysis(src: &str) -> (Vec<String>, String) {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "ayrışmalı: {:?}\n{src}",
        parsed.error_codes()
    );
    let result = analyze(&parsed.ast);
    let mut codes: Vec<String> = result
        .diagnostics
        .iter()
        .map(|d| d.code.as_str().to_string())
        .collect();
    codes.sort();
    let text = result
        .diagnostics
        .iter()
        .map(|d| format!("{d:?}"))
        .collect::<Vec<_>>()
        .join("\n");
    (codes, text)
}

fn codes(src: &str) -> Vec<String> {
    analysis(src).0
}

// ═══ `as`: kesme, sarma, genişletme ══════════════════════════════════

#[test]
fn a_narrowing_cast_keeps_the_low_bits() {
    // 300 = 0x12C; alt 8 bit 0x2C = 44.
    assert_eq!(int("const T : u8 = 300 as u8", "T"), 44);
    // 5 = 0b101; alt 2 bit 0b01 = 1.
    assert_eq!(int("const K : u32 = 5 as u2", "K"), 1);
    // 9 = 0b1001; alt 3 bit 0b001 = 1.
    assert_eq!(int("const K : u8 = 9 as u3", "K"), 1);
    // 256 = 0x100; alt 8 bit 0.
    assert_eq!(int("const B : u32 = 256 as bits<8>", "B"), 0);
    // 1023 = 0x3FF; alt 9 bit 0x1FF = 511.
    assert_eq!(int("const U : u32 = 1023 as uint<9>", "U"), 511);
    // Genişlik bir sabit adıyla: alt 4 bit, 0x2C & 0xF = 12.
    assert_eq!(
        int("const W : u32 = 4\nconst T : u8 = 300 as bits<W>", "T"),
        12
    );
}

#[test]
fn a_value_that_fits_is_unchanged() {
    assert_eq!(int("const T : u8 = 255 as u8", "T"), 255);
    assert_eq!(int("const T : u8 = 0 as u1", "T"), 0);
    // 127 iN'nin en büyüğü; -128 en küçüğü.
    assert_eq!(int("const S : i8 = 127 as i8", "S"), 127);
    assert_eq!(int("const S : i8 = (-128) as i8", "S"), -128);
}

#[test]
fn a_widening_cast_keeps_the_value() {
    // A + 1 = 256 (genişletmede değer korunur, ara değer kesin).
    let src = "const A : u8 = 255\nconst W : u16 = (A as u16) + 1";
    assert_eq!(int(src, "W"), 256);
    // İşaretli genişletme: -5 i16'da -5.
    let src = "const S : i8 = -5\nconst W : i16 = S as i16";
    assert_eq!(int(src, "W"), -5);
    // İşaretsizden geniş işaretliye: 200 sığar, değişmez.
    let src = "const U : u8 = 200\nconst W : i16 = U as i16";
    assert_eq!(int(src, "W"), 200);
}

#[test]
fn a_signed_target_wraps_in_twos_complement() {
    // 200 - 256 = -56; 128 - 256 = -128; 255 - 256 = -1.
    assert_eq!(int("const S : i8 = 200 as i8", "S"), -56);
    assert_eq!(int("const S : i8 = 128 as i8", "S"), -128);
    assert_eq!(int("const S : i8 = 255 as i8", "S"), -1);
    // 300 mod 256 = 44 < 128: işaret biti 0, 44.
    assert_eq!(int("const S : i8 = 300 as i8", "S"), 44);
    // i4: 9 = 0b1001, işaret biti 1: 9 - 16 = -7.
    assert_eq!(int("const S : i8 = 9 as i4", "S"), -7);
    // sint<N> de iN gibi: 6 = 0b110, 3 bitte -2.
    assert_eq!(int("const S : i8 = 6 as sint<3>", "S"), -2);
}

#[test]
fn a_signed_value_cast_to_unsigned_reads_its_bit_pattern() {
    // K = -1: alt 3 biti 0b111 = 7 (#422'nin `x[K as u3]` biçimi).
    let k = "const K : i8 = -1\n";
    assert_eq!(int(&format!("{k}const U : u8 = K as u3"), "U"), 7);
    // -1 aynı genişlikte u8: 0xFF = 255.
    assert_eq!(int(&format!("{k}const U : u8 = K as u8"), "U"), 255);
    // -1'in i8'den u16'ya genişletmesi işaretle doldurur (SV `16'(k)`):
    // 0xFFFF = 65535.
    assert_eq!(int(&format!("{k}const U : u16 = K as u16"), "U"), 65535);
    // -56 = 0xC8 (8 bit) = 200.
    let src = "const S : i8 = -56\nconst U : u8 = S as u8";
    assert_eq!(int(src, "U"), 200);
}

#[test]
fn nested_casts_apply_in_order() {
    // 300 as u8 = 44; 44 as u4 = 44 mod 16 = 12.
    assert_eq!(int("const T : u8 = (300 as u8) as u4", "T"), 12);
    // 300 as u4 = 12; 12 as u8 = 12 (genişletme).
    assert_eq!(int("const T : u8 = (300 as u4) as u8", "T"), 12);
    // -1 as u4 = 15; 15 as i4 = -1; -1 as u8 = 255.
    assert_eq!(int("const T : u8 = (((-1) as u4) as i4) as u8", "T"), 255);
    // (K - 4) as u9 (K = 3): -1 mod 512 = 511 (#490'ın geçici çözümü).
    let src = "const K : u8 = 3\nconst A : u16 = (K - 4) as u9";
    assert_eq!(int(src, "A"), 511);
}

#[test]
fn a_cast_to_a_type_alias_uses_the_alias_target() {
    // W = u3: 9 as u3 = 1.
    let src = "type W = u3\nconst K : u8 = 9 as W";
    assert_eq!(int(src, "K"), 1);
    // Takma ad zinciri: V = W = u3.
    let src = "type W = u3\ntype V = W\nconst K : u8 = 12 as V";
    assert_eq!(int(src, "K"), 4);
}

#[test]
fn a_cast_to_an_integer_type_wider_than_64_bits_cuts_and_wraps() {
    // `u65` ve üstü ayrıştırıcıdan Path olarak gelir (ADR-0031); kesme ve
    // sarma `u8` gibidir. -1 as u70 = 2^70 - 1.
    let src = "const U : uint<70> = (-1) as u70";
    assert_eq!(int(src, "U"), (1i128 << 70) - 1);
    // 2^69 i70'in işaret biti: 2^69 - 2^70 = -2^69.
    let src = "const S : sint<70> = (1 << 69) as i70";
    assert_eq!(int(src, "S"), -(1i128 << 69));
    // u70 tipli sabitte `~`: 2^70 - 1 - 5.
    let src = "const K : u70 = 5\nconst N : uint<70> = ~K";
    assert_eq!(int(src, "N"), (1i128 << 70) - 6);
}

#[test]
fn a_negative_value_cast_to_an_unsigned_type_of_128_bits_or_more_overflows() {
    // 2^128 - 1 i128'e sığmaz: derleme zamanı taşması (E2022, §1, §4).
    let (v, codes) = eval(
        "const K : i8 = -1\nconst U : uint<128> = K as uint<128>",
        "U",
    );
    assert_eq!(v, ConstValue::Error);
    assert_eq!(codes, ["E2022"]);
    // Negatif olmayan değer sığar; işaretli 128 bit her i128'i tutar.
    assert_eq!(int("const U : uint<200> = 5 as uint<200>", "U"), 5);
    let src = "const K : i8 = -1\nconst S : sint<128> = K as sint<128>";
    assert_eq!(int(src, "S"), -1);
}

// ═══ `~`: işlenenin tipinin genişliği ═════════════════════════════════

#[test]
fn bit_not_of_an_unsigned_constant_is_in_its_width() {
    // u8: 255 - 5 = 250 (SV `~8'd5`).
    let src = "const K : u8 = 5\nconst N : u32 = ~K";
    assert_eq!(int(src, "N"), 250);
    // u16: 65535 - 5 = 65530.
    let src = "const K : u16 = 5\nconst N : u32 = ~K";
    assert_eq!(int(src, "N"), 65530);
    // bits<8>: 255 - 5 = 250; uint<9>: 511 - 5 = 506.
    let src = "const K : bits<8> = 5\nconst N : u32 = ~K";
    assert_eq!(int(src, "N"), 250);
    let src = "const K : uint<9> = 5\nconst N : u32 = ~K";
    assert_eq!(int(src, "N"), 506);
    // Takma adlı tip: Byte = u8.
    let src = "type Byte = u8\nconst K : Byte = 0\nconst N : u32 = ~K";
    assert_eq!(int(src, "N"), 255);
}

#[test]
fn bit_not_of_a_signed_constant_and_of_a_literal_is_minus_x_minus_one() {
    // i8: ~5 = -6 (ikiye tümleyende), ~(-1) = 0.
    let src = "const S : i8 = 5\nconst N : i8 = ~S";
    assert_eq!(int(src, "N"), -6);
    let src = "const S : i8 = -1\nconst N : i8 = ~S";
    assert_eq!(int(src, "N"), 0);
    // Soneksiz literal: ~0 = -1, & 15 = 15 (#422'nin genişlik biçimi).
    assert_eq!(int("const W : u32 = ~0 & 15", "W"), 15);
    assert_eq!(int("const W : i32 = ~5", "W"), -6);
}

#[test]
fn bit_not_of_a_negation_is_signed() {
    // `-x` işaretlidir (type-inference, tekli eksi): ~(-5) = 5 - 1 = 4.
    assert_eq!(int("const W : i32 = ~(-5)", "W"), 4);
    // -K (K : i8 = 5) i9'da -5; ~(-5) = 4. Tip tablosu olmadan da okunur.
    let src = "const K : i8 = 5\nconst N : i32 = ~(-K)";
    assert_eq!(int(src, "N"), 4);
}

#[test]
fn bit_not_of_a_suffixed_literal_is_in_the_suffix_width() {
    // 5u8: 250; 5i8: -6.
    assert_eq!(int("const W : u32 = ~5u8", "W"), 250);
    assert_eq!(int("const W : i32 = ~5i8", "W"), -6);
}

#[test]
fn bit_not_of_a_cast_is_in_the_cast_width() {
    // 5 as u4 = 5; ~ dört bitte 15 - 5 = 10.
    let src = "const K : u8 = 5\nconst N : u32 = ~(K as u4)";
    assert_eq!(int(src, "N"), 10);
    // ~~K: iç ~ K'nın tipinde (u8), dış da: 250, sonra 5.
    let src = "const K : u8 = 5\nconst N : u32 = ~~K";
    assert_eq!(int(src, "N"), 5);
}

#[test]
fn bit_not_of_a_compound_operand_has_no_value_and_no_diagnostic() {
    // `K + 1`'in tipi esnektir (u9, bağlama göre); tip tablosu olmadan
    // genişliği bilinmez: değer verilmez, tanı da yazılmaz (ADR-0167
    // Karar 3; denetim atlanır).
    let src = "const K : u8 = 5\nconst N : u32 = ~(K + 1)";
    assert_eq!(value(src, "N"), ConstValue::Error);
}

// ═══ `<<`: değer biti kaybı taşmadır ═══════════════════════════════════

#[test]
fn a_left_shift_that_keeps_every_bit_is_exact() {
    assert_eq!(int("const Q : u32 = 1 << 8", "Q"), 256);
    assert_eq!(int("const Q : uint<127> = 1 << 126", "Q"), 1 << 126);
    // -1 << 127 = -2^127 = i128::MIN: hiçbir değer biti kaybolmaz.
    assert_eq!(int("const Q : sint<128> = (-1) << 127", "Q"), i128::MIN);
    assert_eq!(int("const Q : u32 = 0 << 127", "Q"), 0);
}

#[test]
fn a_left_shift_that_loses_a_value_bit_is_an_overflow() {
    // 1 << 127 = 2^127 > i128::MAX: E2022 (önce -2^127, tanısız).
    let (v, c) = eval("const Q : uint<128> = 1 << 127", "Q");
    assert_eq!((v, c), (ConstValue::Error, vec!["E2022".to_string()]));
    // 3 << 126: üst bit dışarı kayar.
    let (v, c) = eval("const Q : uint<128> = 3 << 126", "Q");
    assert_eq!((v, c), (ConstValue::Error, vec!["E2022".to_string()]));
    // 2^64 << 64 = 2^128.
    let (v, c) = eval("const H : uint<65> = 1 << 64\nconst Q : u32 = H << 64", "Q");
    assert_eq!((v, c), (ConstValue::Error, vec!["E2022".to_string()]));
}

#[test]
fn a_shift_by_128_or_more_keeps_its_e2024() {
    // ≥ 128 miktarın tanısı değişmez (#542'nin işi).
    let (v, c) = eval("const Q : u32 = 1 << 128", "Q");
    assert_eq!((v, c), (ConstValue::Error, vec!["E2024".to_string()]));
}

// ═══ Denetimler kesilmiş değeri görür ══════════════════════════════════

const XY: &str = "    in  x : u8\n    out y : u8";

fn module(ports: &str, body: &str) -> String {
    format!("module M {{\n{ports}\n{body}\n}}\n")
}

#[test]
fn w2013_sees_the_cut_shift_amount() {
    // 9 as u3 = 1 < 8: yalnız literal kesmesinin W2010'u (önce W2013 de).
    assert_eq!(codes(&module(XY, "    y = x << (9 as u3)")), ["W2010"]);
    // Kesilmiş değer yine genişliği aşıyorsa W2013 kalır: 12 as u4 = 12.
    let (c, text) = analysis(&module(XY, "    y = x << (12 as u4)"));
    assert_eq!(c, ["W2013"]);
    assert!(text.contains("shift amount 12 exceeds"), "{text}");
    // -1 as u8 = 255 ≥ 8: sonuç hep 0, W2013 (önce -1 okunuyor, tanı yoktu).
    let src = "const K : i8 = -1\n".to_string() + &module(XY, "    y = x >> (K as u8)");
    let (c, text) = analysis(&src);
    assert_eq!(c, ["W2013"]);
    assert!(text.contains("shift amount 255 exceeds"), "{text}");
    // Sabit adının değeri de kesilmiş: K = 9 as u3 = 1.
    let src = "const K : u8 = 9 as u3\n".to_string() + &module(XY, "    y = x << K");
    assert_eq!(codes(&src), ["W2010"]);
}

#[test]
fn e2006_sees_the_cut_index() {
    // K = 5 as u2 = 1 < 4: indeks geçerli (önce "index 5").
    let src = "const K : u32 = 5 as u2\n".to_string()
        + &module("    in  x : [u8; 4]\n    out y : u8", "    y = x[K]");
    assert_eq!(codes(&src), ["W2010"]);
    // K as u3 = 7 < 8 (önce "index -1").
    let src = "const K : i8 = -1\n".to_string()
        + &module("    in  x : u8\n    out y : bool", "    y = x[K as u3]");
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
    // K as u4 = 15 ≥ 8: E2006 kesilmiş değerle.
    let src = "const K : i8 = -1\n".to_string()
        + &module("    in  x : u8\n    out y : bool", "    y = x[K as u4]");
    let (c, text) = analysis(&src);
    assert_eq!(c, ["E2006"]);
    assert!(text.contains("index 15 out of bounds"), "{text}");
}

#[test]
fn e2006_sees_bit_not_in_the_operand_width() {
    // ~K = 250 < 300: geçerli (önce "index -6").
    let src = "const K : u8 = 5\n".to_string()
        + &module("    in  x : bits<300>\n    out y : bool", "    y = x[~K]");
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
    // ~K = 250 ≥ 200: E2006 doğru değerle.
    let src = "const K : u8 = 5\n".to_string()
        + &module("    in  x : bits<200>\n    out y : bool", "    y = x[~K]");
    let (c, text) = analysis(&src);
    assert_eq!(c, ["E2006"]);
    assert!(text.contains("index 250 out of bounds"), "{text}");
    // Kaydırma miktarı: 250 < 300, tanı yok.
    let src = "const K : u8 = 5\n".to_string()
        + &module(
            "    in  x : bits<300>\n    out y : bits<300>",
            "    y = x >> ~K",
        );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn bit_not_of_a_compound_operand_is_in_the_width_the_type_checker_gives() {
    // `K + 1` (K : u8 = 5) esnektir; doğal genişliği 9 bit, üretici de
    // işleneni öyle yazar (`~(9'd5 + 9'd1)`). ~6 dokuz bitte 511 - 6 =
    // 505 ≥ 8: E2006 (ADR-0167 Karar 3). Tip denetimi işlenenin tipini
    // bildirmeden değer verilmiyor, `bits<8>`'in sınır dışı indeksi
    // tanısız geçiyordu (main'de "index -7").
    let k = "const K : u8 = 5\n";
    let src = k.to_string()
        + &module(
            "    in  x : bits<8>\n    out y : bool",
            "    y = x[~(K + 1)]",
        );
    let (c, text) = analysis(&src);
    assert_eq!(c, ["E2006"]);
    assert!(text.contains("index 505 out of bounds"), "{text}");
    // 505 < 600: geçerli indeks, tanı yok.
    let src = k.to_string()
        + &module(
            "    in  x : bits<600>\n    out y : bool",
            "    y = x[~(K + 1)]",
        );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
    // Kaydırma miktarı: 505 ≥ 8, sonuç hep 0: W2013 (main'de E2024 "-7").
    let src = k.to_string() + &module(XY, "    y = x >> ~(K + 1)");
    let (c, text) = analysis(&src);
    assert_eq!(c, ["W2013"]);
    assert!(text.contains("shift amount 505 exceeds"), "{text}");
}

#[test]
fn bit_not_in_a_constant_is_checked_in_its_operand_type_width() {
    // Üst düzey `const` tip denetiminden önce değerlendirilir; `K + 1`'in
    // tipi o an bilinmez, `~(K + 1)` değer almaz. Tip denetimi işleneni
    // tipleyince (9 bit) değer 511 - 6 = 505 olur: denetim önceki "değer
    // yok" sonucunu değil bunu görmeli.
    let k = "const K : u8 = 5\nconst M : u8 = 255\n";
    let (c, text) = analysis(&format!("{k}const N : bool = M[~(K + 1)]\n"));
    assert_eq!(c, ["E2006"]);
    assert!(text.contains("index 505 out of bounds"), "{text}");
    // Kaydırma miktarı 505 ≥ 8: sonuç hep 0, W2013.
    let (c, text) = analysis(&format!("{k}const N : u8 = M >> ~(K + 1)\n"));
    assert_eq!(c, ["W2013"]);
    assert!(text.contains("shift amount 505 exceeds"), "{text}");
}

#[test]
fn e2024_sees_the_cut_amount_in_a_constant() {
    // 257 as u8 = 1: 1 << 1 = 2, tanı yok (önce 257 ≥ 128, E2024).
    assert_eq!(int("const C : u8 = 1 << (257 as u8)", "C"), 2);
    // 255 as i8 = -1: negatif miktar, E2024 "-1" (önce 255 ≥ 128).
    let (v, c) = eval("const C : u8 = 1 << (255 as i8)", "C");
    assert_eq!((v, c), (ConstValue::Error, vec!["E2024".to_string()]));
    // Tam analizde miktarın tipi `i8`'dir: işaretli tipli miktar E2003
    // alır, sabit değerlendirmenin E2024'ü ikinci tanı olarak çıkmaz
    // (#542; ADR-0149 Karar 6'nın sırası). W2010 kesmeyi bildirir.
    let (c, text) = analysis("const C : u8 = 1 << (255 as i8)\n");
    assert_eq!(c, ["E2003", "W2010"], "{text}");
    assert!(
        text.contains("a shift amount must be unsigned, found 'i8'"),
        "{text}"
    );
    assert!(!text.contains("invalid shift amount"), "{text}");
}

#[test]
fn a_shift_amount_whose_value_loses_a_bit_is_e2022() {
    // `1 << 127` miktarda: E2022 (önce E2024 "-2^127").
    let (c, text) = analysis(&module(XY, "    y = x >> (1 << 127)"));
    assert_eq!(c, ["E2022"]);
    assert!(text.contains("does not fit in i128"), "{text}");
    assert!(
        !text.contains("-170141183460469231731687303715884105728"),
        "{text}"
    );
    let (c, _) = analysis(&module(XY, "    y = x << (3 << 126)"));
    assert_eq!(c, ["E2022"]);
}

#[test]
fn an_index_does_not_read_a_lost_bit_as_a_negative_index() {
    // `x[1 << 127]`: önce "index -2^127" E2006'sı. Değer i128'e
    // sığmaz; tip denetimi negatif bir indeks bildirmez.
    let src = module(
        "    in  x : bits<300>\n    out y : bool",
        "    y = x[1 << 127]",
    );
    let (_, text) = analysis(&src);
    assert!(
        !text.contains("-170141183460469231731687303715884105728"),
        "{text}"
    );
}
