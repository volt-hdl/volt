//! W2016'nın büyüyen toplam kapsamı (ADR-0200, #824): `+ - *`'nın sonucu
//! v0.2.0'da bugünkünden geniş olacaksa ve fark görülebiliyorsa uyarı,
//! zincirin en içteki kaybında bir kez.
//!
//! Beklenenler ADR-0200 Karar 2 ve 3'ten elle yazıldı. `a, b, c, d : u8`,
//! `e, f, g : i8`, `t : Trit`: `a + b` u8..u9; `c` ile ortak üst uç 8,
//! `a + b + c` yine u8..u9 (9 bit). v0.2.0'da u8..u10.

use volt_diagnostics::Diagnostic;
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

const PORTS: &str = "    in  a : u8\n    in  b : u8\n    in  c : u8\n    in  d : u8\n    in  e : i8\n    in  f : i8\n    in  g : i8\n    in  t : Trit\n    in  w : u9\n    in  k : bool\n";

fn module(out: &str, body: &str) -> String {
    format!("const K : u8 = 3\nconst KS : i8 = 3\n\nmodule M {{\n{PORTS}    out y : {out}\n    {body}\n}}\n")
}

/// `src`'nin tanıları; hatasız olmalı.
fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "{src}\n{:?}",
        parsed.error_codes()
    );
    let result = analyze(&parsed.ast);
    assert!(!result.has_errors(), "{src}\n{:?}", result.error_codes());
    result.diagnostics
}

/// W2016 alan ifadelerin metni, yazıldıkları sırayla.
fn sums(src: &str) -> Vec<String> {
    let mut found: Vec<_> = diagnostics(src)
        .iter()
        .filter(|d| d.code.as_str() == "W2016")
        .map(|d| d.primary_span().expect("konum").span)
        .collect();
    found.sort_by_key(|s| s.start);
    found
        .iter()
        .map(|s| src[s.start as usize..s.end as usize].to_string())
        .collect()
}

#[track_caller]
fn warns(out: &str, body: &str, at: &[&str]) {
    let src = module(out, body);
    assert_eq!(sums(&src), at, "{src}");
}

#[track_caller]
fn silent(out: &str, body: &str) {
    warns(out, body, &[]);
}

// ═══ Uyarı çıkar (Karar 2) ═══════════════════════════════════════════════

/// 255 * 4 = 1020 9 bite sığmaz: içteki toplam 765'i 253 yapar.
#[test]
fn a_sum_of_four_warns_at_the_sum_that_loses_the_carry() {
    warns("u16", "y = a + b + c + d", &["a + b + c"]);
    warns("u16", "y = a + (b + (c + d))", &["b + (c + d)"]);
}

#[test]
fn a_reader_of_every_bit_makes_a_growing_sum_warn() {
    warns("u8", "y = (a + b + c + d) >> 2", &["a + b + c"]);
    // Bölme 9 bitte: işlenen kesilmez (W2015 yok), sonucu dardır.
    warns("u9", "y = (a + b + c) / 3", &["a + b + c"]);
    // Bölme 8 bitte: işleneni W2015 gösterir, içindeki toplam susar.
    silent("u8", "y = (a + b + c + d) / 3");
    warns("u16", "let v = a + b + c\n    y = v as u16", &["a + b + c"]);
    warns("u16", "y = (a + b + c) as u16", &["a + b + c"]);
    warns("bool", "y = a + b + c > 500", &["a + b + c"]);
    warns("u8", "y = a >> (b + c + d)", &["b + c + d"]);
}

/// `a * b` u8..u16, `* c` 8'de buluşur: 16 bit; v0.2.0'da 32.
#[test]
fn a_growing_product_warns() {
    warns("u24", "y = (a * b * c) as u24", &["a * b * c"]);
    warns("u32", "y = a * b * c * d", &["a * b * c"]);
}

#[test]
fn a_signed_sum_warns() {
    warns("i16", "y = e + e + e + e", &["e + e + e"]);
    warns("i16", "y = (e - f - g) as i16", &["e - f - g"]);
}

/// `(a * b) + c` işleneni 9 bite keser (eski kapsam); üstündeki `+ d` o
/// kaybın sonucudur, ikinci uyarı almaz.
#[test]
fn a_mixed_chain_warns_once_at_the_cut_operand() {
    warns("u32", "y = (a * b) + c + d", &["a * b"]);
}

