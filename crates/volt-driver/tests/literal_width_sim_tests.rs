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
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("volt-litwidth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    std::fs::write(dir.join("case.volt"), DESIGN).expect("yaz");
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
    eprintln!("--- volt test (literal_width_sim_tests)\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("2 passed; 0 failed"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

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
    held = (a - ~300) as u16
    compared = a + ~1 < b + b
    minus_arms = a - match k { 0 => 1 | 2, _ => 7 }
    remainder = ((a + b) % 300) as u4
    in_an_arm = (if c { (a + b) / 3 } else { a + b }) as u4
    under_not = ~((a + b) / 3) as u7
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
    // ~300 (u8) = 255 - 300 = -45: 0 + 45.
    assert_eq(dut.held, 45);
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
    assert_eq(dut.held, 300);
    // 509 < 200 değil.
    assert_eq(dut.compared, false);
    assert_eq(dut.minus_arms, 248);
    // 355 % 300 = 55 = 3 * 16 + 7.
    assert_eq(dut.remainder, 7);
    // 355 = 22 * 16 + 3.
    assert_eq(dut.in_an_arm, 3);
    // 355 / 3 = 118: 127 - 118.
    assert_eq(dut.under_not, 9);
    // 255 + 89 = 344 = 21 * 16 + 8.
    assert_eq(dut.literal_quotient, 8);
    // 256'nın alt 4 biti; 255 | 301 = 511.
    assert_eq(dut.one_more, 0);
    // 60 = 3 * 16 + 12.
    assert_eq(dut.nibble, 12);
    assert_eq(dut.wide_or, 511);
}
"#;
