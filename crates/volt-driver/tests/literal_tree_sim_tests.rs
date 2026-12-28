//! Literal ağacının kabul edilen biçimleri (#793, #794, ADR-0197 Karar 5
//! ve 6) gerçek Verilator'da: değer ve genişlik.
//!
//! Beklenen değerler elle hesaplandı (yorumlarda): ağacın kesin değeri
//! `i128`'de, işlemin sonucu hedefin genişliğinde. Derleyicinin çıktısından
//! alınmadı. Geniş hedefler (`w`, `r`, `f`) sonucun kesilmediğini, dar
//! hedefler kesilen bitin sonuca ulaşmadığını gösterir. Reddedilen
//! biçimler `volt-hir`'in `literal_tree_tests`'indedir.
//!
//! Verilator yoksa atlanır; `VOLT_REQUIRE_TOOLS=verilator` ile (CI'ın
//! araçlı işi) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::process::Command;

#[test]
fn accepted_literal_trees_keep_their_value_and_width() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("volt-littree-{}", std::process::id()));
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
    eprintln!("--- volt test (literal_tree_sim_tests)\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("2 passed; 0 failed"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

const DESIGN: &str = r#"module M {
    in  a : u8
    in  b : u8
    out n : u8
    out p : u8
    out m : u8
    out k : u8
    out o : u8
    out w : u16
    out r : u16
    out f : u16
    out x : u8
    out g : u8
    out z : u8
    out l : bool
    let v = (300 | 1) - a
    n = a & (300 | 1)
    p = a + (300 | 1)
    m = a - (300 | 1)
    k = a * (300 | 1)
    o = a | (300 | 1)
    w = a | (300 | 1)
    r = a | ((600 | 1) % 256)
    f = v as u16
    x = 300 ^ 256
    g = ~300 & 255
    z = ~0
    l = (300 | 1) - a < b + b
}

test "a = 2, b = 150" {
    let dut = M { };
    dut.a = 2;
    dut.b = 150;
    step(1);
    // 300 | 1 = 301 = 0b1_0010_1101; 2'nin biti onda yok.
    assert_eq(dut.n, 0);
    // 303 - 256.
    assert_eq(dut.p, 47);
    // 2 - 301 = -299; -299 + 512.
    assert_eq(dut.m, 213);
    // 602 - 512.
    assert_eq(dut.k, 90);
    // 303'ün alt 8 biti, 16 bitte 303.
    assert_eq(dut.o, 47);
    assert_eq(dut.w, 303);
    // 601 % 256 = 89; 89 | 2 = 91.
    assert_eq(dut.r, 91);
    // 301 - 2, 9 bit.
    assert_eq(dut.f, 299);
    // 300 ^ 256 = 44.
    assert_eq(dut.x, 44);
    // ~300 (u8): 255 - 300 = -45; alt 8 biti 211.
    assert_eq(dut.g, 211);
    assert_eq(dut.z, 255);
    // 299 < 300.
    assert_eq(dut.l, true);
}

test "a = 0 and a = 255, the ends of the difference" {
    let dut = M { };
    dut.a = 0;
    dut.b = 150;
    step(1);
    // 301 - 0; 301 < 300 değil.
    assert_eq(dut.f, 301);
    assert_eq(dut.l, false);
    dut.a = 255;
    dut.b = 23;
    step(1);
    // 301 - 255 = 46; 46 < 46 değil.
    assert_eq(dut.f, 46);
    assert_eq(dut.l, false);
    // 255 & 301 = 45; 255 + 301 = 556 - 512; 255 | 301 = 511.
    assert_eq(dut.n, 45);
    assert_eq(dut.p, 44);
    assert_eq(dut.w, 511);
    // 255 * 301 = 76755 = 299 * 256 + 211.
    assert_eq(dut.k, 211);
    dut.b = 24;
    step(1);
    // 46 < 48.
    assert_eq(dut.l, true);
}
"#;
