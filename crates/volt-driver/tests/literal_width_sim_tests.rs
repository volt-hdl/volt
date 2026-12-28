//! Üreticinin literal ağacına ve bölmeye verdiği genişlik (#789, #792,
//! #798; ADR-0041, ADR-0197 Karar 2 ve 4) gerçek Verilator'da: değer ve
//! genişlik.
//!
//! Beklenen değerler elle hesaplandı (yorumlarda), derleyicinin çıktısından
//! alınmadı. Issue'ların en küçük biçimleri `tests/real_bugs`'tadır; burada
//! kolların, tipsiz `let`'in, işaretli bağlamın ve doğru kalan komşuların
//! biçimleri var.
//!
//! Verilator yoksa atlanır; `VOLT_REQUIRE_TOOLS=verilator` ile (CI'ın
//! araçlı işi) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::process::Command;

#[test]
fn a_literal_tree_and_a_quotient_have_the_width_of_their_place() {
    runs_in_verilator("litwidth", DESIGN);
}

/// `as`'ın işleneni kaba genişliğinde de doğal genişliğinde de aynı değeri
/// verir: üreticinin ikisi arasındaki seçimi SV metnini değiştirir, değeri
/// değil. `rough_width` mutantının (`.cargo/mutants.toml`) dayandığı
/// varsayım.
#[test]
fn a_cast_reads_the_exact_value_of_an_operand_and_of_a_constant_leaf() {
    runs_in_verilator("castwidth", CASTS);
}

/// 301 / 256 = 1, 301'in 9. bitini okur: bölme ağacın neresinde olursa
/// olsun ağaç hedefin 4 bitinde ya da a'nın 8 bitinde hesaplanmaz.
#[test]
fn a_division_anywhere_in_a_literal_tree_reads_its_whole_dividend() {
    runs_in_verilator("nested", NESTED);
}

/// `~` içeren literal ağacı 9 bitlik toplamın yanında kendi 9 bitinde
/// hesaplanır, hedefin 16 bitinde değil; her işlecin değeri ayrı.
/// Kaydırmalısı E2005 alır (volt-sv-emit, literal_arith_cast_emit_tests).
#[test]
fn an_inverted_literal_tree_keeps_its_own_width_under_every_operator() {
    runs_in_verilator("inverted", INVERTED);
}

/// `~1000 & 255` u8 bağlamda (255 - 1000) & 255 = 23'tür. Ağaç işlemin 9
/// bitinde değeriyle yazılır; sığmayan 745 ara değeri SV'ye çıkmaz
/// (Verilator: WIDTHTRUNC, "Value too large for 9 bit number").
#[test]
fn an_inverted_literal_tree_lints_clean_when_a_leaf_does_not_fit() {
    let Some(verilator) = tools::require(tools::Tool::Verilator) else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("volt-leaf-lint-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    std::fs::write(dir.join("case.volt"), LEAF_THAT_DOES_NOT_FIT).expect("yaz");
    let built = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(["build", "case.volt", "--target-dir", "out"])
        .output()
        .expect("volt build");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let lint = Command::new(&verilator)
        .args(["--lint-only", "-Wall", "--top-module", "Leaf", "Leaf.sv"])
        .current_dir(dir.join("out/rtl"))
        .output()
        .expect("verilator");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&lint.stdout),
        String::from_utf8_lossy(&lint.stderr)
    );
    eprintln!("--- verilator --lint-only -Wall (literal_width_sim_tests)\n{log}");
    let findings = log.lines().filter(|l| l.starts_with('%')).count();
    assert!(lint.status.success() && findings == 0, "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}

const LEAF_THAT_DOES_NOT_FIT: &str = "module Leaf {
    in  a : u8
    out y : u16
    y = (a + (~1000 & 255)) as u16
}
";