#[test]
fn a_sum_around_a_trit_product_warns() {
    warns("i16", "y = (t * e) + f + g + e", &["(t * e) + f + g"]);
    warns("i16", "y = (t * (e + f + g)) as i16", &["e + f + g"]);
}

#[test]
fn a_sum_in_an_arm_warns() {
    warns(
        "u16",
        "y = if k { a + b + c + d } else { a }",
        &["a + b + c"],
    );
    warns(
        "u16",
        "y = match a { 0 => a + b + c + d, _ => a }",
        &["a + b + c"],
    );
    warns(
        "u16",
        "let v = if k { a + b + c } else { w }\n    y = v as u16",
        &["a + b + c"],
    );
}

/// v0.2.0'da E2031, E2009 ve E2001 olacak biçimler: değer 9 bite sığsa da
/// uyarı çıkar (`3 + 3 + 3`).
#[test]
fn a_form_that_v0_2_0_rejects_warns() {
    warns("bool", "y = a + b + c == w", &["a + b + c"]);
    warns("bool", "y = (a & 1) + K + K == w", &["(a & 1) + K + K"]);
    warns("bits<9>", "y = (a + b + c) as bits<9>", &["a + b + c"]);
    warns("i10", "y = -(e + f + g)", &["e + f + g"]);
}

/// `-x`'in tipi esnemez: v0.2.0'daki genişliği hedefe sığmazsa E2001 olur.
/// `>> k` değerin `k` bit yukarısını okutur, hedefi genişletmez. Değer
/// sabittir ve sığar; değişen kabuldür (W2016, W2019, W2018).
#[test]
fn a_shifted_negation_must_fit_its_target() {
    let sum = "(-((KS + KS) + KS))";
    warns("i10", &format!("y = {sum} >> 2"), &["(KS + KS) + KS"]);
    warns(
        "i10",
        &format!("y = ({sum} >> 1) >> 1"),
        &["(KS + KS) + KS"],
    );
    warns("i10", &format!("y = {sum} >> (a & 3)"), &["(KS + KS) + KS"]);
    silent("i11", &format!("y = {sum} >> 2"));
    silent("i11", &format!("y = {sum} >> (a & 3)"));
    silent("i10", &format!("y = ({sum} >> 2) as i10"));
    silent("i10", &format!("y = {sum} as i10"));
    // Hedefe değil `i10` bir işlenene yazılıyor: v0.2.0'da `i11` ile buluşmaz.
    warns(
        "i12",
        &format!("y = {sum} & (-(e as i9))"),
        &["(KS + KS) + KS"],
    );
    let codes = |out, body: &str| -> Vec<String> {
        diagnostics(&module(out, body))
            .iter()
            .map(|d| d.code.as_str().to_string())
            .filter(|code| code != "W1001")
            .collect()
    };
    for (body, code) in [
        ("y = (-((KS * KS) | KS)) >> 2", "W2019"),
        ("y = (-(if k { KS * KS } else { KS })) >> 2", "W2018"),
    ] {
        assert_eq!(codes("i16", body), [code], "{body}");
        assert!(codes("i17", body).is_empty(), "{body}");
    }
}

/// `~` işlenenini onun genişliğinde okur: `-v` hedefe değil, oraya sığmalı.
/// -255..255 9 bite sığar, `-v` bugün `i10`'dur ve `i10` ile buluşur;
/// v0.2.0'da toplam 10 bit, `-v` `i11`: kesişmeyen iki tip, E2001 (ADR-0199).
/// Geniş hedef bunu değiştirmez.
#[test]
fn a_negation_under_an_inversion_must_fit_its_own_width() {
    for op in ["^", "&", "|"] {
        warns(
            "i32",
            &format!("y = (g as i10) {op} (~(-(e + 1 + f)))"),
            &["e + 1 + f"],
        );
    }
    let errors = |width: &str| {
        let body = format!("let v : {width} = e + 1 + f\n    y = (g as i10) ^ (~(-v))");
        let parsed = parse(FileId(0), &module("i32", &body));
        let mut codes = analyze(&parsed.ast).error_codes();
        codes.retain(|c| c.starts_with('E'));
        codes
    };
    assert!(errors("i9").is_empty(), "{:?}", errors("i9"));
    assert_eq!(errors("i10"), ["E2001"]);
}

// ═══ Uyarı çıkmaz (Karar 2) ══════════════════════════════════════════════

#[test]
fn a_sum_computed_at_its_target_is_silent() {
    silent("u16", "y = a + b + c");
    silent("u16", "y = (a + b) + (c + d)");
    silent("u32", "y = (a * b) * (c * d)");
}

