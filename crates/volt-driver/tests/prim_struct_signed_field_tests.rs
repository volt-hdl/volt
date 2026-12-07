//! A signed leaf of a struct value read as a slice of a packed vector
//! keeps its sign (#610), through the `volt` binary.
//!
//! A built-in primitive keeps a struct `T` as one packed vector (ADR-0087);
//! its output, like a cast `raw as P` written in the source, is read leaf
//! by leaf as a slice of that vector (ADR-0077 Karar 5, rule 9). A leaf has
//! the type of its field (rule 3: an `iN` or `sint<N>` field is signed, a
//! `Trit` two signed bits). The slice was written bare, and a slice is
//! unsigned in SystemVerilog: `f.rd_data.x as i8` was zero-extended and
//! `f.rd_data.x < (0 as i4)` compared unsigned.
//!
//! - `tests/ui/pass/610_prim_struct_signed_field.volt`: the field at the
//!   output of each of the seven data primitives (widening, a compare with
//!   zero and with a bound other than zero, arithmetic), and the other
//!   forms of the same reading; values in Verilator (skipped without the
//!   tool, failing when `VOLT_REQUIRE_TOOLS` requires it, ADR-0079).
//! - The SystemVerilog of the slice, without a tool: the leaf is read with
//!   the same-width sign reinterpretation `$signed(...)` (sv-mapping, the
//!   `as` table: `a as i32` with `a : u32` is `$signed(a)`, ADR-0036), the
//!   form ADR-0056 gives a signed element of a packed vector.

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tools::Tool;

const FIXTURE: &str = "tests/ui/pass/610_prim_struct_signed_field.volt";

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn volt() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env_remove("VOLT_MANIFEST_DIR");
    cmd
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-signed-leaf-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temporary directory");
    dir
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The `assign` lines of `<module>.sv`, built from the fixture.
fn assigns(tag: &str, module: &str) -> Vec<String> {
    let dir = temp_dir(tag);
    let out = volt()
        .args(["build", "--target-dir"])
        .arg(&dir)
        .arg(repo(FIXTURE))
        .output()
        .expect("volt runs");
    assert!(out.status.success(), "{}", text(&out));
    let sv = std::fs::read_to_string(dir.join("rtl").join(format!("{module}.sv")))
        .unwrap_or_else(|e| panic!("{module}.sv: {e}"));
    let _ = std::fs::remove_dir_all(&dir);
    sv.lines()
        .map(str::trim)
        .filter(|l| l.starts_with("assign "))
        .map(str::to_string)
        .collect()
}

/// The right-hand side of `assign <out> = ...;`.
fn rhs<'a>(lines: &'a [String], out: &str) -> &'a str {
    let head = format!("assign {out} = ");
    lines
        .iter()
        .find_map(|l| l.strip_prefix(&head))
        .unwrap_or_else(|| panic!("no assign of {out}:\n{}", lines.join("\n")))
}

/// Every read of the signed leaf `slice` in the outputs `outs` is the
/// signed slice `$signed(slice)`, and the slice never appears bare.
fn reads_signed(lines: &[String], slice: &str, outs: &[&str]) {
    let signed = format!("$signed({slice})");
    for out in outs {
        let r = rhs(lines, out);
        assert!(r.contains(&signed), "{out}: {r} (expected {signed})");
        assert_eq!(
            r.matches(slice).count(),
            r.matches(&signed).count(),
            "{out}: a bare {slice} in {r}"
        );
    }
}

#[test]
fn a_signed_leaf_at_each_primitive_output_is_read_as_signed() {
    let prims = assigns("prims", "SignedFieldPrims");
    for (p, slice) in [
        ("sf", "f_rd_data[7:4]"),
        ("rm", "m_rd_data[7:4]"),
        ("dp", "p_a_rd_data[7:4]"),
        ("sr", "s_data_out[7:4]"),
    ] {
        let outs = ["w", "lt0", "ltn", "add"].map(|k| format!("{p}_{k}"));
        let outs: Vec<&str> = outs.iter().map(String::as_str).collect();
        reads_signed(&prims, slice, &outs);
    }
    let cdc = assigns("cdc", "SignedFieldCdc");
    for (p, slice) in [
        ("af", "f_rd_data[7:4]"),
        ("hs", "h_data_out[7:4]"),
        ("ap", "a_rd_data[7:4]"),
    ] {
        let outs = ["w", "lt0", "ltn", "add"].map(|k| format!("{p}_{k}"));
        let outs: Vec<&str> = outs.iter().map(String::as_str).collect();
        reads_signed(&cdc, slice, &outs);
    }
}

