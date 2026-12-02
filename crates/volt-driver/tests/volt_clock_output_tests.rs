//! #495 (ADR-0159): a Volt module with a clock output port.
//!
//! An extern module's clock output (`out c0 : clock @Core`, `out o : clock
//! @i`) has been instantiable since ADR-0150: its domain is what its
//! annotation names (rule 2), the parent binds it to a wire and reads it
//! as `p.c0`, and the parent's constraint files treat it as a clock of an
//! instance output (ADR-0157). ADR-0159 gives a Volt module's clock output
//! the same rules, and the module's own files: the port is an SV
//! `output logic`, the instance binds it to the predeclared wire
//! `<instance>_<port>` (sv-mapping.md sec. 9, as a data output), the
//! module's own constraint files write no `create_clock` on it, and inside
//! the module it is the clock of its domain (`co = ci`: `ci`).
//!
//! The four forms of the issue: c01 `co = ci`, c05 a register on `co` in
//! the module, c02 a PLL wrapper (`c0 = p.c0`), c03 a wrapper of a
//! wrapper. Expected values: the extern form of the same design (the
//! wrapper replaced by an `extern module` with the same ports), and the
//! SV form ADR-0159 defines. The counter test runs in Verilator with
//! values computed by hand.
//!
//! Before the fix every form was E4011 ("input port 'co' of instance 'cp'
//! is not bound"); a module with a clock output compiled only as a root,
//! as `input logic co` with `assign co = ci` and a `create_clock` on `co`.

mod tools;

use std::path::PathBuf;
use std::process::Command;

use tools::Tool;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("volt-495-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dizini");
        Dir(dir)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let p = self.0.join(name);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).expect("alt dizin");
        }
        std::fs::write(&p, text).expect("kaynak yazılmalı");
        p
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `volt build --emit=sdc,xdc <file>` into `dir/build`.
struct Built {
    stderr: String,
    target: PathBuf,
}

impl Built {
    fn read(&self, sub: &str, name: &str) -> String {
        let p = self.target.join(sub).join(name);
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{} okunmalı: {e}", p.display()))
    }

    fn sv(&self, module: &str) -> String {
        self.read("rtl", &format!("{module}.sv"))
    }

    /// A constraint file without its `# Source:` line (the file name).
    fn constraints(&self, module: &str, ext: &str) -> String {
        self.read("constraints", &format!("{module}.{ext}"))
            .lines()
            .filter(|l| !l.starts_with("# Source:"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Warning lines of a code, in order.
    fn warnings(&self, code: &str) -> Vec<&str> {
        let prefix = format!("warning[{code}]: ");
        self.stderr
            .lines()
            .filter(|l| l.starts_with(&prefix))
            .collect()
    }
}

fn build(dir: &Dir, name: &str, src: &str) -> Built {
    let file = dir.write(name, src);
    let target = dir.0.join(format!("build-{name}"));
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
        .arg(&file)
        .current_dir(&dir.0)
        .env_remove("VOLT_MANIFEST_DIR")
        .output()
        .expect("volt çalışmalı");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{name}: {stderr}\n{src}");
    assert!(!stderr.contains("error["), "{name}: {stderr}");
    Built { stderr, target }
}

/// A form of the issue: the Volt wrappers, their extern equivalent (the
/// outermost wrapper as an `extern module` with the same ports) and the
/// rest of the design.
struct Form {
    name: &'static str,
    head: &'static str,
    wrappers: &'static str,
    ext: &'static str,
    tail: &'static str,
    /// (module, clock output, input clock) of every Volt wrapper.
    outputs: &'static [(&'static str, &'static str, &'static str)],
    /// (instance in Top, clock output): its wire in Top.
    bound: (&'static str, &'static str),
}

impl Form {
    fn volt(&self) -> String {
        format!("{}{}{}", self.head, self.wrappers, self.tail)
    }

    fn extern_form(&self) -> String {
        format!("{}{}{}", self.head, self.ext, self.tail)
    }
}

const ONE: &str = "domain A { clock = posedge, reset = sync active_high, frequency = 100.mhz }
";

const TWO: &str = "domain Osc  { clock = posedge, reset = sync active_high, frequency = 50.mhz }
domain Core { clock = posedge, reset = sync active_high, frequency = 100.mhz }
";

const CHILD_A: &str = "
module Child {
    in  clk : clock @A
    in  d   : u8 @A
    out q   : u8 @A
    reg r : u8 = 0
    on clk { r <= d }
    q = r
}
";

const CHILD_CORE: &str = "
module Child {
    in  clk : clock @Core
    in  d   : u8 @Core
    out q   : u8 @Core
    reg r : u8 = 0
    on clk { r <= d }
    q = r
}
";

const PLL_WRAP: &str = "
extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}

