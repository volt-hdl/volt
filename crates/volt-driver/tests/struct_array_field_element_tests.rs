//! An element select of an array value that is not a named signal of the
//! module selects the element, not a bit (#618), through the `volt`
//! binary.
//!
//! An array is a packed vector with element 0 in the low bits (ADR-0056):
//! element i of `[T; N]` is `[W*i +: W]`, a literal index folded
//! (`a[8 +: 8]`), a signed element read with `$signed(...)`. An array field
//! of a struct read from a built-in primitive's output or from a cast
//! `raw as P` is a slice of the packed vector (ADR-0077 Karar 5, rule 9;
//! ADR-0087), and an array output of an instance is the instance's output
//! wire. The element select of either was written as a bit select.
//!
//! - `tests/ui/pass/618_struct_array_field_element.volt`: the element at the
//!   output of each of the seven data primitives (a literal and a variable
//!   index), and the other forms of the same select; values in Verilator
//!   (skipped without the tool, failing when `VOLT_REQUIRE_TOOLS` requires
//!   it, ADR-0079).
//! - The SystemVerilog of the select, without a tool, where ADR-0056
//!   defines its form: the element's part-select of the vector.

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tools::Tool;

const FIXTURE: &str = "tests/ui/pass/618_struct_array_field_element.volt";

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
    let dir = std::env::temp_dir().join(format!("volt-array-elem-{tag}-{}", std::process::id()));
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

/// `assign <out> = <rhs>;` is among the lines.
fn assigned(lines: &[String], out: &str, rhs: &str) {
    let line = format!("assign {out} = {rhs};");
    assert!(
        lines.contains(&line),
        "expected {line}\n{}",
        lines.join("\n")
    );
}

/// ADR-0056: element 1 of a `[u4; 2]` is `[4 +: 4]`, element i
/// `[4 * (i) +: 4]`. The array field is the whole vector here (bits 7..0),
/// so the select is the vector's own.
#[test]
fn an_array_field_at_each_primitive_output_selects_the_element() {
    let prims = assigns("prims", "ArrayFieldPrims");
    for (p, vector) in [
        ("sf", "f_rd_data"),
        ("rm", "m_rd_data"),
        ("dp", "p_a_rd_data"),
        ("sr", "s_data_out"),
    ] {
        assigned(&prims, &format!("{p}_c"), &format!("{vector}[4 +: 4]"));
        assigned(
            &prims,
            &format!("{p}_v"),
            &format!("{vector}[4 * (i) +: 4]"),
        );
    }
    let cdc = assigns("cdc", "ArrayFieldCdc");
    for (p, vector) in [
        ("af", "f_rd_data"),
        ("hs", "h_data_out"),
        ("ap", "a_rd_data"),
    ] {
        assigned(&cdc, &format!("{p}_c"), &format!("{vector}[4 +: 4]"));
        assigned(&cdc, &format!("{p}_v"), &format!("{vector}[4 * (i) +: 4]"));
    }
}

/// The cast, the instance outputs and the signed elements (ADR-0056). In
/// `UO { a : [u4; 2], t : u4 }` the field `a` is bits 11..4 (ADR-0077
/// Karar 3, the first field in the high bits): element 1 starts at bit
/// 4 + 4 = 8, element i at 4 + 4 * i.
#[test]
fn an_array_field_of_a_cast_and_an_instance_output_selects_the_element() {
    let forms = assigns("forms", "ArrayFieldForms");
    assigned(&forms, "cast_c", "d[4 +: 4]");
    assigned(&forms, "cast_v", "d[4 * (i) +: 4]");
    assigned(&forms, "off_c", "dw[8 +: 4]");
    assigned(&forms, "off_v", "dw[4 + 4 * (i) +: 4]");
    assigned(&forms, "offf_c", "fo_rd_data[8 +: 4]");
    assigned(&forms, "inst_c", "u_o_a[4 +: 4]");
    assigned(&forms, "inst_v", "u_o_a[4 * (i) +: 4]");
    assigned(&forms, "plain_c", "u_v[4 +: 4]");
    assigned(&forms, "plain_v", "u_v[4 * (i) +: 4]");
}

