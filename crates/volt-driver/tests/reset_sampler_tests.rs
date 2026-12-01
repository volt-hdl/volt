//! #531, #512, #521 (ADR-0156): which clocks sample an automatic reset
//! port, and a raw reset chain on a clock without an edge.
//!
//! Expected codes are from the specification, by hand:
//! docs/spec/domain-inference.md K8c names the clocks that sample an
//! automatic reset port: the clock ports that can drive a flip-flop (`on`,
//! `reg(clk)`, a binding that carries the reset, `sync(_, clk)`, and the
//! capture clock of a `sync()` source, ADR-0153). A clock that appears
//! only in an annotation (`@b_clk`) or only as the value assigned to a
//! clock output port drives no flip-flop; a clock of `clock = none`
//! drives none either (E3016, ADR-0098). Two clock domains on one
//! automatic port: async E3003, sync W3010 (ADR-0065 R5, R5'). A raw reset
//! gets a release chain of two flip-flops on every clock whose chain is
//! used (ADR-0065 sec. 2, ADR-0072): on a clock without an edge, E3016.
//!
//! The designs are the measurements of the decision document for v0.1.10
//! (d01, d03, d08, d15-d19, b08, b17). Before the fix: d16 had W3009 only,
//! d18 and d19 nothing, d01 and d08 E3003, d03 and b17 W3010, b08 exit 101.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("volt-531-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dizini");
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One diagnostic of `volt check --format json`.
#[derive(Debug)]
struct Diag {
    code: String,
    message: String,
    help: String,
    /// Line of the primary span.
    line: u64,
}

/// `volt <cmd> --format json` on `src`: exit code and diagnostics.
fn run(tag: &str, cmd: &str, src: &str) -> (i32, Vec<Diag>) {
    let dir = Dir::new(tag);
    std::fs::write(dir.0.join("top.volt"), src).expect("kaynak yazılmalı");
    let mut c = Command::new(env!("CARGO_BIN_EXE_volt"));
    c.args(["--lang", "en", cmd, "--format", "json", "--color", "never"]);
    if cmd == "build" {
        c.arg("--target-dir").arg(dir.0.join("build"));
    }
    let out = c
        .arg("top.volt")
        .current_dir(&dir.0)
        .env_remove("VOLT_MANIFEST_DIR")
        .output()
        .expect("volt çalışmalı");
    let code = out.status.code().unwrap_or(-1);
    let text = String::from_utf8_lossy(&out.stdout);
    let env: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "{tag}: json bekleniyordu ({e}), çıkış {code}:\n{text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    let diags = env["diagnostics"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|d| Diag {
            code: d["code"].as_str().unwrap_or_default().to_string(),
            message: d["message"].as_str().unwrap_or_default().to_string(),
            help: d["help"].as_str().unwrap_or_default().to_string(),
            line: d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .and_then(|s| s["start"]["line"].as_u64())
                .unwrap_or(0),
        })
        .collect();
    (code, diags)
}

fn check(tag: &str, src: &str) -> (i32, Vec<Diag>) {
    run(tag, "check", src)
}

fn codes(d: &[Diag]) -> Vec<&str> {
    let mut c: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
    c.sort_unstable();
    c
}

const ASYNC: &str =
    "domain A { clock = posedge, reset = async active_high, frequency = 100.mhz }\n\
                     domain B { clock = posedge, reset = async active_high, frequency = 50.mhz }\n";
const SYNC: &str = "domain A { clock = posedge, reset = sync active_high, frequency = 100.mhz }\n\
                    domain B { clock = posedge, reset = sync active_high, frequency = 50.mhz }\n";

/// d16: `in d : bool @A`, `q = sync(d, b_clk)`, the capture clock clocks
/// nothing else. (`_a_clk`: the false W1001 of #478 stays out of the set.)
const D16_BODY: &str = concat!(
    "pub module Top {\n",
    "    in  _a_clk : clock @A\n",
    "    in  b_clk  : clock @B\n",
    "    in  d      : bool @A\n",
    "    out q      : bool @B\n",
    "    q = sync(d, b_clk)\n",
    "}\n",
);