#[test]
fn a_signed_leaf_of_a_cast_and_of_every_signed_field_type_is_read_as_signed() {
    let forms = assigns("forms", "SignedFieldForms");
    // A cast written in the source (ADR-0077 Karar 5 rule 9, the same rule).
    reads_signed(&forms, "d[7:4]", &["cast_w", "cast_lt0"]);
    // An i1 leaf is one bit: a bit select, signed too.
    reads_signed(&forms, "f1_rd_data[7]", &["i1_w"]);
    reads_signed(&forms, "fs_rd_data[7:4]", &["sn_w"]);
    // Q { s : SP, z : u4 }: s.x is bits [11:8].
    reads_signed(&forms, "fq_rd_data[11:8]", &["nest_w"]);
    // ST { t : Trit, z : u6 }: t is bits [7:6], two signed bits (ADR-0003).
    reads_signed(&forms, "ft_rd_data[7:6]", &["trit_w"]);
    reads_signed(&forms, "f_rd_data[7:4]", &["if_w"]);
}

/// `dir`'s `top_test.volt` through `volt test`; every test passes.
fn volt_test_passes(dir: &Path, tests: usize) {
    let out = volt()
        .current_dir(dir)
        .args(["test", "top_test.volt"])
        .output()
        .expect("volt test runs");
    let log = text(&out);
    assert_eq!(out.status.code(), Some(0), "{log}");
    assert!(log.contains(&format!("{tests} passed; 0 failed")), "{log}");
}

/// The values, by hand from the spec. The first field is in the high bits
/// (ADR-0077 Karar 3): d = 0xF0 gives x = 1111 = -1, 0x30 gives +3, 0x90
/// gives 1001 = -7. An i8 output is read as its bits: -1 is 255, -7 is
/// 249. For each primitive: `x as i8`, `x < 0`, `x < -2`, `x as i8 + 1`:
/// - x = -1: 255, true, false, 0;
/// - x = +3: 3, false, false, 4 (an unsigned compare read -2 as 14);
/// - x = -7: 249, true, true, 250.
///
/// Four steps carry the word through a single-clock primitive, sixteen
/// through a two-clock one. Before the fix `x as i8` read 15, 9 and
/// `x as i8 + 1` 16, and Verilator stopped at `x < 0` (UNSIGNED).
fn prim_tests() -> String {
    let mut s = String::new();
    for (name, d, w, lt0, ltn, add) in [
        ("minus one", "0xF0", 255, true, false, 0),
        ("plus three", "0x30", 3, false, false, 4),
        ("minus seven", "0x90", 249, true, true, 250),
    ] {
        for (dut, steps, prims) in [
            ("SignedFieldPrims", 4, &["sf", "rm", "dp", "sr"][..]),
            ("SignedFieldCdc", 16, &["af", "hs", "ap"][..]),
        ] {
            s.push_str(&format!(
                "test \"{dut} {name}\" {{\n    let dut = {dut} {{ }};\n    dut.d = {d};\n    step({steps});\n"
            ));
            for p in prims {
                s.push_str(&format!(
                    "    assert_eq(dut.{p}_w, {w});\n    assert_{lt0}(dut.{p}_lt0);\n    \
                     assert_{ltn}(dut.{p}_ltn);\n    assert_eq(dut.{p}_add, {add});\n"
                ));
            }
            s.push_str("}\n");
        }
    }
    s
}