/// A signed element (`[i4; 2]`) is the element's part-select read as
/// signed (ADR-0056: `$signed(...)` keeps the part-select's unsignedness
/// from leaking), then widened with its sign (`as i8`).
#[test]
fn a_signed_element_is_selected_and_read_as_signed() {
    let forms = assigns("signed", "ArrayFieldForms");
    assigned(&forms, "sf_s", "8'($signed(fs_rd_data[4 +: 4]))");
    assigned(&forms, "cast_s", "8'($signed(d[4 +: 4]))");
    assigned(&forms, "inst_s", "8'($signed(u_s[4 +: 4]))");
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

/// The values, by hand from the spec. d = 0xA5 = 1010_0101: in `[u4; 2]`
/// element 0 is the low bits (ADR-0056), a[0] = 0101 = 5 and a[1] = 1010 =
/// 10. dw = 0xA5C: UO's `a` is bits 11..4 = 0xA5, the same elements. The
/// signed elements are in `signed_tests`. The variable index i = 0 selects
/// 5, i = 1 selects 10. The contract `prev(r).a[1] == prev(r.a[1])` holds
/// in every cycle. Four steps carry the word through a single-clock
/// primitive, sixteen through a two-clock one. Before the fix each select
/// read bit 1 (0) or bit i (1, then 0) of the vector.
fn tests() -> String {
    let mut s = String::new();
    for (i, v) in [(0, 5), (1, 10)] {
        for (dut, steps, outs) in [
            ("ArrayFieldPrims", 4, &["sf", "rm", "dp", "sr"][..]),
            ("ArrayFieldCdc", 16, &["af", "hs", "ap"][..]),
        ] {
            s.push_str(&format!(
                "test \"{dut} index {i}\" {{\n    let dut = {dut} {{ }};\n    dut.d = 0xA5;\n    \
                 dut.i = {i};\n    step({steps});\n"
            ));
            for p in outs {
                s.push_str(&format!(
                    "    assert_eq(dut.{p}_c, 10);\n    assert_eq(dut.{p}_v, {v});\n"
                ));
            }
            s.push_str("}\n");
        }
        s.push_str(&format!(
            "test \"forms index {i}\" {{
    let dut = ArrayFieldForms {{ }};
    dut.c = true;
    dut.k = 1;
    dut.d = 0xA5;
    dut.dw = 0xA5C;
    dut.i = {i};
    step(4);
    assert_eq(dut.cast_c, 10);
    assert_eq(dut.cast_v, {v});
    assert_eq(dut.off_c, 10);
    assert_eq(dut.off_v, {v});
    assert_eq(dut.offf_c, 10);
    assert_eq(dut.inst_c, 10);
    assert_eq(dut.inst_v, {v});
    assert_eq(dut.plain_c, 10);
    assert_eq(dut.plain_v, {v});
    assert_eq(dut.if_c, 10);
    assert_eq(dut.match_c, 10);
}}
"
        ));
    }
    s
}

/// The signed element a[1] of `[i4; 2]`, by hand: d = 0xA5 gives a[1] =
/// 1010 = -6 and a[0] = 0101 = +5; an i8 output reads -6 as 250 (a
/// zero-extended element would read 10, a bit select 0 or 1). d = 0x5A
/// swaps them: a[1] = 0101 = +5 reads 5, so a select of element 0 would
/// read 250 and fail.
fn signed_tests() -> String {
    let mut s = String::new();
    for (name, d, v) in [("minus six", "0xA5", 250), ("plus five", "0x5A", 5)] {
        s.push_str(&format!(
            "test \"signed element {name}\" {{\n    let dut = ArrayFieldForms {{ }};\n    \
             dut.d = {d};\n    step(4);\n"
        ));
        for out in ["sf_s", "cast_s", "inst_s"] {
            s.push_str(&format!("    assert_eq(dut.{out}, {v});\n"));
        }
        s.push_str("}\n");
    }
    s
}

#[test]
fn ui_pass_618_every_element_select_reads_the_element_in_simulation() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("sim");
    std::fs::copy(repo(FIXTURE), dir.join("top.volt")).expect("copied");
    std::fs::write(dir.join("top_test.volt"), tests()).expect("written");
    volt_test_passes(&dir, 6);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ui_pass_618_a_signed_element_is_selected_and_sign_extended_in_simulation() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("signed-sim");
    std::fs::copy(repo(FIXTURE), dir.join("top.volt")).expect("copied");
    std::fs::write(dir.join("top_test.volt"), signed_tests()).expect("written");
    volt_test_passes(&dir, 2);
    let _ = std::fs::remove_dir_all(&dir);
}
