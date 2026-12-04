//! #581 (ADR-0166): `volt verify` starts every register of a module with two
//! or more clock ports from its reset value. Such a module runs with
//! `multiclock on`, where the clocks are free inputs; the harness assumed the
//! reset of the clock at the top of the port list at time step 0 alone, so the
//! solver could release a synchronous reset before a clock had an edge, and
//! the resets of the other clocks were not assumed at all: an unreachable
//! cover was reported verified and a correct design failed an invariant.
//!
//! Every expected result is computed by hand from the designs below
//! (comments next to them), never taken from the compiler. The tests run
//! SymbiYosys; without it they skip, and the tool job requires it
//! (`VOLT_REQUIRE_TOOLS`, ADR-0079).

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use tools::Tool;

fn volt() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.env("VOLT_TOOL_BACKEND", "local").env("NO_COLOR", "1");
    cmd
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-multiclock-{tag}-{}", std::process::id()));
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

/// Writes `top.volt` and runs `volt verify` in every given mode, checking
/// the exit code of each (0: verified, 6: E5001, 7: E5002 not proven).
fn expect(tag: &str, design: &str, runs: &[(&str, i32)]) {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir(tag);
    std::fs::write(dir.join("top.volt"), design).expect("kaynak yazılmalı");
    for &(mode, code) in runs {
        let (got, err) = verify(&sby, &dir, mode);
        assert_eq!(got, Some(code), "{tag}, --mode {mode}:\n{err}");
        match code {
            6 => assert!(err.contains("E5001"), "{tag}, --mode {mode}:\n{err}"),
            7 => assert!(err.contains("E5002"), "{tag}, --mode {mode}:\n{err}"),
            _ => {}
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The three contracts on the counter `c` (`q = c`), which resets to 0, then
/// counts 0, 1, 2 and holds at 2 on its clock: from reset `q` is 0, 1 or 2.
/// `q == 3` is unreachable at any depth (a user cover not reached is E5001,
/// exit 6, ADR-0086); `q != 3` holds in every state reached from reset (bmc
/// exit 0); `q == 2` is reached two edges of the counter's clock after the
/// reset is released (cover exit 0: the assumption leaves the design
/// something to do).
fn check_counter(tag: &str, design: impl Fn(&str) -> String) {
    expect(
        &format!("{tag}-unreached"),
        &design("cover: q == 3"),
        &[("cover", 6)],
    );
    expect(
        &format!("{tag}-inv"),
        &design("invariant: q != 3"),
        &[("bmc", 0)],
    );
    expect(
        &format!("{tag}-reached"),
        &design("cover: q == 2"),
        &[("cover", 0)],
    );
}

/// Two clock ports in domains A and B (`a`, `b`: the reset of each domain).
/// `r` samples `d` on the other clock; the counter `c` runs on `counter`.
/// `raw`: one unannotated raw reset port, which feeds every domain with a
/// reset through its own synchronizer (ADR-0065 §1).
fn two_clocks(a: &str, b: &str, raw: Option<&str>, counter: &str, contract: &str) -> String {
    let raw = raw
        .map(|r| format!("    in  rst   : {r}\n"))
        .unwrap_or_default();
    let (qd, other, od) = if counter == "clk_a" {
        ("A", "clk_b", "B")
    } else {
        ("B", "clk_a", "A")
    };
    format!(
        "domain A {{ clock = posedge, reset = {a} }}\n\
         domain B {{ clock = posedge, reset = {b} }}\n\n\
         module Top {{\n    in  clk_a : clock @A\n    in  clk_b : clock @B\n{raw}    \
         in  d     : u2 @{od}\n    out qo    : u2 @{od}\n    out q     : u2 @{qd}\n\n    \
         reg({other}) r : u2 = 0\n    reg({counter}) c : u2 = 0\n    \
         on {other} {{\n        r <= d\n    }}\n    \
         on {counter} {{\n        if c != 2 {{\n            c <= c + 1\n        }}\n    }}\n    \
         qo = r\n    q = c\n\n    {contract}\n}}\n"
    )
}

const SYNC_HIGH: &str = "sync active_high";

#[test]
fn real_bug_581_an_unreachable_cover_on_the_second_clock_is_e5001() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("realbug");
    std::fs::copy(
        repo().join("tests/real_bugs/581_two_clock_reset_formal.volt"),
        dir.join("top.volt"),
    )
    .expect("kopya");
    let (code, err) = verify(&sby, &dir, "cover");
    assert_eq!(code, Some(6), "{err}");
    assert!(err.contains("E5001") && err.contains("Top.cov_0"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_shared_sync_reset_starts_the_counter_on_the_second_clock_from_reset() {
    // #581's smallest form: both domains on the automatic `rst`, the counter
    // on `clk_b`, which the 0.1.12 harness did not hold.
    check_counter("shared-b", |c| {
        two_clocks(SYNC_HIGH, SYNC_HIGH, None, "clk_b", c)
    });
}

#[test]
fn a_shared_sync_reset_starts_the_counter_on_the_top_clock_from_reset() {
    // The counter on `clk_a`, the clock whose reset 0.1.12 assumed: at time
    // step 0 alone, so the solver could release it before `clk_a` had an edge.
    check_counter("shared-a", |c| {
        two_clocks(SYNC_HIGH, SYNC_HIGH, None, "clk_a", c)
    });
}

#[test]
fn an_async_active_low_second_reset_is_assumed() {
    // B on `rst_n` (asynchronous, active low), a second automatic port that
    // 0.1.12 never assumed.
    check_counter("async-low", |c| {
        two_clocks(SYNC_HIGH, "async active_low", None, "clk_b", c)
    });
}

#[test]
fn two_sync_resets_of_opposite_polarity_wait_for_both_clocks() {
    // A on `rst` (sync, active high), B on `rst_n` (sync, active low): two
    // automatic ports. The contract is sampled on `clk_a`; were `rst` held
    // until an edge of `clk_a` and no longer, a sample right after it would
    // read `c` before `clk_b` had an edge, at its free start value.
    check_counter("sync-low", |c| {
        two_clocks(SYNC_HIGH, "sync active_low", None, "clk_b", c)
    });
}

#[test]
fn a_raw_reset_starts_both_synchronizers_from_reset() {
    // One raw port feeds both clocks: each domain resets from its own
    // synchronizer (`rst_sync_clk_b_stage1` for the counter), which 0.1.12
    // left free.
    check_counter("raw", |c| {
        two_clocks(
            SYNC_HIGH,
            SYNC_HIGH,
            Some("reset(sync, active_high)"),
            "clk_b",
            c,
        )
    });
}

#[test]
fn two_raw_ports_start_each_clock_from_its_own_reset() {
    // Separate raw ports: `rst_a` (sync, active high) for A, `rst_b` (async,
    // active low) for B, each through its own synchronizer.
    let design = |contract: &str| {
        format!(
            "domain A {{ clock = posedge, reset = sync active_high }}\n\
             domain B {{ clock = posedge, reset = async active_low }}\n\n\
             module Top {{\n    in  clk_a : clock @A\n    in  clk_b : clock @B\n    \
             in  rst_a : reset(sync, active_high) @A\n    in  rst_b : reset(async, active_low) @B\n    \
             in  d     : u2 @A\n    out qo    : u2 @A\n    out q     : u2 @B\n\n    \
             reg(clk_a) r : u2 = 0\n    reg(clk_b) c : u2 = 0\n    on clk_a {{\n        r <= d\n    }}\n    \
             on clk_b {{\n        if c != 2 {{\n            c <= c + 1\n        }}\n    }}\n    \
             qo = r\n    q = c\n\n    {contract}\n}}\n"
        )
    };
    check_counter("raw-two", design);
}

#[test]
fn three_clocks_start_every_counter_from_reset() {
    // Three domains, the counter on the third clock (negedge, sync active
    // high): its reset is the automatic `rst`, shared with A (W3010).
    let design = |contract: &str| {
        format!(
            "domain A {{ clock = posedge, reset = sync active_high }}\n\
             domain B {{ clock = posedge, reset = async active_low }}\n\
             domain C {{ clock = negedge, reset = sync active_high }}\n\n\
             module Top {{\n    in  clk_a : clock @A\n    in  clk_b : clock @B\n    in  clk_c : clock @C\n    \
             in  d     : u2 @A\n    in  e     : u2 @B\n    out qa    : u2 @A\n    out qb    : u2 @B\n    \
             out q     : u2 @C\n\n    reg(clk_a) ra : u2 = 0\n    reg(clk_b) rb : u2 = 0\n    \
             reg(clk_c) c  : u2 = 0\n    on clk_a {{\n        ra <= d\n    }}\n    \
             on clk_b {{\n        rb <= e\n    }}\n    \
             on clk_c {{\n        if c != 2 {{\n            c <= c + 1\n        }}\n    }}\n    \
             qa = ra\n    qb = rb\n    q = c\n\n    {contract}\n}}\n"
        )
    };
    check_counter("three", design);
}

#[test]
fn a_domain_without_reset_is_not_assumed() {
    // B has no reset: `c` starts from any value (the start of a reset-less
    // domain is the design's concern, F4b), so `q == 3` is reached at once
    // and the invariant `q != 3` fails. Before and after the fix alike.
    let design = |c: &str| two_clocks(SYNC_HIGH, "none", None, "clk_b", c);
    expect("noreset-cover", &design("cover: q == 3"), &[("cover", 0)]);
    expect("noreset-inv", &design("invariant: q != 3"), &[("bmc", 6)]);
}

#[test]
fn a_correct_invariant_is_not_proven_by_induction_with_free_clocks() {
    // `prove` (k-induction): the invariant is sampled on `clk_a`, the
    // counter runs on `clk_b`. An induction trace may start in any state
    // with `c == 3` (an unreachable one) and give `clk_a` no edge until its
    // last step, so every earlier check is vacuous: induction cannot close
    // and the result is E5002, not proven (exit 7). The base case starts
    // from reset and passes; 0.1.12 failed it (E5001, exit 6).
    expect(
        "prove",
        &two_clocks(SYNC_HIGH, SYNC_HIGH, None, "clk_b", "invariant: q != 3"),
        &[("prove", 7)],
    );
}

/// An AsyncFifo between `wclk` and `rclk` and a counter `c` on `rclk`
/// (`examples/hybrid_accel`'s shape: a module's own contracts next to a
/// dual-clock primitive). The primitive assumes no reset at any edge of
/// either clock ("no mid-trace reset"); with the reset held until each clock
/// has had an edge that assumption would contradict the hold at that edge, leave
/// the clocks without an edge and make every check vacuous.
fn fifo_top(contract: &str) -> String {
    format!(
        "domain W {{ clock = posedge, reset = sync active_high }}\n\
         domain R {{ clock = posedge, reset = sync active_high }}\n\n\
         module Top {{\n    in  wclk  : clock @W\n    in  rclk  : clock @R\n    \
         in  din   : u8 @W\n    in  push  : bool @W\n    in  pop   : bool @R\n    \
         out dout  : u8 @R\n    out full  : bool @W\n    out empty : bool @R\n    out q     : u2 @R\n\n    \
         let fifo = AsyncFifo<u8, 4> {{\n        wr_clk: wclk,\n        wr_data: din,\n        \
         wr_en: push,\n        rd_clk: rclk,\n        rd_en: pop,\n    }}\n    \
         full = fifo.wr_full\n    dout = fifo.rd_data\n    empty = fifo.rd_empty\n\n    \
         reg(rclk) c : u2 = 0\n    on rclk {{\n        if c != 2 {{\n            c <= c + 1\n        }}\n    }}\n    \
         q = c\n\n    {contract}\n}}\n"
    )
}

#[test]
fn a_dual_clock_primitive_and_the_hold_leave_the_clocks_free() {
    // By hand as in `check_counter`; the primitive's own contracts hold from
    // reset (its write and read pointers start equal), and its covers
    // `wr_full` and `rd_empty` are reached, so cover mode exits 0 when the
    // user cover is reachable.
    check_counter("fifo", fifo_top);
}