fn runs_in_verilator(tag: &str, design: &str) {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("volt-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    std::fs::write(dir.join("case.volt"), design).expect("yaz");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(["test", "case.volt", "--target-dir", "build"])
        .output()
        .expect("volt test");
    let text = format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // CI günlüğünde testin Verilator'da koştuğu görünsün.
    eprintln!("--- volt test (literal_width_sim_tests, {tag})\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("2 passed; 0 failed"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

const NESTED: &str = r#"module M {
    in  a : u8
    in  s : i8
    in  w : u12
    in  c : bool
    out left : u4
    out right : u4
    out inverted : u4
    out arm : u4
    out negated : u4
    out dividend : u4
    out divisor : u4
    out sum : u4
    left = (a + ((300 | 1) / 256 + 4)) as u4
    right = (a + (4 + (300 | 1) / 256)) as u4
    inverted = (a + ~((300 | 1) / 256)) as u4
    arm = (a + if c { (300 | 1) / 256 } else { 2 }) as u4
    negated = (s + (-(200 | 1)) / 100) as i4 as u4
    dividend = (((255 ^ 69999) % w) * w) as u4
    divisor = ((w % (255 ^ 70001)) * w) as u4
    sum = (((~5 + 70000) % w) * w) as u4
}

test "the trees alone" {
    let dut = M { };
    dut.a = 0;
    dut.s = 0;
    dut.w = 7;
    dut.c = true;
    step(1);
    // 255 ^ 69999 = 70032 = 7 * 10004 + 4; 4 * 7 = 28 = 16 + 12.
    assert_eq(dut.dividend, 12);
    // 7 < 255 ^ 70001 = 70030; 7 * 7 = 49 = 3 * 16 + 1.
    assert_eq(dut.divisor, 1);
    // ~5 u12'de 4090; 74090 = 7 * 10584 + 2; 2 * 7 = 14.
    assert_eq(dut.sum, 14);
    // -201 / 100, sıfıra doğru: -2 = 14 - 16.
    assert_eq(dut.negated, 14);
    assert_eq(dut.left, 5);
    assert_eq(dut.right, 5);
    // 255 - 1 = 254 = 15 * 16 + 14.
    assert_eq(dut.inverted, 14);
    assert_eq(dut.arm, 1);
}

test "beside the largest value" {
    let dut = M { };
    dut.a = 255;
    dut.s = 127;
    dut.w = 399;
    dut.c = false;
    step(1);
    // 70032 = 399 * 175 + 207; 207 * 399 = 82593 = 5162 * 16 + 1.
    assert_eq(dut.dividend, 1);
    // 399 < 70030; 399 * 399 = 159201 = 9950 * 16 + 1.
    assert_eq(dut.divisor, 1);
    // 74090 = 399 * 185 + 275; 275 * 399 = 109725 = 6857 * 16 + 13.
    assert_eq(dut.sum, 13);
    // 127 - 2 = 125 = 7 * 16 + 13.
    assert_eq(dut.negated, 13);
    // 260 = 16 * 16 + 4.
    assert_eq(dut.left, 4);
    assert_eq(dut.right, 4);
    // 255 + 254 = 509 = 31 * 16 + 13; 255 + 2 = 257.
    assert_eq(dut.inverted, 13);
    assert_eq(dut.arm, 1);
}
"#;

const INVERTED: &str = r#"module M {
    in  a : u8
    in  b : u8
    in  c : bool
    in  p : u64
    in  s_bits : u8
    in  v_bits : u16
    out s_or : u16
    out s_and : u16
    out s_xor : u16
    out s_edge : u16
    out s_sum : u16
    out top : bool
    out next : bool
    out and_ : u16
    out or_ : u16
    out xor_ : u16
    out minus : u16
    out masked : u16
    out cleared : u16
    out shifted : u8
    and_ = (a + b) | (~1 & 12)
    or_ = (a + b) & (~3 | 1)
    xor_ = (a + b) | (~1 ^ 3)
    minus = (a + b) | (~1 - 9)
    masked = a | (~300 & 255)
    cleared = (a & ~300) + b
    // Miktarın genişliği b'nin değil, koşullu ifadenin kendi 9 bitidir.
    shifted = b >> (if c { a + b } else { ~254 })
    // İşaretli bağlamda ~x her genişlikte -1 - x'tir: ~200 = -201.
    let s = s_bits as i8
    let v16 = v_bits as i16
    let i_or : i16 = s | ~200
    let i_and : i16 = s & ~200
    let i_xor : i16 = s ^ ~200
    let i_edge : i16 = s | ~128
    let i_sum : i16 = (s | ~200) + v16
    s_or = i_or as u16
    s_and = i_and as u16
    s_xor = i_xor as u16
    s_edge = i_edge as u16
    s_sum = i_sum as u16
    // p * p 128 bit, iki çarpımın toplamı 129, v 130 bittir.
    let v = (p * p + p * p) + ~1
    top = v[129]
    next = v[128]
}

test "the trees alone" {
    let dut = M { };
    dut.a = 0;
    dut.b = 0;
    dut.c = true;
    dut.p = 0;
    dut.s_bits = 0;
    dut.v_bits = 0;
    step(1);
    // -201 = 65335 - 65536.
    assert_eq(dut.s_or, 65335);
    assert_eq(dut.s_and, 0);
    assert_eq(dut.s_xor, 65335);
    // -129 = 65407 - 65536.
    assert_eq(dut.s_edge, 65407);
    assert_eq(dut.s_sum, 65335);
    // ~1 = 2^129 - 2.
    assert_eq(dut.top, false);
    assert_eq(dut.next, true);
    // ~1 = 511 - 1 = 510 = 0b1_1111_1110; & 12 = 12.
    assert_eq(dut.and_, 12);
    assert_eq(dut.or_, 0);
    // 510 ^ 3 = 509.
    assert_eq(dut.xor_, 509);
    assert_eq(dut.minus, 501);
    // 255 - 300 = -45, alt 8 biti 211.
    assert_eq(dut.masked, 211);
    assert_eq(dut.cleared, 0);
}

test "beside the largest sum" {
    let dut = M { };
    dut.a = 255;
    dut.b = 255;
    dut.c = false;
    // -128 ve -300.
    dut.s_bits = 128;
    dut.v_bits = 65236;
    step(1);
    // -201 = 0xFF37, -128 = 0xFF80: | 0xFFB7, & 0xFF00, ^ 0x00B7.
    assert_eq(dut.s_or, 65463);
    assert_eq(dut.s_and, 65280);
    assert_eq(dut.s_xor, 183);
    // -129 = 0xFF7F; | 0xFF80 = 0xFFFF.
    assert_eq(dut.s_edge, 65535);
    // -73 - 300 = -373 = 65163 - 65536.
    assert_eq(dut.s_sum, 65163);
    // ~3 = 508; 508 | 1 = 509; 510 & 509 = 508.
    assert_eq(dut.or_, 508);
    // 510 | 509.
    assert_eq(dut.xor_, 511);
    assert_eq(dut.masked, 255);
    // 211 + 255.
    assert_eq(dut.cleared, 466);
    // ~254 = 511 - 254 = 257: 8 bitin hepsi kayar. 8 bitte 1 olurdu (127).
    assert_eq(dut.shifted, 0);
}
"#;

const CASTS: &str = r#"const KU : u8 = 9
struct S {
    x : u8,
    d : u8
}
const Q : S = S { x: 1 << 3, d: (KU + 200) / 3 }

module M {
    in  a : u8
    in  b : u8
    in  w : u16
    in  p : u8
    in  q : u8
    out sum_low : u7
    out sum_all : u9
    out product : u9
    out difference : u4
    out quotient : u9
    out leaf_sum : u9
    out leaf_product : u4
    out leaf_or : u16
    out leaf_quotient : u4
    out pushed : u32
    let s = p as i8
    let r = q as i8
    let narrowed : i4 = (s - r) as i4
    sum_low = (a + b) as u7
    sum_all = (a + b) as u9
    product = (a * b) as u9
    difference = narrowed as u4
    quotient = ((a + b) / 3) as u9
    leaf_sum = (Q.x + a) as u9
    leaf_product = (Q.x * a) as u4
    leaf_or = (Q.x | a) as u16
    leaf_quotient = (a / Q.d) as u4
    pushed = a + w
}

test "the largest operands" {
    let dut = M { };
    dut.a = 255;
    dut.b = 200;
    dut.w = 65535;
    dut.p = 128;
    dut.q = 127;
    step(1);
    // 455 = 3 * 128 + 71.
    assert_eq(dut.sum_low, 71);
    assert_eq(dut.sum_all, 455);
    // 51000 = 99 * 512 + 312.
    assert_eq(dut.product, 312);
    // -128 - 127 = -255 = -16 * 16 + 1.
    assert_eq(dut.difference, 1);
    // 455 / 3 = 151.
    assert_eq(dut.quotient, 151);
    // Q.x = 8: 8 + 255; 2040 = 127 * 16 + 8; 8 | 255.
    assert_eq(dut.leaf_sum, 263);
    assert_eq(dut.leaf_product, 8);
    assert_eq(dut.leaf_or, 255);
    // Q.d = 209 / 3 = 69; 255 / 69 = 3.
    assert_eq(dut.leaf_quotient, 3);
    assert_eq(dut.pushed, 65790);
}

test "the leaf is chosen" {
    let dut = M { };
    dut.a = 3;
    dut.b = 2;
    dut.w = 1;
    dut.p = 1;
    dut.q = 3;
    step(1);
    assert_eq(dut.sum_low, 5);
    assert_eq(dut.product, 6);
    // 1 - 3 = -2, 4 bitte 14.
    assert_eq(dut.difference, 14);
    assert_eq(dut.quotient, 1);
    // 8 + 3; 24 = 16 + 8; 8 | 3; 3 / 69.
    assert_eq(dut.leaf_sum, 11);
    assert_eq(dut.leaf_product, 8);
    assert_eq(dut.leaf_or, 11);
    assert_eq(dut.leaf_quotient, 0);
    assert_eq(dut.pushed, 4);
}
"#;

const DESIGN: &str = r#"fn same(p : u16) -> u16 {
    p
}

