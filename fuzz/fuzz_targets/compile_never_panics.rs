//! The whole compiler on one text input: parse, names, types, clock domains
//! and trust and timing, IR, SystemVerilog (ADR-0194 K2, #387, #459).
//!
//! The pipeline and the oracles are the ones the compiler's own tests use,
//! the same source files: `volt build`'s stages (`stages.rs`) on a unit
//! loaded without a file system, then `compile_oracles`. A finding panics
//! with the oracle's name, so libFuzzer writes the input as `crash-*`.
//!
//! The compiler runs on its own 64 MB stack, as `volt`'s `main` does
//! (`with_compiler_stack`, ADR-0080): libFuzzer's main thread has 8 MB and
//! would report an overflow no user can hit.
//!
//! Build with `-s none --features compile`: the target's dependencies are
//! optional, so the build of `parse_never_panics` does not grow, and
//! AddressSanitizer has no unsafe code to check here
//! (`fuzz-compile-nightly.yml` has the measurements).

#![no_main]

#[path = "../../crates/volt-driver/tests/compile_oracles/mod.rs"]
mod compile_oracles;
#[path = "../../crates/volt-driver/tests/const_shadow/mod.rs"]
mod const_shadow;
#[path = "../../crates/volt-driver/tests/ir_shadow/mod.rs"]
mod ir_shadow;
#[path = "../../crates/volt-driver/src/stages.rs"]
#[allow(dead_code)]
mod stages;

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use compile_oracles::{check_on_compiler_stack, Reached};
use libfuzzer_sys::fuzz_target;

// cargo-fuzz builds with debug assertions, which turn the overflow checks
// on; `--release` alone would let an overflow (#759) wrap unseen.
#[cfg(not(debug_assertions))]
compile_error!("compile_never_panics needs overflow checks: do not pass cargo-fuzz -O");

/// Inputs run, and those that reached each stage without an error.
static RUNS: AtomicU64 = AtomicU64::new(0);
static REACHED: [(Reached, &str, AtomicU64); 5] = [
    (Reached::Parse, "parse", AtomicU64::new(0)),
    (Reached::Resolve, "resolve", AtomicU64::new(0)),
    (Reached::Type, "type", AtomicU64::new(0)),
    (Reached::Semantic, "semantic", AtomicU64::new(0)),
    (Reached::Emit, "emit", AtomicU64::new(0)),
];
/// Those whose SystemVerilog was short enough for the second emission, the
/// shadows and the IR (`compile_oracles::SECOND_PASS_MAX_SV`).
static SECOND_PASS: AtomicU64 = AtomicU64::new(0);
/// Those left after the parse because their loops unroll too far (#782,
/// `compile_oracles::unrolled`). The night is red above 1 % of the runs.
static SKIPPED: AtomicU64 = AtomicU64::new(0);
/// Those with a constant the emitter folds and the checked table has no
/// value for (#790, `compile_oracles::table_gap`): counted, not a finding.
static UNRECORDED: AtomicU64 = AtomicU64::new(0);
/// The log says how deep the inputs get every this many runs
/// (`scripts/ci/fuzz_health.py` reads the last such line).
const REPORT_EVERY: u64 = 4096;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        count(Reached::Nothing);
        return;
    };
    let report = check_on_compiler_stack(text);
    if report.second_pass {
        SECOND_PASS.fetch_add(1, Relaxed);
    }
    if report.skipped {
        SKIPPED.fetch_add(1, Relaxed);
    }
    if report.unrecorded > 0 {
        UNRECORDED.fetch_add(1, Relaxed);
    }
    count(report.reached);
    if !report.findings.is_empty() {
        let lines: Vec<String> = report.findings.iter().map(ToString::to_string).collect();
        panic!("{} finding(s):\n{}", lines.len(), lines.join("\n"));
    }
});

fn count(reached: Reached) {
    for (stage, _, n) in &REACHED {
        if reached >= *stage {
            n.fetch_add(1, Relaxed);
        }
    }
    let runs = RUNS.fetch_add(1, Relaxed) + 1;
    if runs % REPORT_EVERY == 0 {
        let stages: Vec<String> = REACHED
            .iter()
            .map(|(_, name, n)| format!("{name} {}", n.load(Relaxed)))
            .collect();
        eprintln!(
            "STAGES: runs {runs} {} second {} skipped {} unrecorded {}",
            stages.join(" "),
            SECOND_PASS.load(Relaxed),
            SKIPPED.load(Relaxed),
            UNRECORDED.load(Relaxed)
        );
    }
}
