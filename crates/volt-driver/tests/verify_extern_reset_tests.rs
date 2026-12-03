//! #563 (ADR-0163): `volt verify` starts an extern bound to a raw reset
//! port from reset. The harness assumed the output of the reset synchronizer
//! Volt generates for the raw port (F4b); the extern gets the raw port as it
//! is (ADR-0071, ADR-0103), so the solver could start it in a state that is
//! not reached from reset: an unreachable cover was reported verified and a
//! correct design failed an invariant.
//!
//! Every expected result is computed by hand from the SystemVerilog bodies
//! below (comments next to them), never taken from the compiler. The tests
//! run SymbiYosys; without it they skip, and the tool job requires it
//! (`VOLT_REQUIRE_TOOLS`, ADR-0079).

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use tools::Tool;

/// Resets to 0, then counts 0, 1, 2 and holds at 2: after reset `q` is 0, 1
/// or 2, `q == 3` is unreachable and `q == 2` is reached two edges after the
/// reset is released.
const CNT_SYNC_HIGH: &str =
    "module Cnt (input logic clk, input logic rst, output logic [1:0] q);\n\
    always_ff @(posedge clk)\n\
        if (rst) q <= 2'd0;\n\
        else if (q < 2'd2) q <= q + 2'd1;\n\
endmodule\n";

/// The same counter with an asynchronous, active-low reset.
const CNT_ASYNC_LOW: &str =
    "module Cnt (input logic clk, input logic rst_n, output logic [1:0] q);\n\
    always_ff @(posedge clk or negedge rst_n)\n\
        if (!rst_n) q <= 2'd0;\n\
        else if (q < 2'd2) q <= q + 2'd1;\n\
endmodule\n";

/// A wrong counter: it increments while `q < 3`, so `q == 3` is reached three
/// edges after the reset is released.
const CNT_WRONG: &str = "module Cnt (input logic clk, input logic rst, output logic [1:0] q);\n\
    always_ff @(posedge clk)\n\
        if (rst) q <= 2'd0;\n\
        else if (q < 2'd3) q <= q + 2'd1;\n\
endmodule\n";

const EXTERN_SYNC_HIGH: &str =
    "@source(\"cnt.sv\")\nextern module Cnt {\n    in  clk : clock\n    \
                                in  rst : reset(sync, active_high)\n    out q   : u2\n}\n";

