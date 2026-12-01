//! #372, #421 (ADR-0153): the source clock of a `sync()` in the constraint
//! files, and the capture register of a port source, come from the
//! source's clock domain as domain inference gives it
//! (docs/spec/domain-inference.md K1, K5, K8; ADR-0150).
//!
//! Expected lines are from ADR-0065 sec. 4.2, by hand: in the targeted
//! `.xdc` the path into a synchronizer's first stage is `set_max_delay
//! -datapath_only T` with T the period of the source clock; the generic
//! `.sdc` writes `set_false_path` for the same path. `-from` names the
//! capture register of a port source (ADR-0054, `sync_<x>_src`), the
//! register itself for a register source, and the source clock for any
//! other source. The bridge comment names both clocks. Domain A is
//! 100 MHz (T = 10.000 ns), B 50 MHz.
//!
//! Before the fix, these bridges had `?` as their source clock (the
//! register on `c1`: c1, a clock without a frequency) and `set_false_path`
//! in the `.xdc`; the port annotated `@a_clk` had no capture register.

mod tools;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("volt-372-{tag}-{}", std::process::id()));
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

/// `volt build --emit=sdc,xdc <rel>` into `dir/build`: stderr, and the
/// `.sdc` / `.xdc` of `module`.
struct Built {
    stderr: String,
    sdc: String,
    xdc: String,
}

fn build(dir: &Dir, rel: &str, module: &str) -> Built {
    let target = dir.0.join("build");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args([
            "--lang",
            "en",
            "build",
            "--color",
            "never",
            "--emit=sdc,xdc",
        ])
        .arg("--target-dir")
        .arg(&target)
        .arg(root().join(rel))
        .current_dir(&dir.0)
        .env_remove("VOLT_MANIFEST_DIR")
        .output()
        .expect("volt çalışmalı");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{rel}: {stderr}");
    let read = |ext: &str| {
        let p = target.join("constraints").join(format!("{module}.{ext}"));
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{} okunmalı: {e}", p.display()))
    };
    Built {
        sdc: read("sdc"),
        xdc: read("xdc"),
        stderr,
    }
}

/// A bridge's comment line (`# sync 'sync_x': a -> b`) and its first rule
/// line (the next line that is not a comment).
fn bridge<'a>(text: &'a str, name: &str) -> (&'a str, &'a str) {
    let head = format!("# sync '{name}': ");
    let mut lines = text.lines().skip_while(|l| !l.starts_with(&head));
    let comment = lines
        .next()
        .unwrap_or_else(|| panic!("'{name}' köprüsü yok:\n{text}"));
    let rule = lines
        .find(|l| !l.starts_with('#'))
        .unwrap_or_else(|| panic!("'{name}' köprüsünün kuralı yok:\n{text}"));
    (comment, rule)
}

/// The two lines ADR-0065 sec. 4.2 gives a bridge from `from_clock` (period
/// `t`) into `to_clock`, in both dialects: `from` is the `-from` object.
fn assert_bounded(b: &Built, name: &str, clocks: (&str, &str), t: &str, from: &str) {
    let comment = format!("# sync '{name}': {} -> {}", clocks.0, clocks.1);
    let to = format!("-to [get_cells {{{name}_stage0_reg*}}]");
    let xdc = format!("set_max_delay -datapath_only {t} -from {from} {to}");
    let sdc = format!("set_false_path -from {from} {to}");
    for (dialect, text, rule) in [("xdc", &b.xdc, &xdc), ("sdc", &b.sdc, &sdc)] {
        let (c, r) = bridge(text, name);
        assert_eq!(c, comment, "{dialect} '{name}':\n{text}");
        assert_eq!(r, rule.as_str(), "{dialect} '{name}':\n{text}");
    }
}