module PllWrap {
    in  refclk : clock @Osc
    out c0     : clock @Core
    let p = Pll { refclk: refclk }
    c0 = p.c0
}
";

const FORMS: &[Form] = &[
    Form {
        name: "c01",
        head: ONE,
        wrappers: "
module ClkPass {
    in  ci : clock @A
    out co : clock @ci
    co = ci
}
",
        ext: "
extern module ClkPass {
    in  ci : clock @A
    out co : clock @ci
}
",
        tail: "
module Child {
    in  clk : clock @A
    in  d   : u8 @A
    out q   : u8 @A
    reg r : u8 = 0
    on clk { r <= d }
    q = r
}

pub module Top {
    in  a_clk : clock @A
    in  d     : u8 @A
    out q     : u8 @A
    let cp = ClkPass { ci: a_clk }
    let c = Child { clk: cp.co, d: d }
    q = c.q
}
",
        outputs: &[("ClkPass", "co", "ci")],
        bound: ("cp", "co"),
    },
    Form {
        name: "c05",
        head: ONE,
        wrappers: "
module ClkPass {
    in  ci : clock @A
    in  d  : u8 @A
    out co : clock @ci
    out q  : u8 @A
    co = ci
    reg r : u8 = 0
    on co { r <= d }
    q = r
}
",
        ext: "
extern module ClkPass {
    in  ci : clock @A
    in  d  : u8 @A
    out co : clock @ci
    out q  : u8 @A
}
",
        tail: "
pub module Top {
    in  a_clk : clock @A
    in  d     : u8 @A
    out q     : u8 @A
    out z     : u8 @A
    let cp = ClkPass { ci: a_clk, d: d }
    let c = Child { clk: cp.co, d: d }
    q = cp.q
    z = c.q
}
",
        outputs: &[("ClkPass", "co", "ci")],
        bound: ("cp", "co"),
    },
    Form {
        name: "c02",
        head: TWO,
        wrappers: PLL_WRAP,
        ext: "
extern module PllWrap {
    in  refclk : clock @Osc
    out c0     : clock @Core
}
",
        tail: "
pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Core
    out q   : u8 @Core
    let w = PllWrap { refclk: osc }
    let c = Child { clk: w.c0, d: d }
    q = c.q
}
",
        outputs: &[("PllWrap", "c0", "refclk")],
        bound: ("w", "c0"),
    },
    Form {
        name: "c03",
        head: TWO,
        wrappers: "
extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}

module PllWrap {
    in  refclk : clock @Osc
    out c0     : clock @Core
    let p = Pll { refclk: refclk }
    c0 = p.c0
}

module ClockGen {
    in  refclk : clock @Osc
    out core   : clock @Core
    let w = PllWrap { refclk: refclk }
    core = w.c0
}
",
        ext: "
extern module ClockGen {
    in  refclk : clock @Osc
    out core   : clock @Core
}
",
        tail: "
pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Core
    out q   : u8 @Core
    let g = ClockGen { refclk: osc }
    let c = Child { clk: g.core, d: d }
    q = c.q
}
",
        outputs: &[("PllWrap", "c0", "refclk"), ("ClockGen", "core", "refclk")],
        bound: ("g", "core"),
    },
];

/// The child the form's Top instantiates (c01 declares its own).
fn source(f: &Form, volt: bool) -> String {
    let text = if volt { f.volt() } else { f.extern_form() };
    if text.contains("module Child") {
        return text;
    }
    let child = if f.head == ONE { CHILD_A } else { CHILD_CORE };
    text + child
}

/// The port line of `port` in a generated module header, trimmed.
fn port_line<'a>(sv: &'a str, port: &str) -> Option<&'a str> {
    sv.lines().map(str::trim).find(|l| {
        (l.starts_with("input ") || l.starts_with("output ") || l.starts_with("inout "))
            && l.trim_end_matches(',').split_whitespace().last() == Some(port)
    })
}

