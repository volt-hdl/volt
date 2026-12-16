//! #627: `~` over a sum or product whose width grows, written in a context
//! narrower than its operand, is cut once, to the context's width.
//!
//! The emitter computes the operand of such a `~` in the context's width,
//! because the context takes the low bits. When one operand of the sum is a
//! narrowing size cast, the cut of #604 (an operation beside such a cast is
//! cut to its own width, for Yosys) was written at the operand's natural
//! width: `x & 11'(22'(~(11'((b | d) >> 6) * (y >> n))))`. The 22-bit cast
//! put the 11-bit `y` into a 22-bit context and Verilator stopped `volt
//! test` with WIDTHEXPAND (0.1.14 to 0.1.20). The value was right.
//!
//! The text of the SystemVerilog is not compared: one test lints it, the
//! other reads every output in Verilator. The expected values are computed
//! by hand from the specification, next to the test. Both look the tool up
//! through `tools::require` (ADR-0079, ADR-0107).

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tools::Tool;

const FIXTURE: &str = "tests/ui/pass/6271_bit_not_over_growing_sum.volt";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(FIXTURE)
}

/// A directory of its own with the fixture as `top.volt`.
fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-bit-not-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temporary directory");
    std::fs::copy(fixture(), dir.join("top.volt")).expect("copied");
    dir
}

fn volt(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .env_remove("VOLT_MANIFEST_DIR")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("volt runs")
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn every_form_lints_clean() {
    let Some(verilator) = tools::require(Tool::Verilator) else {
        return;
    };
    let dir = temp_dir("lint");
    let built = volt(&dir, &["build", "--target-dir", "out", "top.volt"]);
    assert!(built.status.success(), "{}", text(&built));
    let lint = Command::new(&verilator)
        .args(["--lint-only", "-Wall", "--top-module"])
        .args(["BitNotOverGrowingSum", "BitNotOverGrowingSum.sv"])
        .current_dir(dir.join("out/rtl"))
        .output()
        .expect("verilator runs");
    let log = text(&lint);
    eprintln!("--- verilator --lint-only -Wall (bit_not_context_width_tests)\n{log}");
    let findings = log.lines().filter(|l| l.starts_with('%')).count();
    assert!(lint.status.success() && findings == 0, "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// By hand. An N-bit context takes the low N bits of `~`.
///
/// "all ones", c = true:
/// - `keep`, a = 2^21 - 1, s = 5: a * s = 2^21 - 5 (mod 2^21); a % 3 = 1
///   (2^21 = 2 mod 3); the sum is 2^21 - 4, its inverse in 21 bits is 3.
/// - `plain`: a % 1 = 0; ~5 in 21 bits is 2^21 - 6 = 2097146.
/// - v = (b | d)[16:6] = 0xC0 >> 6 = 3; y >> 1 = 1023.
///   mul: 3 * 1023 = 3069, low 11 bits 1021, inverse 2047 - 1021 = 1026.
///   add: 3 + 1023 = 1026, inverse 1021.
/// - chain: 101 % 3 = 2; -1 as i22 as u12 = 4095; 4097 has the low 12 bits
///   1, inverse 4094.
/// - w = x % 3 + v = 1 + 3 = 4, inverse 2043: left, arm, pick and wide.
///   flip = 2047 ^ 2043 = 4; cmp: 2043 == 2047 is false; sum = 2047 + 2043
///   = 4090, low 11 bits 2042; shr = 2043 >> 1 = 1021.
/// - nested: 2043 % 7 = 6; 6 + 2047 = 2053, low 11 bits 5, inverse 2042.
/// - sub: 3 - 2047 % 5 = 3 - 2 = 1, inverse 2046.
///
/// "mixed bits", c = false:
/// - `keep`, a = 100, s = 2: 100 % 3 + 200 = 201 = 1100_1001; a =
///   0110_0100; a & ~201 = 0010_0100 = 36. `plain`: 100 & ~2 = 100.
/// - x = 1365 = 101_0101_0101, v = 2, y = 9, n = 0.
///   mul: 18 = 1_0010 takes bit 4 from x: 1365 - 16 = 1349.
///   add: 11 = 1011 takes bit 0 from x: 1364.
/// - chain: 7 % 3 = 1; 3 as i22 as u12 = 3; ~4 & 0xFF = 251.
/// - w = 1365 % 3 + 2 = 2 (1365 = 3 * 455); bit 1 is not set in x: left,
///   wide and shr are 1365; flip = 1365 ^ 2045 = 680; arm is x.
/// - pick: 9 / 3 + 1365 = 1368 = 101_0101_1000; x & ~1368 = 101 = 5.
/// - cmp: 1365 == 9 is false; sum: 9 & ~2 = 9, 1365 + 9 = 1374.
/// - nested: 1365 % 7 = 0; 0 + 9 = 1001 takes bit 0 from x: 1364.
/// - sub: 2 - 9 % 5 = -2, low 11 bits 111_1111_1110, inverse 1; x & 1 = 1.
const TESTS: &str = "test \"all ones\" {
    let dut = BitNotOverGrowingSum { };
    dut.c = true;
    dut.a = 2097151;
    dut.s = 5;
    dut.b = 0x80;
    dut.d = 0x40;
    dut.x = 2047;
    dut.y = 2047;
    dut.n = 1;
    dut.p = 101;
    dut.q = 0x7;
    dut.m = 4095;
    step(2);
    assert_eq(dut.f_comb, 3);
    assert_eq(dut.f_loop, 3);
    assert_eq(dut.f_one, 2097146);
    assert_eq(dut.mul, 1026);
    assert_eq(dut.add, 1021);
    assert_eq(dut.chain, 4094);
    assert_eq(dut.left, 2043);
    assert_eq(dut.flip, 4);
    assert_eq(dut.arm, 2043);
    assert_eq(dut.pick, 2043);
    assert_eq(dut.cmp, 0);
    assert_eq(dut.sum, 2042);
    assert_eq(dut.shr, 1021);
    assert_eq(dut.wide, 2043);
    assert_eq(dut.nested, 2042);
    assert_eq(dut.sub, 2046);
}
test \"mixed bits\" {
    let dut = BitNotOverGrowingSum { };
    dut.c = false;
    dut.a = 100;
    dut.s = 2;
    dut.b = 0x80;
    dut.d = 0;
    dut.x = 1365;
    dut.y = 9;
    dut.n = 0;
    dut.p = 7;
    dut.q = 3;
    dut.m = 0xFF;
    step(2);
    assert_eq(dut.f_comb, 36);
    assert_eq(dut.f_loop, 36);
    assert_eq(dut.f_one, 100);
    assert_eq(dut.mul, 1349);
    assert_eq(dut.add, 1364);
    assert_eq(dut.chain, 251);
    assert_eq(dut.left, 1365);
    assert_eq(dut.flip, 680);
    assert_eq(dut.arm, 1365);
    assert_eq(dut.pick, 5);
    assert_eq(dut.cmp, 0);
    assert_eq(dut.sum, 1374);
    assert_eq(dut.shr, 1365);
    assert_eq(dut.wide, 1365);
    assert_eq(dut.nested, 1364);
    assert_eq(dut.sub, 1);
}
";

#[test]
fn every_form_has_the_value_of_the_specification() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("values");
    std::fs::write(dir.join("top_test.volt"), TESTS).expect("written");
    let out = volt(&dir, &["test", "top_test.volt"]);
    let log = text(&out);
    eprintln!("--- volt test (bit_not_context_width_tests)\n{log}");
    assert_eq!(out.status.code(), Some(0), "{log}");
    assert!(log.contains("2 passed; 0 failed"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}