#[test]
fn issue_372_sources_behind_nine_lets_an_instance_output_and_a_wire_are_bounded() {
    let dir = Dir::new("rb372");
    let b = build(
        &dir,
        "tests/real_bugs/372_sync_source_clock.volt",
        "SyncSourceClock",
    );
    let from = "[get_clocks a_clk]";
    for name in ["sync_l9", "sync_so", "sync_w"] {
        assert_bounded(&b, name, ("a_clk", "b_clk"), "10.000", from);
    }
}

#[test]
fn issue_421_port_annotated_with_a_clock_port_is_captured_and_bounded() {
    let dir = Dir::new("rb421");
    let b = build(
        &dir,
        "tests/real_bugs/421_clock_port_annotation.volt",
        "ClockPortAnnotation",
    );
    // ADR-0054: the port is captured in its own clock; the constraint
    // starts at that capture register.
    let from = "[get_cells {sync_d_src_reg*}]";
    assert_bounded(&b, "sync_d", ("a_clk", "b_clk"), "10.000", from);
    let sv = std::fs::read_to_string(dir.0.join("build/rtl/ClockPortAnnotation.sv"))
        .expect("SV okunmalı");
    assert!(sv.contains("sync_d_src"), "yakalama register'ı yok:\n{sv}");
}

#[test]
fn clock_port_annotated_with_a_clock_port_gets_create_clock_and_no_w0022() {
    // A comment on #421: the child Ticks' `in c1 : clock @c0` is in c0's domain A
    // (K1, ADR-0150), whose 100 MHz gives c1 a 10 ns create_clock.
    let dir = Dir::new("e1");
    let b = build(
        &dir,
        "tests/real_bugs/421_clock_port_annotation.volt",
        "Ticks",
    );
    let line = "create_clock -name c1 -period 10.000 [get_ports c1]";
    for (dialect, text) in [("sdc", &b.sdc), ("xdc", &b.xdc)] {
        assert!(text.contains(line), "{dialect}:\n{text}");
        assert!(!text.contains("W0022"), "{dialect}:\n{text}");
    }
    assert!(!b.stderr.contains("W0022"), "{}", b.stderr);
}

#[test]
fn every_source_form_of_fixture_172_names_both_clocks() {
    let dir = Dir::new("ui172");
    let b = build(
        &dir,
        "tests/ui/pass/172_sync_source_clock_forms.volt",
        "SyncSourceForms",
    );
    let clocks = ("a_clk", "b_clk");
    for name in ["sync_l9", "sync_so", "sync_w", "sync_dl"] {
        assert_bounded(&b, name, clocks, "10.000", "[get_clocks a_clk]");
    }
    assert_bounded(
        &b,
        "sync_d",
        clocks,
        "10.000",
        "[get_cells {sync_d_src_reg*}]",
    );
    // A register on c1 (`@a_clk`, domain A): `-from` is the register; the
    // comment names domain A by its first clock port.
    assert_bounded(&b, "sync_q_r", clocks, "10.000", "[get_cells {q_r_reg*}]");
    let line = "create_clock -name c1 -period 10.000 [get_ports c1]";
    assert!(b.xdc.contains(line), "{}", b.xdc);
    assert!(!b.stderr.contains("W0022"), "{}", b.stderr);
}

#[test]
fn struct_literal_instance_and_fifo_sources_of_162_are_bounded() {
    // The six bridges of 162 the shallow trace missed: a struct literal
    // let, a child instance's output and a FIFO's data output, one bridge
    // per field (ADR-0077 Karar 5 rule 12). Domain Fast is 100 MHz.
    let dir = Dir::new("ui162");
    let b = build(
        &dir,
        "tests/ui/pass/162_sync_struct_value_sources.volt",
        "SyncStructSources",
    );
    for src in ["lit", "inst", "popped"] {
        for field in ["a", "b"] {
            let name = format!("sync_{src}_{field}");
            assert_bounded(&b, &name, ("fclk", "sclk"), "10.000", "[get_clocks fclk]");
        }
    }
    // A struct constant has no clock: the false path is the right
    // constraint and the comment says the source clock is unknown.
    for field in ["a", "b"] {
        let name = format!("sync_c_{field}");
        let (comment, rule) = bridge(&b.xdc, &name);
        assert_eq!(comment, format!("# sync '{name}': ? -> sclk"));
        assert_eq!(
            rule,
            format!("set_false_path -to [get_cells {{{name}_stage0_reg*}}]")
        );
    }
}