fn volt() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.env("VOLT_TOOL_BACKEND", "local").env("NO_COLOR", "1");
    cmd
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-extern-reset-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// `volt verify --mode <mode>` in `dir` on `top.volt`; (exit code, stderr).
fn verify(sby: &Path, dir: &Path, mode: &str) -> (Option<i32>, String) {
    let out = volt()
        .args([
            "--lang",
            "en",
            "verify",
            "--mode",
            mode,
            "-j",
            "1",
            "--target-dir",
        ])
        .arg(dir.join("build"))
        .arg(dir.join("top.volt"))
        .env("VOLT_SBY", sby)
        .output()
        .expect("volt çalışmalı");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Writes the design and runs `volt verify` in every given mode, checking
/// the exit code of each (0: verified, 6: E5001).
fn expect(tag: &str, files: &[(&str, &str)], runs: &[(&str, i32)]) {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir(tag);
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("kaynak yazılmalı");
    }
    for &(mode, code) in runs {
        let (got, err) = verify(&sby, &dir, mode);
        assert_eq!(got, Some(code), "{tag}, --mode {mode}:\n{err}");
        if code == 6 {
            assert!(err.contains("E5001"), "{tag}, --mode {mode}:\n{err}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn top(contract: &str) -> String {
    format!(
        "{EXTERN_SYNC_HIGH}\nmodule Top {{\n    in  clk : clock\n    in  rst : reset(sync, active_high)\n    \
         out q   : u2\n\n    let c = Cnt {{ clk: clk, rst: rst }}\n    q = c.q\n\n    {contract}\n}}\n"
    )
}

#[test]
fn real_bug_563_an_unreachable_cover_on_the_extern_is_e5001() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let src = repo().join("tests/real_bugs/563_extern_raw_reset_formal");
    let dir = temp_dir("realbug");
    for name in ["main.volt", "cnt.sv"] {
        std::fs::copy(
            src.join(name),
            dir.join(if name == "main.volt" {
                "top.volt"
            } else {
                name
            }),
        )
        .expect("kopya");
    }
    let (code, err) = verify(&sby, &dir, "cover");
    assert_eq!(code, Some(6), "{err}");
    assert!(err.contains("E5001") && err.contains("Top.cov_0"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_correct_extern_holds_its_invariant_in_bmc_and_prove() {
    // `q != 3` holds in every state reached from reset (see CNT_SYNC_HIGH);
    // 0.1.12 reported it violated at cycle 2.
    expect(
        "inv",
        &[
            ("cnt.sv", CNT_SYNC_HIGH),
            ("top.volt", &top("invariant: q != 3")),
        ],
        &[("bmc", 0), ("prove", 0)],
    );
}

#[test]
fn a_reachable_cover_on_the_extern_is_still_reached() {
    // The assumption does not make the design vacuous: `q == 2` is reached.
    expect(
        "reach",
        &[
            ("cnt.sv", CNT_SYNC_HIGH),
            ("top.volt", &top("cover: q == 2")),
        ],
        &[("cover", 0)],
    );
}

#[test]
fn a_wrong_extern_is_still_caught() {
    // CNT_WRONG reaches 3 three edges after reset: E5001 in bmc, and the
    // cover `q == 3` is reached.
    expect(
        "wrong",
        &[
            ("cnt.sv", CNT_WRONG),
            ("top.volt", &top("invariant: q != 3")),
        ],
        &[("bmc", 6)],
    );
    expect(
        "wrong-cover",
        &[("cnt.sv", CNT_WRONG), ("top.volt", &top("cover: q == 3"))],
        &[("cover", 0)],
    );
}

fn async_low_top(contract: &str) -> String {
    format!(
        "domain D {{ clock = posedge, reset = async active_low }}\n\n@source(\"cnt.sv\")\n\
         extern module Cnt {{\n    in  clk   : clock @D\n    in  rst_n : reset(async, active_low)\n    \
         out q     : u2\n}}\n\nmodule Top {{\n    in  clk   : clock @D\n    \
         in  rst_n : reset(async, active_low)\n    out q     : u2\n\n    \
         let c = Cnt {{ clk: clk, rst_n: rst_n }}\n    q = c.q\n\n    {contract}\n}}\n"
    )
}

#[test]
fn an_async_active_low_extern_starts_from_reset() {
    expect(
        "async-cover",
        &[
            ("cnt.sv", CNT_ASYNC_LOW),
            ("top.volt", &async_low_top("cover: q == 3")),
        ],
        &[("cover", 6)],
    );
    expect(
        "async-inv",
        &[
            ("cnt.sv", CNT_ASYNC_LOW),
            ("top.volt", &async_low_top("invariant: q != 3")),
        ],
        &[("bmc", 0), ("prove", 0)],
    );
}

fn two_clocks_top(contract: &str) -> String {
    // Two clock ports: the sby task runs with `multiclock on`, where the
    // clocks are free inputs and a reset asserted at the first time step
    // only can be released before any clock edge.
    format!(
        "domain A {{ clock = posedge, reset = sync active_high }}\n\
         domain B {{ clock = posedge, reset = sync active_high }}\n\n@source(\"cnt.sv\")\n\
         extern module Cnt {{\n    in  clk : clock @A\n    in  rst : reset(sync, active_high)\n    \
         out q   : u2\n}}\n\nmodule Top {{\n    in  clk_a : clock @A\n    in  clk_b : clock @B\n    \
         in  rst   : reset(sync, active_high)\n    in  d     : bool @B\n    out q     : u2 @A\n    \
         out e     : bool @B\n\n    let c = Cnt {{ clk: clk_a, rst: rst }}\n    q = c.q\n\n    \
         reg r : bool @B = false\n    on clk_b {{\n        r <= d\n    }}\n    e = r\n\n    {contract}\n}}\n"
    )
}

#[test]
fn two_clocks_hold_the_raw_reset_until_the_extern_clock_ticks() {
    expect(
        "two-unreached",
        &[
            ("cnt.sv", CNT_SYNC_HIGH),
            ("top.volt", &two_clocks_top("cover: q == 3")),
        ],
        &[("cover", 6)],
    );
    expect(
        "two-reached",
        &[
            ("cnt.sv", CNT_SYNC_HIGH),
            ("top.volt", &two_clocks_top("cover: q == 2")),
        ],
        &[("cover", 0)],
    );
}

fn child_top(contract: &str) -> String {
    // The child has a raw reset port and no contract, so the harness of
    // `Top` is the only one: the child's own synchronizer starts free.
    // By hand: `c` resets to 0, goes 0, 1, 2 and holds; `q == 3` is
    // unreachable and `q == 2` is reached.
    format!(
        "module Child {{\n    in  clk : clock\n    in  rst : reset(sync, active_high)\n    out q   : u2\n\n    \
         reg c : u2 = 0\n    on clk {{\n        if c == 0 {{\n            c <= 1\n        }} \
         else if c == 1 {{\n            c <= 2\n        }}\n    }}\n    q = c\n}}\n\n\
         module Top {{\n    in  clk : clock\n    in  rst : reset(sync, active_high)\n    out q   : u2\n\n    \
         let k = Child {{ clk: clk, rst: rst }}\n    q = k.q\n\n    {contract}\n}}\n"
    )
}

#[test]
fn a_volt_child_with_its_own_raw_reset_starts_from_reset() {
    expect(
        "child-unreached",
        &[("top.volt", &child_top("cover: q == 3"))],
        &[("cover", 6)],
    );
    expect(
        "child-reached",
        &[("top.volt", &child_top("cover: q == 2"))],
        &[("cover", 0)],
    );
}