#[test]
fn capture_clock_and_stages_on_one_async_automatic_reset_are_e3003() {
    let (code, d) = check("d16", &format!("{ASYNC}{D16_BODY}"));
    assert_eq!(codes(&d), ["E3003"], "{d:#?}");
    assert_eq!(code, 1);
    assert_eq!(
        d[0].message,
        "asynchronous reset 'rst' is shared by 2 clock domains without synchronization"
    );
}

#[test]
fn capture_clock_and_stages_on_one_sync_automatic_reset_are_w3010() {
    let (code, d) = check("d18", &format!("{SYNC}{D16_BODY}"));
    assert_eq!(codes(&d), ["W3010"], "{d:#?}");
    assert_eq!(code, 0);
    assert!(
        d[0].message.contains("('_a_clk', 'b_clk')"),
        "{}",
        d[0].message
    );
}

/// The help of R5 (a raw reset port) gives each clock its own chain: clean.
#[test]
fn capture_clock_with_a_raw_reset_port_is_clean() {
    let body = D16_BODY.replace(
        "    in  d      : bool @A\n",
        "    in  ext_rst : reset(async, active_high)\n    in  d      : bool @A\n",
    );
    assert_ne!(body, D16_BODY);
    let (code, d) = check("d14", &format!("{ASYNC}{body}"));
    assert_eq!(codes(&d), Vec::<&str>::new(), "{d:#?}");
    assert_eq!(code, 0);
}

/// d19: the same in a child; the parent has a raw reset, the child's
/// automatic port samples on its capture clock `ca` and on `cb`.
#[test]
fn capture_clock_in_a_child_is_e3003_in_the_child() {
    let src = format!(
        "{ASYNC}module Child {{\n    in  _ca : clock @A\n    in  cb  : clock @B\n\
         in  d   : bool @A\n    out q   : bool @B\n    q = sync(d, cb)\n}}\n\
         pub module Top {{\n    in  ext_rst : reset(async, active_high)\n\
         in  a_clk : clock @A\n    in  b_clk : clock @B\n    in  d     : bool @A\n\
         out q     : bool @B\n    let c = Child {{ _ca: a_clk, cb: b_clk, d: d }}\n    q = c.q\n}}\n"
    );
    let (_, d) = check("d19", &src);
    assert_eq!(codes(&d), ["E3003"], "{d:#?}");
    // Child's ports are on lines 4-5: the diagnostic is in Child.
    assert!((3..=9).contains(&d[0].line), "{d:#?}");
}

/// d15 (`@a_clk` annotation) and d17 (`on a_clk` as well): E3003 stays.
#[test]
fn capture_by_clock_port_annotation_and_a_register_stay_e3003() {
    let d15 = format!(
        "{ASYNC}pub module Top {{\n    in  a_clk : clock @A\n    in  b_clk : clock @B\n\
         in  d     : bool @a_clk\n    out q     : bool @B\n    q = sync(d, b_clk)\n}}\n"
    );
    let d17 = format!(
        "{ASYNC}pub module Top {{\n    in  a_clk : clock @A\n    in  b_clk : clock @B\n\
         in  d     : bool @A\n    out q     : bool @B\n    out out_r : bool @A\n\
         q = sync(d, b_clk)\n    reg r : bool = false\n    on a_clk {{ r <= d }}\n    out_r = r\n}}\n"
    );
    for (tag, src) in [("d15", d15), ("d17", d17)] {
        let (_, d) = check(tag, &src);
        assert_eq!(codes(&d), ["E3003"], "{tag}: {d:#?}");
    }
}