#[test]
fn every_form_compiles_and_its_clock_output_is_an_sv_output() {
    let dir = Dir::new("sv");
    for f in FORMS {
        let b = build(&dir, &format!("{}.volt", f.name), &source(f, true));
        // ADR-0159: the clock output is `output logic` in the module's
        // header, the input clock stays `input logic`.
        for (module, out, input) in f.outputs {
            let sv = b.sv(module);
            let line = port_line(&sv, out).unwrap_or_else(|| panic!("{}: {out} yok\n{sv}", f.name));
            assert!(line.starts_with("output logic"), "{}: {line}\n{sv}", f.name);
            let line = port_line(&sv, input).expect("giriş saati");
            assert!(line.starts_with("input  logic"), "{}: {line}", f.name);
        }
        // ADR-0159 (sv-mapping.md sec. 9, as a data output): the instance
        // binds the clock output to the predeclared wire `<inst>_<port>`.
        let (inst, port) = f.bound;
        let top = b.sv("Top");
        let wire = format!("{inst}_{port}");
        assert!(
            top.lines().any(|l| l.trim() == format!("logic {wire};")),
            "{}: {wire} bildirilmemiş\n{top}",
            f.name
        );
        assert!(
            top.lines()
                .any(|l| l.replace(' ', "") == format!(".{port}({wire}),")
                    || l.replace(' ', "") == format!(".{port}({wire})")),
            "{}: .{port}({wire}) yok\n{top}",
            f.name
        );
    }
}

#[test]
fn the_parent_constraint_files_match_the_extern_form() {
    // ADR-0150 rule 2, ADR-0157: the parent reads `cp.co` / `w.c0` as the
    // clock output of an instance, whatever the instance is. c01 and c05:
    // the output is in the domain of the clock bound to `ci`, so it is
    // `a_clk`; c02 and c03: a clock of the declared domain Core, with no
    // `create_clock` in Top's files and one W0022.
    let dir = Dir::new("par");
    for f in FORMS {
        let v = build(&dir, &format!("{}v.volt", f.name), &source(f, true));
        let e = build(&dir, &format!("{}e.volt", f.name), &source(f, false));
        for ext in ["sdc", "xdc"] {
            assert_eq!(
                v.constraints("Top", ext),
                e.constraints("Top", ext),
                "{} Top.{ext}",
                f.name
            );
        }
        assert_eq!(v.warnings("W0022"), e.warnings("W0022"), "{}", f.name);
    }
    // The comparison saw an instance clock (c02, c03) and a buffered one.
    let v = build(&dir, "c02w.volt", &source(&FORMS[2], true));
    assert_eq!(
        v.warnings("W0022"),
        ["warning[W0022]: instance clock 'w.c0' gets no create_clock in the constraint files of 'Top'"]
    );
    let v = build(&dir, "c01w.volt", &source(&FORMS[0], true));
    assert!(v.warnings("W0022").is_empty(), "{}", v.stderr);
}

#[test]
fn the_module_constraint_files_write_no_create_clock_on_its_clock_output() {
    // ADR-0159: the module drives its clock output; the clock is the one
    // that drives it (`ci`, `p.c0`), so the module's own files have no
    // clock on the output port. The input clock keeps its `create_clock`.
    let dir = Dir::new("own");
    for f in FORMS {
        let b = build(&dir, &format!("{}.volt", f.name), &source(f, true));
        for (module, out, input) in f.outputs {
            for ext in ["sdc", "xdc"] {
                let text = b.constraints(module, ext);
                assert!(
                    !text.contains(&format!("[get_ports {out}]")),
                    "{} {module}.{ext}:\n{text}",
                    f.name
                );
                assert!(
                    text.contains(&format!("create_clock -name {input} ")),
                    "{} {module}.{ext}:\n{text}",
                    f.name
                );
            }
        }
    }
}

const INNER: &str = "domain A { clock = posedge, reset = sync active_high, frequency = 100.mhz }
domain B { clock = posedge, reset = sync active_high, frequency = 50.mhz }

module Sink {
    in  clk : clock @A
    in  x   : bool @B
    out y   : bool @A
    y = sync(x, clk)
}

module ClkPass {
    in  ci    : clock @A
    in  b_clk : clock @B
    in  x     : bool @B
    out co    : clock @ci
    out y     : bool @A
    out z     : bool @A
    co = ci
    y = sync(x, CLK)
    let s = Sink { clk: CLK, x: x }
    z = s.y
}
";