#[test]
fn a_reader_of_the_low_bits_is_silent() {
    silent("u8", "y = a + b + c + d");
    silent("u8", "y = (a + b + c + d) as u8");
    silent("u9", "y = a + b + c");
    silent("u8", "y = (a + b + c + d) & 15");
}

#[test]
fn an_accumulator_is_silent() {
    let src = "module M {\n    in  clk : clock\n    in  a   : u8\n    in  b   : u8\n    out y   : u16\n    reg acc : u16 = 0\n    on clk {\n        acc <= acc + a * b\n    }\n    y = acc\n}\n";
    assert_eq!(sums(src), [""; 0], "{src}");
}

/// Değeri bugünkü genişliğe sığan toplam: `K` 3'tür.
#[test]
fn a_sum_whose_value_fits_is_silent() {
    silent("u16", "y = (K + K + K) as u16");
    silent("bool", "y = K + K + K > 5");
}

/// Literal öteki yanın tipine uyar: `a + b` 9 bittir, `+ 1` onu 10 yapar;
/// v0.2.0'da da öyle.
#[test]
fn a_literal_operand_does_not_grow() {
    silent("u16", "let v = a + b + 1\n    y = v as u16");
    silent("bool", "y = a + b + 1 > 500");
}

/// `~` taşıyan sabit katlanmaz, 9 bitinde kalır: a + 505 + 3 = 763.
#[test]
fn an_inverted_constant_keeps_its_width() {
    warns("u16", "y = (a + (~(K + K))) + K", &["a + (~(K + K))"]);
}

/// Trit çarpımının tamsayı yanı 9 bittir, toplam da: 127 + 254 = 381.
#[test]
fn a_sum_beside_a_wide_trit_product_is_computed_at_its_own_type() {
    warns("i16", "y = (e + (t * (f + g))) + e", &["e + (t * (f + g))"]);
    silent("i16", "y = e + (t * (f + g))");
}

/// `as` ve `<<` böyle bir toplamın da yalnız alt bitlerini okuyabilir:
/// toplam 9 bittir, `as i8` 8'ini okur, `as i16` hepsini (#825).
#[test]
fn a_reader_of_the_low_bits_of_a_sum_beside_a_trit_product() {
    silent("i16", "y = (e + (t * (f * g))) as i8");
    silent("i16", "y = ((e + (t * (f + g))) as i8) + e");
    silent("i8", "y = (e + (t * (f + g))) << 1");
    silent("i16", "y = ((e + (t * (f + g))) >> 1) as i8");
    let sum = "e + (t * (f + g))";
    warns("i16", "y = (e + (t * (f + g))) as i16", &[sum]);
    warns("i16", "y = (e + (t * (f + g))) << 1", &[sum]);
    warns("i16", "y = ((e + (t * (f + g))) >> 2) as i8", &[sum]);
    warns("i16", "y = ((e + (t * (f + g))) / 3) as i8", &[sum]);
}

/// Çarpanı geniş bir Trit çarpımı olan çarpma bugün kendi genişliğinde
/// değil çarpanlarınınkinde (9 bit) yapılır: `as i16` 2 verir, v0.2.0'da
/// 32258 (e = f = g = 127, t = 1). 9 bitten çoğunu okuyan uyarı alır.
#[test]
fn a_multiplication_by_a_trit_product_keeps_the_width_of_its_factors() {
    let product = "e * (t * (f + g))";
    let warned = &[product];
    warns("i16", "y = (e * (t * (f + g))) as i16", warned);
    warns("i10", "y = (e * (t * (f + g))) as i10", warned);
    warns("i9", "y = ((e * (t * (f + g))) >> 1) ^ (f + g)", warned);
    silent("i16", "y = (e * (t * (f + g))) as i9");
    silent("i16", "y = ((t * (f + g)) * e) as i8");
    // İşlem 9 bittedir: yanındaki dar çarpım ya da `&` onu daraltmaz.
    silent("i16", "y = ((t * f) + (t * (f + g))) as i9");
    let mask = "(~g) & (t * (f + g))";
    silent(
        "i16",
        &format!("y = ((({mask}) + (e + (t * (f + g)))) + e) as i9"),
    );
}