/// #512: `b_clk` assigned to a clock output (d01) or named only in an
/// annotation (d08) drives no flip-flop: one sampler, no E3003; the root
/// assumption W3009 names the clock the registers run on.
#[test]
fn clock_assigned_to_a_clock_output_or_only_annotated_samples_no_reset() {
    let d01 = format!(
        "{ASYNC}pub module Top {{\n    in  a_clk : clock @A\n    in  b_clk : clock @B\n\
         out co    : clock @B\n    in  d     : u8 @A\n    out q     : u8 @A\n\
         co = b_clk\n    reg r : u8 = 0\n    on a_clk {{ r <= d }}\n    q = r\n}}\n"
    );
    let d08 = format!(
        "{ASYNC}pub module Top {{\n    in  a_clk : clock @A\n    in  b_clk : clock @B\n\
         in  d     : u8 @A\n    in  x     : bool @b_clk\n    out y     : bool @b_clk\n\
         out q     : u8 @A\n    y = x\n    reg r : u8 = 0\n    on a_clk {{ r <= d }}\n    q = r\n}}\n"
    );
    for (tag, src) in [("d01", d01), ("d08", d08)] {
        let (code, d) = check(tag, &src);
        assert_eq!(codes(&d), ["W3009"], "{tag}: {d:#?}");
        assert_eq!(code, 0, "{tag}");
        assert!(d[0].message.ends_with("'a_clk'"), "{tag}: {}", d[0].message);
    }
    // d03: d01 with sync resets, no W3010.
    let d03 = format!(
        "{SYNC}pub module Top {{\n    in  a_clk : clock @A\n    in  b_clk : clock @B\n\
         out co    : clock @B\n    in  d     : u8 @A\n    out q     : u8 @A\n\
         co = b_clk\n    reg r : u8 = 0\n    on a_clk {{ r <= d }}\n    q = r\n}}\n"
    );
    let (code, d) = check("d03", &d03);
    assert_eq!(codes(&d), Vec::<&str>::new(), "d03: {d:#?}");
    assert_eq!(code, 0);
}

/// b17: the clock of `clock = none` drives no flip-flop, so it samples no
/// reset: no W3010 (the child's `pclk` stays unused, W1001).
#[test]
fn edgeless_clock_samples_no_reset() {
    let src = "domain Pad { clock = none, frequency = 10.mhz }\n\
               domain B   { clock = posedge, reset = sync active_high, frequency = 50.mhz }\n\
               module Debounce {\n    in  pclk : clock @Pad\n    in  bclk : clock @B\n\
               in  btn  : bool @Pad\n    out q    : bool @B\n    let b0 = btn\n\
               let s = sync(b0, bclk)\n    reg r : bool = false\n    on bclk { r <= s }\n    q = r\n}\n\
               pub module Top {\n    in  pad_clk : clock @Pad\n    in  b_clk   : clock @B\n\
               in  btn     : bool @Pad\n    out q       : bool @B\n\
               let d = Debounce { pclk: pad_clk, bclk: b_clk, btn: btn }\n    q = d.q\n}\n";
    let (code, d) = check("b17", src);
    assert_eq!(codes(&d), ["W1001"], "{d:#?}");
    assert_eq!(code, 0);
}

/// b08 and its forms (b01, b10, b13): E3016 in place of exit 101, in
/// `volt check` and `volt build`; the help's `reset = none` compiles clean.
const B08: &str = "domain N { clock = none }\n\
                   module Child {\n    in  _nc : clock @N\n}\n\
                   module Top {\n    in  rst  : reset\n    in  nclk : clock @N\n\
                   let c = Child { _nc: nclk }\n}\n";

#[test]
fn raw_reset_chain_on_an_edgeless_clock_is_e3016() {
    for cmd in ["check", "build"] {
        let (code, d) = run(&format!("b08{cmd}"), cmd, B08);
        assert_eq!(codes(&d), ["E3016"], "{cmd}: {d:#?}");
        assert_eq!(code, 1, "{cmd}");
        assert_eq!(
            d[0].message,
            "raw reset 'rst' would be released on clock 'nclk' of domain 'N', which has no clock edge"
        );
        assert!(
            d[0].help.starts_with("add 'reset = none' to domain N:"),
            "{}",
            d[0].help
        );
    }
}

/// Both codes of the E3016 help (ADR-0125 sec. 4): `reset = none`, and
/// the alternative edge (`clock = posedge`), each compile clean.
#[test]
fn reset_none_from_the_e3016_help_compiles_clean() {
    for (tag, fixed) in [
        ("b14", "domain N { clock = none, reset = none }"),
        ("edge", "domain N { clock = posedge }"),
    ] {
        let src = B08.replace("domain N { clock = none }", fixed);
        assert_ne!(src, B08);
        for cmd in ["check", "build"] {
            let (code, d) = run(&format!("{tag}{cmd}"), cmd, &src);
            assert_eq!(codes(&d), Vec::<&str>::new(), "{tag} {cmd}: {d:#?}");
            assert_eq!(code, 0, "{tag} {cmd}");
        }
    }
}