module M {
    in  a : u8
    in  b : u8
    in  r : u8
    in  c : bool
    in  k : u2
    out flex : u16
    out arms_below : u16
    out arms_above : u16
    out mixed : u16
    out signed_sum : u16
    out signed_or : u16
    out inner : u16
    out chosen : u16
    out matched : u16
    out argument : u16
    out typed : u9
    out held : u16
    out compared : bool
    out minus_arms : u16
    out remainder : u4
    out in_an_arm : u4
    out under_not : u7
    out under_or : u7
    out literal_quotient : u4
    out one_more : u4
    in  wide : u62
    out outside : bits<61>
    out nibble : u4
    out wide_or : u16
    let s = r as i8
    let sum : i16 = s + ~1
    let ored : i16 = s | ~1
    let chosen_let = if c { a + ~1 } else { a + 3 }
    let matched_let = match k { 0 => a + ~1, _ => a + 3 }
    let argument_let = same(a + ~1)
    let typed_let : u9 = a + ~1
    flex = (a + b) | ~1
    arms_below = a | ~(if c { 1 } else { 3 })
    arms_above = a ^ if c { ~1 } else { 3 }
    mixed = (a + if c { ~1 } else { b }) as u16
    signed_sum = sum as u16
    signed_or = ored as u16
    comb {
        let v = a + ~1
        inner = v
    }
    chosen = chosen_let
    matched = matched_let
    argument = argument_let
    typed = typed_let
    held = (a - ~200) as u16
    compared = a + ~1 < b + b
    minus_arms = a - match k { 0 => 1 | 2, _ => 7 }
    remainder = ((a + b) % 300) as u4
    in_an_arm = (if c { (a + b) / 3 } else { a + b }) as u4
    under_not = ~((a + b) / 3) as u7
    under_or = (((a + b) / 3) | 1) as u7
    literal_quotient = (a + ((600 | 1) % 256)) as u4
    // Başlangıç en çok 3: ilk seçim hep sınırın dışında, değeri tanımsız;
    // Verilator onu uyarısız derlemeli.
    outside = wide[k & (7 & 3) -: 61]
    nibble = wide[k | (2 ^ 1) -: 4] as u4
    one_more = (a + (300 | 1) / 256) as u4
    wide_or = a | (300 | 1)
}

