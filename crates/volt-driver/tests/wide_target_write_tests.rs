//! A value written to a wider target is computed at its own width and then
//! widened, at every place the SystemVerilog generator writes one (#686,
//! #687, #689; ADR-0175), through the `volt` binary.
//!
//! A shift and `~` have the type of their operand and do not widen
//! (type-inference.md 3.3 and 3.4); a narrower value of the same sign is
//! widened to a written target type (section 5, ADR-0041). An input of a
//! built-in primitive, the reset value of a register, an element of an
//! array literal and a field of a struct's packed vector were written as
//! bare expressions: on the right of an assignment to the wider target
//! SystemVerilog computed them at the target's width.
//!
//! - `tests/ui/pass/686_wide_target_writes.volt`: the data input of each
//!   of the seven data primitives.
//! - `REGS` below: the reset value of a scalar, of an array (the repeat
//!   form, the list form and a conditional of two literals) and of a
//!   struct register, and an array literal assigned in an `on` block. The
//!   design is not in `tests/ui/pass`: Yosys does not read the assignment
//!   pattern of a whole-array assignment (`r <= '{...}`), and the output
//!   net (ADR-0079) synthesizes every design there.
//!
//! Every expected value is computed by hand from the specification, next
//! to its test. Verilator is looked up through `tools::require` (skipped
//! without the tool, failing when `VOLT_REQUIRE_TOOLS` requires it,
//! ADR-0079, ADR-0107).

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tools::Tool;

const FIXTURE: &str = "tests/ui/pass/686_wide_target_writes.volt";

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
    let dir = std::env::temp_dir().join(format!("volt-wide-write-{tag}-{}", std::process::id()));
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

/// By hand. a = 0xA5 = 1010_0101, b = 0x5B, s = 0x80 (-128), t = 9:
/// - `a << 4` is a u8: 0101_0000 = 80 (at 12 bits the high nibble stays:
///   0xA50 = 2640);
/// - `~a` is a u8: 0101_1010 = 90 (at 12 bits 0xF5A = 3930);
/// - `(a + b) << 1`: `a + b` is a u9, 0xA5 + 0x5B = 0x100; the shift keeps
///   nine bits, 0x200 mod 0x200 = 0 (at 12 bits 0x200 = 512);
/// - `s << 1` is an i8: 1000_0000 << 1 = 0 (at 12 bits 0xF00, read 3840);
/// - `Tagged { tag: t, data: a << 4 }`: tag = 9, data = 80.
///
/// Four steps carry a word through a single-clock primitive, sixteen
/// through a two-clock one.
const PRIM_TESTS: &str = "test \"single clock primitives\" {
    let dut = WideWritePrims { };
    dut.a = 0xA5;
    dut.b = 0x5B;
    dut.s = 0x80;
    dut.t = 9;
    step(4);
    assert_eq(dut.sf_shl, 80);
    assert_eq(dut.sf_not, 90);
    assert_eq(dut.sf_sum, 0);
    assert_eq(dut.sf_neg, 0);
    assert_eq(dut.rm_shl, 80);
    assert_eq(dut.rm_not, 90);
    assert_eq(dut.dp_shl, 80);
    assert_eq(dut.dp_not, 90);
    assert_eq(dut.sr_shl, 80);
    assert_eq(dut.sr_not, 90);
    assert_eq(dut.st_tag, 9);
    assert_eq(dut.st_data, 80);
}
test \"two clock primitives\" {
    let dut = WideWriteCdc { };
    dut.a = 0xA5;
    step(16);
    assert_eq(dut.af_shl, 80);
    assert_eq(dut.af_not, 90);
    assert_eq(dut.hs_shl, 80);
    assert_eq(dut.hs_not, 90);
    assert_eq(dut.ap_shl, 80);
    assert_eq(dut.ap_not, 90);
}
";