/// The other crash forms of the measurements: an async raw reset and a
/// matching async domain (b10), a written reset field (the help replaces
/// it), and two levels (b13: the raw reset in a middle module).
#[test]
fn raw_reset_chain_forms_are_e3016_and_their_help_compiles() {
    let b10 = "domain N { clock = none, reset = async active_high }\n\
               module Child {\n    in  _nc : clock @N\n}\n\
               module Top {\n    in  rst  : reset(async, active_high)\n    in  nclk : clock @N\n\
               let c = Child { _nc: nclk }\n}\n";
    let b13 = "domain N { clock = none }\n\
               module Leaf {\n    in  _nc : clock @N\n}\n\
               module Mid {\n    in  rst : reset\n    in  nc  : clock @N\n\
               let l = Leaf { _nc: nc }\n}\n\
               module Top {\n    in  rst  : reset\n    in  nclk : clock @N\n\
               let m = Mid { rst: rst, nc: nclk }\n}\n";
    for (tag, src, field) in [("b10", b10, "reset = async active_high"), ("b13", b13, "")] {
        let (code, d) = check(tag, src);
        assert_eq!(codes(&d), ["E3016"], "{tag}: {d:#?}");
        assert_eq!(code, 1, "{tag}");
        let want = if field.is_empty() {
            "add 'reset = none' to domain N:".to_string()
        } else {
            "set 'reset = none' in domain N, in place of its reset setting:".to_string()
        };
        assert!(d[0].help.starts_with(&want), "{tag}: {}", d[0].help);
        let fixed = if field.is_empty() {
            src.replace(
                "domain N { clock = none }",
                "domain N { clock = none, reset = none }",
            )
        } else {
            src.replace(field, "reset = none")
        };
        let (code, d) = check(&format!("{tag}fix"), &fixed);
        assert_eq!(codes(&d), Vec::<&str>::new(), "{tag} fixed: {d:#?}");
        assert_eq!(code, 0, "{tag} fixed");
    }
}

/// A raw reset whose chain on the edgeless clock is not used (b09: no
/// child) produces no chain and no diagnostic, as before.
#[test]
fn unused_raw_reset_chain_on_an_edgeless_clock_stays_clean() {
    let src = "domain N { clock = none }\n\
               module Top {\n    in  rst  : reset\n    in  _nclk : clock @N\n}\n";
    let (code, d) = check("b09", src);
    assert_eq!(codes(&d), Vec::<&str>::new(), "{d:#?}");
    assert_eq!(code, 0);
}

/// pass/13, pass/148 and parity/p24 were the #531 form with sync resets
/// (ADR-0156): their raw reset port (added by the fix) removed, each gets
/// W3010 for its capture clock and its destination clock.
#[test]
fn corpus_files_without_their_raw_reset_get_w3010() {
    for (rel, line, clocks) in [
        (
            "tests/ui/pass/13_cdc_correct_bridge.volt",
            "    in  ext_rst   : reset(sync, active_high)\n",
            "('fast_clk', 'slow_clk')",
        ),
        (
            "tests/ui/pass/148_clockless_child_annotated_output.volt",
            "    in  ext_rst   : reset(sync, active_high)\n",
            "('fast_clk', '_slow_clk')",
        ),
        (
            "tests/fixtures/parity/p24_sync_src_width.volt",
            "    in  ext_rst : reset(sync, active_high)\n",
            "('ca', 'cb')",
        ),
    ] {
        let text = std::fs::read_to_string(root().join(rel)).expect("dosya");
        let text = text.replace("\r\n", "\n");
        assert_eq!(text.matches(line).count(), 1, "{rel}: ham reset satırı");
        let (_, clean) = check("now", &text);
        assert!(clean.iter().all(|d| d.code != "W3010"), "{rel}: {clean:#?}");
        let (code, d) = check("old", &text.replace(line, ""));
        let w: Vec<&Diag> = d.iter().filter(|d| d.code == "W3010").collect();
        assert_eq!(w.len(), 1, "{rel}: {d:#?}");
        assert!(w[0].message.contains(clocks), "{rel}: {}", w[0].message);
        assert_eq!(code, 0, "{rel}");
    }
}

