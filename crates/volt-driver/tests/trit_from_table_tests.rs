//! A Trit value is recognized from the type checker's answer, whatever the
//! shape of the expression (#467, ADR-0178), through the `volt` binary.
//!
//! `Trit * iN` is an `iN` and wraps (type-inference.md 3.3, ADR-0145); the
//! negation of an `iN` is an `i(N+1)` (3.4). The SystemVerilog generator
//! recognized a Trit from the syntax; for a value it did not recognize (an
//! output of an instance or of a built-in primitive, the result of a cast,
//! a field of a struct constant, and a name, an `if` arm or a function
//! argument holding one) it wrote `-(E * x)` at the width of `x`: -128
//! where the source says +128, with no diagnostic.
//!
//! The design is `tests/ui/pass/467_trit_values_from_the_table.volt`: one
//! output per shape, `m_ref` the control. Every expected value is computed
//! by hand from the specification, next to the tests. Verilator is looked
//! up through `tools::require` (skipped without the tool, failing when
//! `VOLT_REQUIRE_TOOLS` requires it, ADR-0079, ADR-0107).

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tools::Tool;

const FIXTURE: &str = "tests/ui/pass/467_trit_values_from_the_table.volt";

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
    let dir = std::env::temp_dir().join(format!("volt-trit-table-{tag}-{}", std::process::id()));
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

/// By hand. An `assert_eq` compares bit patterns: x = 128 is the i8 -128,
/// and an i9 reads +128 as 128, -128 as 384, -5 as 507. `KW.t` is the
/// constant -1 whatever `tp` and `tn` are; every other shape carries `t`.
/// The shift register holds `t` after two edges; four steps are enough.
///
/// - t = +1, x = -128: `t * x` is an i8, -128; its negation is an i9,
///   +128 (128). At eight bits the negation wraps to -128 (384), which is
///   what the generator produced. `KW.t * x` = -1 * -128 = +128 wraps to
///   -128 in the i8; its negation is +128 too.
/// - t = -1, x = -128: `t * x` wraps to -128; the negation is +128 (128).
/// - t = -1, x = 5: `t * x` = -5; the negation is 5.
/// - t = +1, x = 5: `t * x` = 5; the negation is -5 (507). `KW.t * x` is
///   -5, its negation 5.
/// - t = 0: the product and its negation are 0; `KW.t` still gives 5.
const TESTS: &str = "test \"plus one times the smallest i8\" {
    let dut = TritValues { };
    dut.tp = true;
    dut.tn = false;
    dut.x = 128;
    step(4);
    assert_eq(dut.m_ref, 128);
    assert_eq(dut.m_cast, 128);
    assert_eq(dut.m_castlet, 128);
    assert_eq(dut.m_kfield, 128);
    assert_eq(dut.m_inst, 128);
    assert_eq(dut.m_instlet, 128);
    assert_eq(dut.m_instarr, 128);
    assert_eq(dut.m_instfld, 128);
    assert_eq(dut.m_prim, 128);
    assert_eq(dut.m_ifarm, 128);
    assert_eq(dut.m_fnarg, 128);
    assert_eq(dut.m_comb, 128);
}
test \"minus one times the smallest i8\" {
    let dut = TritValues { };
    dut.tp = false;
    dut.tn = true;
    dut.x = 128;
    step(4);
    assert_eq(dut.m_ref, 128);
    assert_eq(dut.m_cast, 128);
    assert_eq(dut.m_castlet, 128);
    assert_eq(dut.m_kfield, 128);
    assert_eq(dut.m_inst, 128);
    assert_eq(dut.m_instlet, 128);
    assert_eq(dut.m_instarr, 128);
    assert_eq(dut.m_instfld, 128);
    assert_eq(dut.m_prim, 128);
    assert_eq(dut.m_ifarm, 128);
    assert_eq(dut.m_fnarg, 128);
    assert_eq(dut.m_comb, 128);
}
test \"minus one times five\" {
    let dut = TritValues { };
    dut.tp = false;
    dut.tn = true;
    dut.x = 5;
    step(4);
    assert_eq(dut.m_ref, 5);
    assert_eq(dut.m_cast, 5);
    assert_eq(dut.m_castlet, 5);
    assert_eq(dut.m_kfield, 5);
    assert_eq(dut.m_inst, 5);
    assert_eq(dut.m_instlet, 5);
    assert_eq(dut.m_instarr, 5);
    assert_eq(dut.m_instfld, 5);
    assert_eq(dut.m_prim, 5);
    assert_eq(dut.m_ifarm, 5);
    assert_eq(dut.m_fnarg, 5);
    assert_eq(dut.m_comb, 5);
}
test \"plus one times five\" {
    let dut = TritValues { };
    dut.tp = true;
    dut.tn = false;
    dut.x = 5;
    step(4);
    assert_eq(dut.m_ref, 507);
    assert_eq(dut.m_cast, 507);
    assert_eq(dut.m_castlet, 507);
    assert_eq(dut.m_kfield, 5);
    assert_eq(dut.m_inst, 507);
    assert_eq(dut.m_instlet, 507);
    assert_eq(dut.m_instarr, 507);
    assert_eq(dut.m_instfld, 507);
    assert_eq(dut.m_prim, 507);
    assert_eq(dut.m_ifarm, 507);
    assert_eq(dut.m_fnarg, 507);
    assert_eq(dut.m_comb, 507);
}
test \"zero\" {
    let dut = TritValues { };
    dut.tp = false;
    dut.tn = false;
    dut.x = 5;
    step(4);
    assert_eq(dut.m_ref, 0);
    assert_eq(dut.m_cast, 0);
    assert_eq(dut.m_castlet, 0);
    assert_eq(dut.m_kfield, 5);
    assert_eq(dut.m_inst, 0);
    assert_eq(dut.m_instlet, 0);
    assert_eq(dut.m_instarr, 0);
    assert_eq(dut.m_instfld, 0);
    assert_eq(dut.m_prim, 0);
    assert_eq(dut.m_ifarm, 0);
    assert_eq(dut.m_fnarg, 0);
    assert_eq(dut.m_comb, 0);
}
";

#[test]
fn every_trit_shape_gives_the_value_of_the_source() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("values");
    std::fs::copy(repo(FIXTURE), dir.join("top.volt")).expect("copied");
    std::fs::write(dir.join("top_test.volt"), TESTS).expect("written");
    let out = volt()
        .current_dir(&dir)
        .args(["test", "top_test.volt"])
        .output()
        .expect("volt test runs");
    let log = text(&out);
    assert_eq!(out.status.code(), Some(0), "{log}");
    assert!(log.contains("5 passed; 0 failed"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}