/// Bir yanı kaydırma, `~` ya da `as` olan işlem Trit çarpımının yanında
/// bugün iki yanın ortak genişliğinde (8 bit) yapılır: `as i16` e = f = g =
/// 127, t = 1 için -2 verir, v0.2.0'da 254.
#[test]
fn an_isolated_operand_cuts_the_sum_to_the_common_width() {
    let sum = "e + ((t * (f + g)) >> 1)";
    warns("i16", "y = (e + ((t * (f + g)) >> 1)) as i16", &[sum]);
    warns("i16", "y = (e + ((t * (f + g)) >> 1)) as i9", &[sum]);
    silent("i16", "y = (e + ((t * (f + g)) >> 1)) as i8");
    let inverted = "e - (~(t * (f + g)))";
    warns("i16", "y = (e - (~(t * (f + g)))) as i9", &[inverted]);
    let product = "((f + g) as i8) * (t * (f + g))";
    warns(
        "i16",
        "y = (((f + g) as i8) * (t * (f + g))) as i9",
        &[product],
    );
}

/// Dizinin de değeri okunur: `y * (W + 1) + W` (W = 2) en çok 5'tir.
/// a + b + c (u8) 765'e çıkar, 9 bite sığmaz.
#[test]
fn an_index_warns_where_its_value_does_not_fit() {
    let grid = |index: &str| {
        format!(
            "const W : u32 = 2\nmodule M {{\n    in  m : [u4; 6]\n    in  a : u8\n    in  b : u8\n    in  c : u8\n    out y : [u4; 2]\n    for i in 0..2 {{\n        y[i] = m[{index}]\n    }}\n}}\n"
        )
    };
    assert_eq!(sums(&grid("i * (W + 1) + W")), Vec::<String>::new());
    assert_eq!(sums(&grid("a + b + c")), ["a + b + c"]);
}

// ═══ Zincirde tek uyarı (Karar 3) ════════════════════════════════════════

#[test]
fn a_chain_warns_once() {
    warns("u16", "y = a + b + c + d + a + b", &["a + b + c"]);
    warns("u16", "y = (a + b + c + d + a + b) >> 1", &["a + b + c"]);
}

/// Yan yana iki kayıp iki yerdir.
#[test]
fn two_sums_beside_each_other_warn_twice() {
    warns(
        "u16",
        "y = (a + b + c) + (b + c + d)",
        &["a + b + c", "b + c + d"],
    );
}

/// İçteki fark v0.2.0'da 10 bitte sarar: -1, 1023'tür, 200 ile toplamı 11
/// bit ister. Sarmayan aralık (-3..6, sonra 197..208) 9 bite sığardı ve
/// yardım 10 bit derdi.
#[test]
fn an_unsigned_difference_counts_with_its_wrap() {
    let body = "y = ((((a & 3) + (b & 3)) - (c & 3)) + (200 + (d / 128))) >> 2";
    let src = module("u16", body);
    assert_eq!(sums(&src), ["((a & 3) + (b & 3)) - (c & 3)"]);
    let found = diagnostics(&src);
    let help = found
        .iter()
        .find(|d| d.code.as_str() == "W2016")
        .and_then(|d| d.help.clone())
        .expect("yardım");
    assert!(help.contains("let v : u11 ="), "{help}");
}

/// Geniş Trit çarpımının yanındaki değer de aralığıyla okunur: `& 5` sonucu
/// 0..5'tir.
#[test]
fn a_mask_beside_a_wide_trit_product_is_silent() {
    silent("i9", "y = (((e * (t * (e * f))) ^ g) & 5) as i9");
}

/// Üst düzey `const`'ın değerini const-eval kesin hesaplar.
#[test]
fn a_constant_does_not_warn() {
    let src = "const A : u8 = 200\nconst W : bool = A + A + A > 500\n";
    assert_eq!(sums(src), Vec::<String>::new());
}

/// Bölgesi gezilmeyen toplam (geniş Trit çarpımı, dar işlenen, `as`):
/// içinde başka bir geçiş uyarısı varsa susar, iki tane de olsa.
#[test]
fn a_sum_that_no_walk_visits_is_silent_around_another_warning() {
    for (body, others) in [
        ("y = ((e | ((f + g) * (t * (f + g)))) * 5) as i16", 1),
        (
            "y = (((if k { e * (t * (e + f)) } else { t * (e + f) }) ^ (t * (g + f))) - g) as i16",
            2,
        ),
    ] {
        let src = module("i16", body);
        let found = diagnostics(&src);
        let count = |codes: &[&str]| {
            found
                .iter()
                .filter(|d| codes.contains(&d.code.as_str()))
                .count()
        };
        assert_eq!(count(&["W2018", "W2019"]), others, "{body}");
        assert_eq!(count(&["W2016"]), 0, "{body}");
    }
}
