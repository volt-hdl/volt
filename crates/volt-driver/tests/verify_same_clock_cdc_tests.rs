//! #612 (ADR-0169): `volt verify` checks the contracts of a CDC primitive
//! (HandshakeSync, PulseSync, AsyncFifo) whose two clock ports are bound to
//! the same clock. The module has one clock port and runs with `multiclock
//! off`, where every BMC step is a clock edge. 0.1.14 assumed "no mid-trace
//! reset" at every edge, step 0 included, next to the step-0 assumption that
//! the reset is asserted: the assumptions were unsatisfiable (sby PREUNSAT),
//! bmc ended in a tool error (exit 3) and cover reported every cover of the
//! primitive unreached (E5001, exit 6). No contract was checked.
//!
//! Every expected result is computed by hand from the designs and the
//! primitives' contracts (ADR-0027), never taken from the compiler; the
//! comments next to the tests give the reasoning. The tests run SymbiYosys;
//! without it they skip, and the tool job requires it (`VOLT_REQUIRE_TOOLS`,
//! ADR-0079).

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use tools::Tool;

fn volt() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.env("VOLT_TOOL_BACKEND", "local").env("NO_COLOR", "1");
    cmd
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-same-clock-{tag}-{}", std::process::id()));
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
        .current_dir(dir)
        .output()
        .expect("volt çalışmalı");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Writes `top.volt` and runs `volt verify` in every given mode: the exit
/// code of each (0: verified, 6: a contract failed or a cover was not
/// reached), and in every run no tool error. Returns the stderr of the runs.
fn expect(tag: &str, design: &str, runs: &[(&str, i32)]) -> Vec<String> {
    let Some(sby) = tools::require(Tool::Sby) else {
        return Vec::new();
    };
    let dir = temp_dir(tag);
    std::fs::write(dir.join("top.volt"), design).expect("kaynak yazılmalı");
    let mut errs = Vec::new();
    for &(mode, code) in runs {
        let (got, err) = verify(&sby, &dir, mode);
        assert_eq!(got, Some(code), "{tag}, --mode {mode}:\n{err}");
        assert!(!err.contains("tool error"), "{tag}, --mode {mode}:\n{err}");
        errs.push(err);
    }
    let _ = std::fs::remove_dir_all(&dir);
    errs
}

/// One module per reset kind, the primitive `p` with both clock ports on
/// `clk`: `Auto` (the automatic `rst` port) and `Raw` (a raw port, the
/// primitive resets from the synchronizer, ADR-0065 §1). `body` binds the
/// primitive and the outputs; `contract` is the module's own.
fn two_resets(body: &str, contract: &str) -> String {
    format!(
        "domain D {{\n    clock = posedge\n    reset = sync active_high\n}}\n\n\
         module Auto {{\n    in  clk : clock\n    in  s   : bool\n    in  d   : u8\n    \
         out q   : u8\n    out o   : bool\n\n    {body}\n\n    {contract}\n}}\n\n\
         module Raw {{\n    in  clk : clock @D\n    in  rst : reset(sync, active_high)\n    \
         in  s   : bool @D\n    in  d   : u8 @D\n    out q   : u8 @D\n    out o   : bool @D\n\n    \
         {body}\n\n    {contract}\n}}\n"
    )
}

const HANDSHAKE: &str =
    "let p = HandshakeSync<u8> { src_clk: clk, data_in: d, send: s, dst_clk: clk }\n    \
     q = p.data_out\n    o = p.busy";
const PULSE: &str = "let p = PulseSync { src_clk: clk, pulse_in: s, dst_clk: clk }\n    \
                     q = d\n    o = p.pulse_out";
const FIFO: &str = "let p = AsyncFifo<u8, 4> { wr_clk: clk, wr_data: d, wr_en: s, \
                    rd_clk: clk, rd_en: !s }\n    q = p.rd_data\n    o = !p.rd_empty";

#[test]
fn handshake_sync_on_one_clock_checks_its_contracts() {
    // `p_inv_0`: `data_q` is written only while `req` is low, so it is stable
    // while `req` is held: holds from reset (bmc 0). `p_cov_0` (`valid`): `s`
    // raises `req` on the first edge after reset, two edges through the
    // synchronizer, then `ack` rises and `valid` is one: about five edges,
    // within depth 20 (cover 0).
    expect(
        "hs",
        &two_resets(HANDSHAKE, ""),
        &[("bmc", 0), ("cover", 0)],
    );
}

#[test]
fn pulse_sync_on_one_clock_checks_its_contracts() {
    // `p_inv_0`: the toggle changes only on an edge where `pulse_in` was
    // high; with no reset after the start it holds (bmc 0). `p_cov_0`
    // (`pulse_out`): a pulse flips the toggle and reaches `sync1 ^ sync2`
    // three edges later (cover 0).
    expect("pulse", &two_resets(PULSE, ""), &[("bmc", 0), ("cover", 0)]);
}

#[test]
fn async_fifo_on_one_clock_checks_its_contracts() {
    // `s` writes, `!s` reads. `p_inv_0` (`wbin - rbin <= 4`): a write needs
    // `!full`, computed from the synchronized read pointer, which lags
    // behind the real one: the count never exceeds 4 (bmc 0). `p_cov_1`
    // (`rd_empty`) holds at reset; `p_cov_0` (`wr_full`): four writes on
    // consecutive edges from reset fill the FIFO (cover 0).
    expect("fifo", &two_resets(FIFO, ""), &[("bmc", 0), ("cover", 0)]);
}

#[test]
fn a_wrong_property_next_to_a_same_clock_primitive_fails() {
    // The negative control: the gated assumption must not make every
    // property pass. Each module claims an output never changes from its
    // reset value, and each is wrong within depth 20 (bmc 6, E5001):
    // HandshakeSync carries `d = 1` to `q` about five edges after `s`;
    // PulseSync raises `o` three edges after a pulse; AsyncFifo writes
    // `d = 1` and reads it about four edges later (`q = 1`).
    for (tag, body, contract) in [
        ("neg-hs", HANDSHAKE, "invariant: q == 0"),
        ("neg-pulse", PULSE, "invariant: !o"),
        ("neg-fifo", FIFO, "invariant: q == 0"),
    ] {
        for err in expect(tag, &two_resets(body, contract), &[("bmc", 6)]) {
            for module in ["Auto", "Raw"] {
                assert!(
                    err.contains(&format!("{module}.inv_0")) && err.contains("E5001"),
                    "{tag}, {module}:\n{err}"
                );
            }
        }
    }
}