test "a = 0, b = 128, r = 1, the literal arms" {
    let dut = M { };
    dut.a = 0;
    dut.b = 128;
    dut.r = 1;
    dut.c = true;
    dut.k = 0;
    dut.wide = 165;
    step(1);
    // a + b u9'dur: ~1 = 511 - 1 = 510; 128 onun içinde.
    assert_eq(dut.flex, 510);
    // u8: 255 - 1.
    assert_eq(dut.arms_below, 254);
    assert_eq(dut.arms_above, 254);
    assert_eq(dut.mixed, 254);
    // İşaretli ~1 = -2: 1 - 2 = -1; 1 | -2 = -1; 65536 - 1.
    assert_eq(dut.signed_sum, 65535);
    assert_eq(dut.signed_or, 65535);
    // Tipsiz `let`: ~1, a'nın tipinde 254.
    assert_eq(dut.inner, 254);
    assert_eq(dut.chosen, 254);
    assert_eq(dut.matched, 254);
    // Yazılmış hedef: u16'da 65535 - 1, u9'da 511 - 1.
    assert_eq(dut.argument, 65534);
    assert_eq(dut.typed, 510);
    // ~200 (u8) = 55: 0 - 55 + 512.
    assert_eq(dut.held, 457);
    // 254 < 256.
    assert_eq(dut.compared, true);
    // 0 - 3 + 65536.
    assert_eq(dut.minus_arms, 65533);
    // 128 = 8 * 16.
    assert_eq(dut.remainder, 0);
    // 128 / 3 = 42 = 2 * 16 + 10.
    assert_eq(dut.in_an_arm, 10);
    // 42'nin alt 7 bitinin tersi: 127 - 42.
    assert_eq(dut.under_not, 85);
    // 601 % 256 = 89 = 5 * 16 + 9.
    assert_eq(dut.literal_quotient, 9);
    // 301 / 256 = 1; 0 | 301.
    assert_eq(dut.one_more, 1);
    // k | 3 = 3: alt 4 bit; 165 = 10 * 16 + 5.
    assert_eq(dut.nibble, 5);
    assert_eq(dut.wide_or, 301);
}