#[test]
fn inside_the_module_its_clock_output_is_the_clock_of_its_domain() {
    // ADR-0159: `co = ci`, so a synchronizer into `co` and a child clocked
    // by `co` are a synchronizer into `ci` and a child clocked by `ci`
    // (the clock of the domain of `co`, the rule the parent uses for
    // `cp.co`). The module's files are the same either way.
    let dir = Dir::new("in");
    let by_co = build(&dir, "co.volt", &INNER.replace("CLK", "co"));
    let by_ci = build(&dir, "ci.volt", &INNER.replace("CLK", "ci"));
    for ext in ["sdc", "xdc"] {
        let text = by_co.constraints("ClkPass", ext);
        assert_eq!(text, by_ci.constraints("ClkPass", ext), "ClkPass.{ext}");
        // Not vacuous: both bridges are there, into `ci`.
        for header in ["# sync 'sync_x': b_clk -> ci", "# sync 's/sync_x': ? -> ci"] {
            assert!(text.lines().any(|l| l == header), "{header}:\n{text}");
        }
    }
}

/// (code, line) of every diagnostic of `volt check --format json <file>`.
fn check(file: &std::path::Path) -> Vec<(String, u64)> {
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args([
            "--lang", "en", "check", "--format", "json", "--color", "never",
        ])
        .arg(file)
        .env_remove("VOLT_MANIFEST_DIR")
        .output()
        .expect("volt çalışmalı");
    let text = String::from_utf8_lossy(&out.stdout);
    let env: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("json ({e}):\n{text}"));
    env["diagnostics"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|d| {
            let line = d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .and_then(|s| s["start"]["line"].as_u64())
                .unwrap_or(0);
            (d["code"].as_str().unwrap_or_default().to_string(), line)
        })
        .collect()
}

/// The ui/fail files of #495: exactly their code, on the marked line.
#[test]
fn ui_fail_files_report_their_code_on_the_marked_line() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/ui/fail");
    for (file, code) in [
        ("393_volt_clock_output_bound.volt", "E4011"),
        ("394_volt_clock_output_shared_reset.volt", "E3003"),
    ] {
        let path = root.join(file);
        let src = std::fs::read_to_string(&path).expect("okunmalı");
        assert_eq!(src.lines().next(), Some(format!("//~ {code}").as_str()));
        let line = src
            .lines()
            .position(|l| l.trim_start().starts_with("//~^ ERROR"))
            .expect("işaret") as u64;
        assert_eq!(check(&path), [(code.to_string(), line)], "{file}");
    }
}

const WRAPPER_TB: &str =
    "domain Osc  { clock = posedge, reset = sync active_high, frequency = 50.mhz }
domain Core { clock = posedge, reset = sync active_high, frequency = 100.mhz }

@source(\"pll.sv\")
extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}

module PllWrap {
    in  refclk : clock @Osc
    out c0     : clock @Core
    let p = Pll { refclk: refclk }
    c0 = p.c0
}

module ClockGen {
    in  refclk : clock @Osc
    out core   : clock @Core
    let w = PllWrap { refclk: refclk }
    core = w.c0
}

module Ticker {
    in  clk : clock @Core
    out q   : u8 @Core
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}

module Top {
    in  osc : clock @Osc
    out q   : u8 @Core
    let g = ClockGen { refclk: osc }
    let c = Ticker { clk: g.core }
    q = c.q
}

test \"a counter on the clock output of a two-level wrapper counts\" {
    let dut = Top { };
    step(5);
    // The stand-in PLL passes refclk through, so g.core is osc: five
    // rising edges after the reset (applied before the test body, the
    // counter starts at 0) add five.
    assert_eq(dut.q, 5);
}
";

const PLL_SV: &str = "`default_nettype none
module Pll (
    input  logic refclk,
    output logic c0
);
    assign c0 = refclk;
endmodule
`default_nettype wire
";

#[test]
fn a_counter_on_the_clock_output_of_a_wrapper_counts_in_verilator() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = Dir::new("tb");
    dir.write("pll.sv", PLL_SV);
    let file = dir.write("top.volt", WRAPPER_TB);
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        // Araç arka ucu açık: Verilator yoksa Docker'a düşülmez.
        .env("VOLT_TOOL_BACKEND", "local")
        .args(["--lang", "en", "test", "--target-dir"])
        .arg(dir.0.join("build"))
        .arg(&file)
        .current_dir(&dir.0)
        .env_remove("VOLT_MANIFEST_DIR")
        .output()
        .expect("volt çalışmalı");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.status.success() && log.contains("1 passed; 0 failed"),
        "{log}"
    );
}