/// The (clock, reset condition) of the `always_ff` block that assigns
/// `reg` in `sv`.
fn flop_of(sv: &str, reg: &str) -> (String, String) {
    let (mut clock, mut cond) = (String::new(), String::new());
    for line in sv.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("always_ff @(") {
            clock = rest.split_whitespace().nth(1).unwrap_or("").into();
            clock = clock.trim_end_matches(')').into();
            cond.clear();
        } else if let Some(rest) = t.strip_prefix("if (") {
            if cond.is_empty() {
                cond = rest.split(')').next().unwrap_or("").into();
            }
        } else if t.starts_with(&format!("{reg} <=")) {
            return (clock, cond);
        }
    }
    panic!("'{reg}' yok:\n{sv}")
}

/// The fixed files: with the raw reset port, the capture register runs on
/// its clock and is released by that clock's chain, the first stage by the
/// destination clock's chain. The names are the forms ADR-0065 sec. 2
/// (`rst_sync_<clock>_stage<i>`, the last stage resets the domain) and
/// ADR-0054 (`sync_<x>_src`, `sync_<x>_stage<i>`) define.
#[test]
fn fixed_corpus_files_release_each_clock_by_its_own_chain() {
    for (rel, module, src, capture, dest) in [
        (
            "tests/ui/pass/13_cdc_correct_bridge.volt",
            "CdcBridge",
            "fast_flag",
            "fast_clk",
            "slow_clk",
        ),
        (
            "tests/ui/pass/148_clockless_child_annotated_output.volt",
            "Top",
            "slow_flag",
            "_slow_clk",
            "fast_clk",
        ),
        (
            "tests/fixtures/parity/p24_sync_src_width.volt",
            "M",
            "x",
            "ca",
            "cb",
        ),
    ] {
        let dir = Dir::new("own-chain");
        let out = Command::new(env!("CARGO_BIN_EXE_volt"))
            .args(["--lang", "en", "build", "--color", "never", "--target-dir"])
            .arg(dir.0.join("build"))
            .arg(root().join(rel))
            .current_dir(&dir.0)
            .env_remove("VOLT_MANIFEST_DIR")
            .output()
            .expect("volt çalışmalı");
        assert!(
            out.status.success(),
            "{rel}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let sv = std::fs::read_to_string(dir.0.join("build/rtl").join(format!("{module}.sv")))
            .expect("SV okunmalı");
        assert_eq!(
            flop_of(&sv, &format!("sync_{src}_src")),
            (capture.to_string(), format!("rst_sync_{capture}_stage1")),
            "{rel}"
        );
        assert_eq!(
            flop_of(&sv, &format!("sync_{src}_stage0")),
            (dest.to_string(), format!("rst_sync_{dest}_stage1")),
            "{rel}"
        );
        assert!(
            !sv.contains("input  logic rst"),
            "{rel}: otomatik reset portu kalmamalı"
        );
    }
}

/// A clock that only samples the contracts (the module's first clock port,
/// ADR-0098 addendum 2) drives no flip-flop: SVA reads the reset in
/// `disable iff`, asynchronously. It samples no reset: no W3010, as before.
#[test]
fn contract_clock_alone_samples_no_reset() {
    let src = format!(
        "{SYNC}pub module Top {{\n    in  _ca : clock @A\n    in  cb  : clock @B\n\
         in  d   : u8 @B\n    out q   : u8 @B\n    reg r : u8 = 0\n    on cb {{ r <= d }}\n\
         q = r\n    assert: d == d\n}}\n"
    );
    let (code, d) = check("contract", &src);
    assert_eq!(codes(&d), Vec::<&str>::new(), "{d:#?}");
    assert_eq!(code, 0);
}