#[test]
fn ui_pass_686_every_primitive_input_stores_the_value_of_its_own_width() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("prims");
    std::fs::copy(repo(FIXTURE), dir.join("top.volt")).expect("copied");
    std::fs::write(dir.join("top_test.volt"), PRIM_TESTS).expect("written");
    volt_test_passes(&dir, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Registers: reset values and array literals.
const REGS: &str = "const K   : u8   = 0xA5
const B   : u8   = 0x5B
const KS  : i8   = -128
const SEL : bool = true

struct Tagged {
    tag  : u4
    data : u12
}

module WideWriteRegs {
    in  clk : clock
    in  en  : bool
    in  d   : u12
    in  a   : u8
    in  c   : bool
    out q_shl : u12
    out q_not : u12
    out q_sum : u12
    out q_neg : i12
    out rep1  : u12
    out lst0  : u12
    out lst1  : u12
    out if0   : u12
    out if1   : u12
    out st_tag  : u4
    out st_data : u12
    out wr0   : u12
    out wr1   : u12
    out arm0  : u12
    out arm1  : u12

    reg r_shl : u12 = K << 4
    reg r_not : u12 = ~K
    reg r_sum : u12 = (K + B) << 1
    reg r_neg : i12 = KS << 1
    reg rep   : [u12; 2] = [K << 4; 2]
    reg lst   : [u12; 2] = [K << 4, ~K]
    reg cnd   : [u12; 2] = if SEL { [~K, K << 4] } else { [0; 2] }
    reg tg    : Tagged = Tagged { tag: 9, data: K << 4 }
    reg wr    : [u12; 2] = [0; 2]
    reg arm   : [u12; 2] = [0; 2]

    on clk {
        if en {
            r_shl   <= d
            r_not   <= d
            r_sum   <= d
            r_neg   <= d as i12
            rep[0]  <= d
            lst[0]  <= d
            cnd[0]  <= d
            tg.data <= d
        }
        wr  <= [a << 4, ~a]
        arm <= if c { [a << 4; 2] } else { [~a; 2] }
    }

    q_shl = r_shl
    q_not = r_not
    q_sum = r_sum
    q_neg = r_neg
    rep1  = rep[1]
    lst0  = lst[0]
    lst1  = lst[1]
    if0   = cnd[0]
    if1   = cnd[1]
    st_tag  = tg.tag
    st_data = tg.data
    wr0   = wr[0]
    wr1   = wr[1]
    arm0  = arm[0]
    arm1  = arm[1]
}
";

/// By hand, with the constants above (the same bits as the primitive
/// test): `K << 4` = 80, `~K` = 90, `(K + B) << 1` = 0 at nine bits,
/// `KS << 1` = 0 at eight; the conditional takes its `if` arm (SEL is
/// true): element 0 is `~K` = 90, element 1 `K << 4` = 80. With `en` low
/// every register keeps its reset value. The array literals of the `on`
/// block: a = 0xA5 gives 80 and 90; with c true both elements of `arm` are
/// `a << 4` = 80, with c false `~a` = 90.
const REG_TESTS: &str = "test \"reset values\" {
    let dut = WideWriteRegs { };
    dut.en = false;
    dut.a = 0xA5;
    dut.c = true;
    step(2);
    assert_eq(dut.q_shl, 80);
    assert_eq(dut.q_not, 90);
    assert_eq(dut.q_sum, 0);
    assert_eq(dut.q_neg, 0);
    assert_eq(dut.rep1, 80);
    assert_eq(dut.lst0, 80);
    assert_eq(dut.lst1, 90);
    assert_eq(dut.if0, 90);
    assert_eq(dut.if1, 80);
    assert_eq(dut.st_tag, 9);
    assert_eq(dut.st_data, 80);
    assert_eq(dut.wr0, 80);
    assert_eq(dut.wr1, 90);
    assert_eq(dut.arm0, 80);
    assert_eq(dut.arm1, 80);
}
test \"the other arm\" {
    let dut = WideWriteRegs { };
    dut.en = false;
    dut.a = 0xA5;
    dut.c = false;
    step(2);
    assert_eq(dut.arm0, 90);
    assert_eq(dut.arm1, 90);
}
";

#[test]
fn reset_values_and_array_literals_have_the_value_of_their_own_width() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("regs");
    std::fs::write(dir.join("top.volt"), REGS).expect("written");
    std::fs::write(dir.join("top_test.volt"), REG_TESTS).expect("written");
    volt_test_passes(&dir, 2);
    let _ = std::fs::remove_dir_all(&dir);
}