test "a = 255, b = 100, r = 128, the other arms" {
    let dut = M { };
    dut.a = 255;
    dut.b = 100;
    dut.r = 128;
    dut.c = false;
    dut.k = 1;
    dut.wide = 60;
    step(1);
    // 355 | 510 = 511.
    assert_eq(dut.flex, 511);
    // ~3 = 252; 255 | 252. 255 ^ 3 = 252. 255 + 100.
    assert_eq(dut.arms_below, 255);
    assert_eq(dut.arms_above, 252);
    assert_eq(dut.mixed, 355);
    // -128 - 2 = -130; -128 | -2 = -2; 65536 eklenir.
    assert_eq(dut.signed_sum, 65406);
    assert_eq(dut.signed_or, 65534);
    // 255 + 254; 255 + 3.
    assert_eq(dut.inner, 509);
    assert_eq(dut.chosen, 258);
    assert_eq(dut.matched, 258);
    // 255 + 65534 - 65536; 255 + 510 - 512.
    assert_eq(dut.argument, 253);
    assert_eq(dut.typed, 253);
    assert_eq(dut.held, 200);
    // 509 < 200 değil.
    assert_eq(dut.compared, false);
    assert_eq(dut.minus_arms, 248);
    // 355 % 300 = 55 = 3 * 16 + 7.
    assert_eq(dut.remainder, 7);
    // 355 = 22 * 16 + 3.
    assert_eq(dut.in_an_arm, 3);
    // 355 / 3 = 118: 127 - 118.
    assert_eq(dut.under_not, 9);
    // 118 | 1; taşma biti düşseydi 99 / 3 = 33.
    assert_eq(dut.under_or, 119);
    // 255 + 89 = 344 = 21 * 16 + 8.
    assert_eq(dut.literal_quotient, 8);
    // 256'nın alt 4 biti; 255 | 301 = 511.
    assert_eq(dut.one_more, 0);
    // 60 = 3 * 16 + 12.
    assert_eq(dut.nibble, 12);
    assert_eq(dut.wide_or, 511);
}
"#;
