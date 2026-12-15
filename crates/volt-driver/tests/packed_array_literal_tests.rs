//! An array literal written to a packed array puts element `i` of the
//! literal in element `i` of the array (#135; ADR-0179), through the `volt`
//! binary in Verilator.
//!
//! An array port, an array `wire` and the array field of a struct are
//! packed vectors with element 0 in the low bits (ADR-0056, ADR-0077).
//! Their literals were emitted as assignment patterns: one-bit elements
//! came out in the reverse order with no diagnostic, wider ones did not
//! compile in Verilator.
//!
//! The design is `tests/ui/pass/1350_packed_array_literals.volt`. Every
//! expected value is computed by hand from the specification, next to its
//! test. Verilator is looked up through `tools::require` (skipped without
//! the tool, failing when `VOLT_REQUIRE_TOOLS` requires it, ADR-0079,
//! ADR-0107).

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use tools::Tool;

const FIXTURE: &str = "tests/ui/pass/1350_packed_array_literals.volt";

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

/// `top.volt` is the fixture, `top_test.volt` holds `tests`; every one of
/// the `count` tests runs and passes.
fn passes(tag: &str, tests: &str, count: usize) {
    let dir = std::env::temp_dir().join(format!("volt-packed-lit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temporary directory");
    std::fs::copy(repo(FIXTURE), dir.join("top.volt")).expect("copied");
    std::fs::write(dir.join("top_test.volt"), tests).expect("written");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env_remove("VOLT_MANIFEST_DIR")
        .current_dir(&dir)
        .args(["test", "top_test.volt"])
        .output()
        .expect("volt test runs");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(0), "{log}");
    assert!(log.contains(&format!("{count} passed; 0 failed")), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// By hand. a = 0xA5 = 1010_0101, b = 0x3C, s = 0xA (-6 as an i4). A whole
/// array port reads as its vector: element 0 is the low bits.
/// - x = 1, y = 0: `[x, y, !x, false]` = 1, 0, 0, 0 reads 0001 = 1 (the
///   reverse order would read 8); `[x; 4]` reads 1111 = 15;
/// - `[a, a << 4, ~a]` in u12 elements: 0x0A5; `a << 4` is a u8, 0x50;
///   `~a` is a u8, 0x5A. The vector is 0x05A_050_0A5;
/// - `[s, 100]` in i8 elements: -6 = 0xFA, 100 = 0x64: 0x64FA;
/// - `[1, 0, -1]` in Trit elements, two bits each, -1 = 11: 11_00_01 = 49;
/// - `[a, b, 7]` in u8 elements: 0x073CA5;
/// - the conditionals: x = 1 takes `[a, b]` = 0x3CA5; sel = 0 takes
///   `[a, b]`; y = 0 takes `[b; 2]` = 0x3C3C; the child's `ys` takes
///   `[x, y]` = 1, 0 and the packet's body `[b; 2]` in u12 elements,
///   0x03C03C.
///
/// With x = 0, y = 1: `[0, 1, 1, 0]` reads 0110 = 6; the conditionals take
/// the other arms (the body `[a << 4, b]` is 0x03C_050); sel = 1 takes
/// `[b; 2]`, sel = 2 the `_` arm `[b, a]` =
/// 0xA53C.
const LITS: &str = "test \"x high\" {
    let dut = PackedLits { };
    dut.a = 0xA5;
    dut.b = 0x3C;
    dut.s = 0xA;
    dut.x = true;
    dut.y = false;
    dut.sel = 0;
    step(1);
    assert_eq(dut.bools, 1);
    assert_eq(dut.all, 15);
    assert_eq(dut.words, 0x05A0500A5);
    assert_eq(dut.same, 0x050050);
    assert_eq(dut.neg, 0x64FA);
    assert_eq(dut.trits, 49);
    assert_eq(dut.bytes, 0x073CA5);
    assert_eq(dut.one, 0xA5);
    assert_eq(dut.pick, 0x3CA5);
    assert_eq(dut.cases, 0x3CA5);
    assert_eq(dut.inner, 0x3C3C);
    assert_eq(dut.x0, 0x0A5);
    assert_eq(dut.x1, 0x050);
    assert_eq(dut.x2, 0x05A);
    assert_eq(dut.y0, 1);
    assert_eq(dut.y1, 0);
    assert_eq(dut.tag, 9);
    assert_eq(dut.body, 0x03C03C);
}
test \"y high\" {
    let dut = PackedLits { };
    dut.a = 0xA5;
    dut.b = 0x3C;
    dut.s = 0xA;
    dut.x = false;
    dut.y = true;
    dut.sel = 1;
    step(1);
    assert_eq(dut.bools, 6);
    assert_eq(dut.all, 0);
    assert_eq(dut.pick, 0xA53C);
    assert_eq(dut.cases, 0x3C3C);
    assert_eq(dut.inner, 0x3CA5);
    assert_eq(dut.y0, 1);
    assert_eq(dut.y1, 1);
    assert_eq(dut.tag, 9);
    assert_eq(dut.body, 0x03C050);
    dut.sel = 2;
    step(1);
    assert_eq(dut.cases, 0xA53C);
}
";

#[test]
fn ui_pass_1350_a_literal_keeps_the_element_order_at_every_packed_target() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    passes("lits", LITS, 2);
}

/// By hand. FLIP is true: the reset value of `held.flags` is `[true, false,
/// false]`, element 0 set: 001 = 1. `live.flags` takes `[x, false, !x]` at
/// each edge: 1 with x high, 100 = 4 with x low. With `en` high `held.flags`
/// is cleared.
const REGS: &str = "test \"reset value and write\" {
    let dut = PackedLitRegs { };
    dut.en = false;
    dut.x = true;
    step(2);
    assert_eq(dut.rst_flags, 1);
    assert_eq(dut.wr_flags, 1);
    dut.en = true;
    dut.x = false;
    step(2);
    assert_eq(dut.rst_flags, 0);
    assert_eq(dut.wr_flags, 4);
}
";

#[test]
fn ui_pass_1350_the_packed_field_of_a_struct_register_keeps_the_element_order() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    passes("regs", REGS, 1);
}