/// The flattened netlist of `top`: for each `$dff`, (CLK bit, D bits, Q
/// bits), and the bits of each port. `None` without Yosys.
#[allow(clippy::type_complexity)]
fn netlist(
    dir: &Dir,
    top: &str,
) -> Option<(
    Vec<(String, Vec<String>, Vec<String>)>,
    HashMap<String, Vec<String>>,
)> {
    let yosys = tools::require(tools::Tool::Yosys)?;
    let rtl = dir.0.join("build").join("rtl");
    let mut files: Vec<String> = std::fs::read_dir(&rtl)
        .expect("rtl")
        .map(|e| e.expect("girdi").path())
        .filter(|p| p.extension().is_some_and(|x| x == "sv"))
        .map(|p| format!("\"{}\"", p.display()))
        .collect();
    files.sort();
    let json = dir.0.join("top.json");
    let script = format!(
        "read_verilog -sv {}; hierarchy -check -top {top}; proc; flatten; opt_clean; write_json \"{}\"",
        files.join(" "),
        json.display()
    );
    let out = Command::new(&yosys)
        .args(["-q", "-p", &script])
        .output()
        .expect("yosys çalışmalı");
    assert!(
        out.status.success(),
        "yosys başarısız:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let net: Value =
        serde_json::from_slice(&std::fs::read(&json).expect("json")).expect("geçerli json");
    let m = &net["modules"][top];
    let bits = |v: &Value| -> Vec<String> {
        v.as_array()
            .expect("bit dizisi")
            .iter()
            .map(Value::to_string)
            .collect()
    };
    let flops = m["cells"]
        .as_object()
        .expect("hücreler")
        .values()
        .filter(|c| c["type"] == "$dff")
        .map(|c| {
            let k = &c["connections"];
            let clk = bits(&k["CLK"]).pop().expect("CLK");
            (clk, bits(&k["D"]), bits(&k["Q"]))
        })
        .collect();
    let ports = m["ports"]
        .as_object()
        .expect("portlar")
        .iter()
        .map(|(n, p)| (n.clone(), bits(&p["bits"])))
        .collect();
    Some((flops, ports))
}

/// In the netlist of `top`, the port `d` feeds one flop, on a_clk, and
/// that flop feeds one flop, on b_clk (the first stage). Without Yosys,
/// nothing.
fn assert_d_captured_on_a_clk_then_b_clk(dir: &Dir, top: &str) {
    let Some((flops, ports)) = netlist(dir, top) else {
        return;
    };
    let port = |n: &str| ports[n][0].clone();
    let (d, a_clk, b_clk) = (port("d"), port("a_clk"), port("b_clk"));
    let readers: Vec<_> = flops.iter().filter(|f| f.1.contains(&d)).collect();
    assert_eq!(readers.len(), 1, "{top}: d'yi okuyan flop'lar: {readers:?}");
    let capture = readers[0];
    assert_eq!(
        capture.0, a_clk,
        "{top}: d a_clk'te yakalanmalı: {capture:?}"
    );
    let q = &capture.2[0];
    let next: Vec<_> = flops.iter().filter(|f| f.1.contains(q)).collect();
    assert_eq!(next.len(), 1, "{top}: yakalamayı okuyan flop'lar: {next:?}");
    assert_eq!(
        next[0].0, b_clk,
        "{top}: ilk aşama b_clk'te olmalı: {next:?}"
    );
}

#[test]
fn port_annotated_with_a_clock_port_is_sampled_in_its_clock_then_in_the_destination() {
    // ADR-0054: a sync() source port from another domain is captured in
    // the clock of its own domain, then synchronized. 0.1.8 sampled `d`
    // on b_clk.
    let dir = Dir::new("rb421-net");
    build(
        &dir,
        "tests/real_bugs/421_clock_port_annotation.volt",
        "ClockPortAnnotation",
    );
    assert_d_captured_on_a_clk_then_b_clk(&dir, "ClockPortAnnotation");
}

#[test]
fn capture_follows_the_named_clock_port_when_another_clock_comes_first() {
    // K1 + ADR-0150: `d : bool @a_clk` is in a_clk's domain A whatever the
    // order of the clock ports. Here the destination b_clk (domain B) is
    // declared first: the annotation chain must follow the port named
    // a_clk, not the first clock port, or `d` would be read as a B signal
    // and get no capture register (ADR-0054). The constraint files name
    // `sync_d_src`, so the SV must declare it (ADR-0054 names it
    // `sync_<x>_src`), and the netlist samples `d` on a_clk.
    let dir = Dir::new("order");
    let src = dir.0.join("clock_order.volt");
    std::fs::write(
        &src,
        "domain A { clock = posedge, reset = none, frequency = 100.mhz, }
         domain B { clock = posedge, reset = none, frequency = 50.mhz, }
         pub module ClockOrder {
             in  b_clk : clock @B
             in  a_clk : clock @A
             in  d     : bool  @a_clk
             out y     : bool  @B
             y = sync(d, b_clk)
         }
",
    )
    .expect("tasarım");
    let b = build(&dir, src.to_str().expect("yol"), "ClockOrder");
    let from = "[get_cells {sync_d_src_reg*}]";
    assert_bounded(&b, "sync_d", ("a_clk", "b_clk"), "10.000", from);
    let sv = std::fs::read_to_string(dir.0.join("build/rtl/ClockOrder.sv")).expect("SV okunmalı");
    assert!(
        sv.contains("sync_d_src <= d;"),
        "yakalama register'ı yok:
{sv}"
    );
    assert_d_captured_on_a_clk_then_b_clk(&dir, "ClockOrder");
}

/// `volt check --format json`: (code, primary line, message) of each
/// diagnostic.
fn check(rel: &str) -> Vec<(String, u64, String)> {
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args(["--lang", "en", "check", "--format", "json"])
        .arg(root().join(rel))
        .env_remove("VOLT_MANIFEST_DIR")
        .output()
        .expect("volt çalışmalı");
    let json: Value = serde_json::from_slice(&out.stdout).expect("JSON");
    json["diagnostics"]
        .as_array()
        .expect("dizi")
        .iter()
        .map(|d| {
            let line = d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .and_then(|s| s["start"]["line"].as_u64())
                .unwrap_or(0);
            let msg = d["message"].as_str().unwrap_or_default().to_string();
            (
                d["code"].as_str().unwrap_or_default().to_string(),
                line,
                msg,
            )
        })
        .collect()
}

#[test]
fn both_spellings_of_an_edgeless_source_domain_are_e3016_at_the_capture() {
    // ADR-0098 eki 2 + ADR-0054: a port source from an edgeless domain is
    // captured on that domain's clock, a flip-flop without an edge: E3016.
    // `@Async` (207) and `@aclk`, a clock port of Async (386, K1,
    // ADR-0150), are one domain, so they give the same diagnostic at the
    // sync() call (line 15 in 207, 18 in 386). Before ADR-0153 the second
    // spelling had no capture flip-flop and compiled.
    let message =
        "sync() source 'd' is captured on clock 'aclk' of domain 'Async', which has no clock edge";
    for (rel, line) in [
        ("tests/ui/fail/207_edgeless_sync_source.volt", 15),
        (
            "tests/ui/fail/386_edgeless_sync_source_clock_port_annotation.volt",
            18,
        ),
    ] {
        let diags = check(rel);
        let e3016: Vec<_> = diags.iter().filter(|d| d.0 == "E3016").collect();
        assert_eq!(e3016.len(), 1, "{rel}: {diags:?}");
        assert_eq!((e3016[0].1, e3016[0].2.as_str()), (line, message), "{rel}");
    }
}