/// SignedFieldForms, by hand: d = 0xF0 and dq = 0xF00 (s = 0xF0) give
/// x = -1 in every struct; S1's b is bit 7 of d (1 = -1); the Trit field is
/// written -1 (ADR-0003). `as i8` of -1 is 255; the `if` takes x when c is
/// true, 0 otherwise. With d = 0x30, dq = 0x300: x = +3, b = 0; the Trit
/// stays -1.
const FORMS_TESTS: &str = "test \"forms minus one\" {
    let dut = SignedFieldForms { };
    dut.c = true;
    dut.d = 0xF0;
    dut.dq = 0xF00;
    step(4);
    assert_eq(dut.cast_w, 255);
    assert_true(dut.cast_lt0);
    assert_eq(dut.i1_w, 255);
    assert_eq(dut.sn_w, 255);
    assert_eq(dut.nest_w, 255);
    assert_eq(dut.trit_w, 255);
    assert_eq(dut.if_w, 255);
}
test \"forms plus three\" {
    let dut = SignedFieldForms { };
    dut.c = true;
    dut.d = 0x30;
    dut.dq = 0x300;
    step(4);
    assert_eq(dut.cast_w, 3);
    assert_false(dut.cast_lt0);
    assert_eq(dut.i1_w, 0);
    assert_eq(dut.sn_w, 3);
    assert_eq(dut.nest_w, 3);
    assert_eq(dut.trit_w, 255);
    assert_eq(dut.if_w, 3);
}
test \"forms if else arm\" {
    let dut = SignedFieldForms { };
    dut.c = false;
    dut.d = 0xF0;
    step(4);
    assert_eq(dut.if_w, 0);
}
";

#[test]
fn ui_pass_610_every_signed_leaf_reads_its_value_in_simulation() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("sim");
    std::fs::copy(repo(FIXTURE), dir.join("top.volt")).expect("copied");
    std::fs::write(
        dir.join("top_test.volt"),
        format!("{}{FORMS_TESTS}", prim_tests()),
    )
    .expect("written");
    volt_test_passes(&dir, 9);
    let _ = std::fs::remove_dir_all(&dir);
}

// ═══ Unary minus of a signed leaf ═════════════════════════════════════

/// `-x` of a signed leaf. This design is not in `tests/ui/pass`: the width
/// shadow (ADR-0136) records the emitter's coarse width of `-x` for any
/// signed `x`, a port as well (`-a` with `a : i4`: 4 bits, where the type
/// checker gives i5), a divergence that is older than #610 and that the
/// emitter's SystemVerilog does not show (it writes `-x` at five bits or
/// wider). Here the leaf is read as signed and widened before the minus.
const NEG: &str = "struct SP {
    x : i4
    y : u4
}
module NegLeaf {
    in  clk : clock
    in  d   : u8
    out neg_w : i8
    let f = SyncFifo<SP, 2> { clk: clk, wr_data: d as SP, wr_en: true, rd_en: true }
    neg_w = (-f.rd_data.x) as i8
}
";

#[test]
fn a_unary_minus_of_a_signed_leaf_reads_the_leaf_as_signed() {
    let dir = temp_dir("neg-sv");
    std::fs::write(dir.join("top.volt"), NEG).expect("written");
    let out = volt()
        .current_dir(&dir)
        .args(["build", "--target-dir", "out", "top.volt"])
        .output()
        .expect("volt runs");
    assert!(out.status.success(), "{}", text(&out));
    let sv = std::fs::read_to_string(dir.join("out/rtl/NegLeaf.sv")).expect("NegLeaf.sv");
    let _ = std::fs::remove_dir_all(&dir);
    let lines: Vec<String> = sv
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("assign "))
        .map(str::to_string)
        .collect();
    reads_signed(&lines, "f_rd_data[7:4]", &["neg_w"]);
}

/// By hand: `-x` is i5 (type-inference: the minus of an iN is i(N+1)), so
/// x = -8 (d = 0x80) gives +8; x = -1 gives 1; x = +3 gives -3, read as
/// 253 on an i8 output. Before the fix x = -8 was read as 8 and `-x` as
/// -8 (248).
#[test]
fn a_unary_minus_of_a_signed_leaf_reads_its_value_in_simulation() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("neg-sim");
    std::fs::write(dir.join("top.volt"), NEG).expect("written");
    let mut tests = String::new();
    for (name, d, v) in [
        ("minus eight", "0x80", 8),
        ("minus one", "0xF0", 1),
        ("plus three", "0x30", 253),
    ] {
        tests.push_str(&format!(
            "test \"{name}\" {{\n    let dut = NegLeaf {{ }};\n    dut.d = {d};\n    step(4);\n    \
             assert_eq(dut.neg_w, {v});\n}}\n"
        ));
    }
    std::fs::write(dir.join("top_test.volt"), tests).expect("written");
    volt_test_passes(&dir, 3);
    let _ = std::fs::remove_dir_all(&dir);
}
