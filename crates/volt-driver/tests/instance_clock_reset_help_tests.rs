//! #515: the help of a reset shared on the clock of an instance output.
//!
//! A module cannot synchronize a reset to the clock of an instance output
//! (`p.c0`, a PLL's clock): domain-inference.md K8c. The child clocked by
//! it takes the raw reset and adds the synchronizer on its own clock, one
//! such child per clock (ADR-0150 decision 5); two children that each
//! synchronize the raw reset on one clock converge (ADR-0065 R6, E3003).
//! When several children run on one such clock, the help says the form
//! that compiles: one module takes the clock and the raw reset, and the
//! children become its children with automatic reset ports.
//!
//! Every test applies the help as written and asks for no diagnostic
//! (ADR-0099, ADR-0125 sec. 4). Before the fix the help of each form,
//! applied, gave E4011 (the parent has no synchronizer on `p.c0`) or kept
//! the E3003. The expected codes are from the specification, by hand.

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("volt-515-{tag}-{}", std::process::id()));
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

/// One diagnostic of `volt check --format json`: code, message, help.
#[derive(Debug)]
struct Diag {
    code: String,
    message: String,
    help: String,
}

fn check(tag: &str, src: &str) -> Vec<Diag> {
    let dir = Dir::new(tag);
    std::fs::write(dir.0.join("top.volt"), src).expect("kaynak yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args([
            "--lang", "en", "check", "--format", "json", "--color", "never",
        ])
        .arg("top.volt")
        .current_dir(&dir.0)
        .env_remove("VOLT_MANIFEST_DIR")
        .output()
        .expect("volt çalışmalı");
    let text = String::from_utf8_lossy(&out.stdout);
    let env: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "{tag}: json bekleniyordu ({e}):\n{text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    env["diagnostics"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|d| Diag {
            code: d["code"].as_str().unwrap_or_default().to_string(),
            message: d["message"].as_str().unwrap_or_default().to_string(),
            help: d["help"].as_str().unwrap_or_default().to_string(),
        })
        .collect()
}

/// The one diagnostic of `src`, with the code `code`.
fn one(tag: &str, src: &str, code: &str) -> Diag {
    let mut d = check(tag, src);
    assert_eq!(d.len(), 1, "{tag}: {d:?}");
    let d = d.remove(0);
    assert_eq!(d.code, code, "{tag}: {d:?}");
    d
}

fn assert_clean(tag: &str, src: &str) {
    let d = check(tag, src);
    assert!(d.is_empty(), "{tag}: {d:?}\n{src}");
}

/// `s` with `from` replaced by `to`; `from` must occur.
fn edit(s: &str, from: &str, to: &str) -> String {
    assert!(s.contains(from), "{from:?} yok:\n{s}");
    s.replace(from, to)
}

// ── design parts (`kind`: async or sync) ──

fn domains(kind: &str) -> String {
    format!(
        "domain Osc  {{ clock = posedge, reset = {kind} active_high, frequency = 50.mhz }}\n\
         domain Core {{ clock = posedge, reset = {kind} active_high, frequency = 100.mhz }}\n"
    )
}

fn raw(kind: &str) -> String {
    format!("in  rst : reset({kind}, active_high)")
}

const PLL: &str = "
extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}
";

const CORE_CNT: &str = "
module CoreCnt {
    in  clk : clock @Core
    out q   : u8 @Core
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}
";

/// CoreCnt with a raw reset port.
fn raw_cnt(kind: &str) -> String {
    edit(
        CORE_CNT,
        "module CoreCnt {\n",
        &format!("module RawCnt {{\n    {}\n", raw(kind)),
    )
}

const OSC_CHILD: &str = "
module OscChild {
    in  clk : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Osc
    reg r : u8 = 0
    on clk { r <= d }
    q = r
}
";

/// The module the help asks for: the clock and the raw reset, and the
/// children named in `insts` (CoreCnt, automatic reset) on that clock.
fn block(kind: &str, insts: &[&str]) -> String {
    let lets: String = insts
        .iter()
        .map(|i| format!("    let {i} = CoreCnt {{ clk: clk }}\n"))
        .collect();
    let q = insts
        .iter()
        .map(|i| format!("{i}.q"))
        .collect::<Vec<_>>()
        .join(" ^ ");
    format!(
        "\nmodule Blk {{\n    in  clk : clock @Core\n    {}\n    out q   : u8 @Core\n{lets}    q = {q}\n}}\n",
        raw(kind)
    )
}

/// Top with a raw reset and `body` (the PLL `p` on osc and its children).
fn top_raw(kind: &str, body: &str, q: &str) -> String {
    format!(
        "
pub module Top {{
    {}
    in  osc : clock @Osc
    out q   : u8 @Core
    let p = Pll {{ refclk: osc }}
{body}    q = {q}
}}
",
        raw(kind)
    )
}

/// Top with the automatic reset: osc clocks OscChild, `body` the PLL
/// children; `rst` is sampled by osc and by the PLL clocks.
fn top_auto(body: &str, q: &str) -> String {
    format!(
        "
pub module Top {{
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
{body}    let o = OscChild {{ clk: osc, d: d }}
    q = {q}
    z = o.q
}}
"
    )
}

/// Top of a top_auto design after the help: the raw reset declared.
fn with_raw_top(kind: &str, src: &str) -> String {
    edit(
        src,
        "pub module Top {\n",
        &format!("pub module Top {{\n    {}\n", raw(kind)),
    )
}

fn kinds() -> [(&'static str, &'static str); 2] {
    [("async", "E3003"), ("sync", "W3010")]
}

/// The help sentence of children that share one clock of an instance
/// output, `insts` as the help lists them.
fn group_help(insts: &str, net: &str) -> String {
    format!(
        "instances {insts} run on '{net}': put them in one new module that has a clock port \
         bound to '{net}' and a raw reset port of the same kind as 'rst', bound to it \
         (rst: rst), and make them its children without a raw reset port; that module adds \
         one synchronizer on '{net}' and they take its reset through their automatic reset ports"
    )
}

// ── a raw reset synchronized twice on the clock of an instance output (R6) ──

/// The issue's form: two children with a raw reset port on p.c0, both
/// bound to Top's raw reset.
#[test]
fn two_children_synchronizing_on_one_instance_clock_round_trip() {
    for (kind, _) in kinds() {
        let children = "    let a = RawCnt { clk: p.c0, rst: rst }\n    \
                        let b = RawCnt { clk: p.c0, rst: rst }\n";
        let src = domains(kind) + PLL + &raw_cnt(kind) + &top_raw(kind, children, "a.q ^ b.q");
        let d = one(&format!("r6two{kind}"), &src, "E3003");
        assert!(
            d.message
                .contains("raw reset 'rst' is synchronized twice on 'p.c0'"),
            "{}",
            d.message
        );
        assert!(
            d.help.contains(&group_help("'a' and 'b'", "p.c0")),
            "{}",
            d.help
        );
        let fixed = domains(kind)
            + PLL
            + CORE_CNT
            + &block(kind, &["a", "b"])
            + &top_raw(kind, "    let blk = Blk { clk: p.c0, rst: rst }\n", "blk.q");
        assert_clean(&format!("r6two{kind}fix"), &fixed);
    }
}

/// Three children: the help names all three, the message the first two.
#[test]
fn three_children_synchronizing_on_one_instance_clock_round_trip() {
    for (kind, _) in kinds() {
        let children = "    let a = RawCnt { clk: p.c0, rst: rst }\n    \
                        let b = RawCnt { clk: p.c0, rst: rst }\n    \
                        let c = RawCnt { clk: p.c0, rst: rst }\n";
        let src =
            domains(kind) + PLL + &raw_cnt(kind) + &top_raw(kind, children, "a.q ^ b.q ^ c.q");
        let d = one(&format!("r6three{kind}"), &src, "E3003");
        assert!(
            d.help.contains(&group_help("'a', 'b' and 'c'", "p.c0")),
            "{}",
            d.help
        );
        let fixed = domains(kind)
            + PLL
            + CORE_CNT
            + &block(kind, &["a", "b", "c"])
            + &top_raw(kind, "    let blk = Blk { clk: p.c0, rst: rst }\n", "blk.q");
        assert_clean(&format!("r6three{kind}fix"), &fixed);
    }
}

/// The same inside a child: W takes the raw reset and has the PLL and two
/// grandchildren with a raw reset port on its p.c0. The E3003 is W's.
#[test]
fn two_grandchildren_synchronizing_on_an_instance_clock_in_a_child_round_trip() {
    for (kind, _) in kinds() {
        let w = format!(
            "
module W {{
    in  refclk : clock @Osc
    {}
    out q      : u8 @Core
    let p = Pll {{ refclk: refclk }}
    let c = RawCnt {{ clk: p.c0, rst: rst }}
    let e = RawCnt {{ clk: p.c0, rst: rst }}
    q = c.q ^ e.q
}}
pub module Top {{
    {}
    in  osc : clock @Osc
    out q   : u8 @Core
    let w = W {{ refclk: osc, rst: rst }}
    q = w.q
}}
",
            raw(kind),
            raw(kind)
        );
        let src = domains(kind) + PLL + &raw_cnt(kind) + &w;
        let d = one(&format!("r6hier{kind}"), &src, "E3003");
        assert!(d.message.contains("on 'p.c0'"), "{}", d.message);
        assert!(
            d.help.contains("'W' cannot synchronize 'rst' to it")
                && d.help.contains(&group_help("'c' and 'e'", "p.c0")),
            "{}",
            d.help
        );
        let w_fixed = edit(
            &edit(
                &w,
                "    let c = RawCnt { clk: p.c0, rst: rst }\n    let e = RawCnt { clk: p.c0, rst: rst }\n",
                "    let blk = Blk { clk: p.c0, rst: rst }\n",
            ),
            "q = c.q ^ e.q",
            "q = blk.q",
        );
        let fixed = domains(kind) + PLL + CORE_CNT + &block(kind, &["c", "e"]) + &w_fixed;
        assert_clean(&format!("r6hier{kind}fix"), &fixed);
    }
}

// ── an automatic reset shared with the clock of an instance output (R5) ──

/// Two children with the automatic reset on p.c0: the raw reset here,
/// and the two children go into one module on p.c0.
#[test]
fn two_children_on_an_instance_clock_sharing_the_reset_round_trip() {
    for (kind, code) in kinds() {
        let body = "    let p = Pll { refclk: osc }\n    let c = CoreCnt { clk: p.c0 }\n    \
                    let e = CoreCnt { clk: p.c0 }\n";
        let src = domains(kind) + PLL + CORE_CNT + OSC_CHILD + &top_auto(body, "c.q ^ e.q");
        let d = one(&format!("r5two{kind}"), &src, code);
        assert!(
            d.help.contains(&format!(
                "declare the reset as a raw input port here (in rst : reset({kind}, active_high)); {}",
                group_help("'c' and 'e'", "p.c0")
            )),
            "{}",
            d.help
        );
        let body = "    let p = Pll { refclk: osc }\n    let blk = Blk { clk: p.c0, rst: rst }\n";
        let fixed = domains(kind)
            + PLL
            + CORE_CNT
            + OSC_CHILD
            + &block(kind, &["c", "e"])
            + &with_raw_top(kind, &top_auto(body, "blk.q"));
        assert_clean(&format!("r5two{kind}fix"), &fixed);
    }
}

#[test]
fn three_children_on_an_instance_clock_sharing_the_reset_round_trip() {
    for (kind, code) in kinds() {
        let body = "    let p = Pll { refclk: osc }\n    let c = CoreCnt { clk: p.c0 }\n    \
                    let e = CoreCnt { clk: p.c0 }\n    let g = CoreCnt { clk: p.c0 }\n";
        let src = domains(kind) + PLL + CORE_CNT + OSC_CHILD + &top_auto(body, "c.q ^ e.q ^ g.q");
        let d = one(&format!("r5three{kind}"), &src, code);
        assert!(
            d.help.contains(&group_help("'c', 'e' and 'g'", "p.c0")),
            "{}",
            d.help
        );
        let body = "    let p = Pll { refclk: osc }\n    let blk = Blk { clk: p.c0, rst: rst }\n";
        let fixed = domains(kind)
            + PLL
            + CORE_CNT
            + OSC_CHILD
            + &block(kind, &["c", "e", "g"])
            + &with_raw_top(kind, &top_auto(body, "blk.q"));
        assert_clean(&format!("r5three{kind}fix"), &fixed);
    }
}

/// Two PLL clocks of one declared domain are one clock of the sharing
/// (ADR-0150: the domain is the clock's identity) but two clock nets: each
/// gets its own child with the raw reset. Two PLLs (`p.c0`, `s.c0`) and
/// one PLL with two outputs (`p.c0`, `p.c1`).
#[test]
fn two_instance_clocks_of_one_domain_sharing_the_reset_round_trip() {
    const PLL2: &str = "
extern module Pll2 {
    in  refclk : clock @Osc
    out c0     : clock @Core
    out c1     : clock @Core
}
";
    for (kind, code) in kinds() {
        for (tag, pll, plls, second) in [
            (
                "twopll",
                PLL,
                "    let p = Pll { refclk: osc }\n    let s = Pll { refclk: osc }\n",
                "s.c0",
            ),
            ("twoout", PLL2, "    let p = Pll2 { refclk: osc }\n", "p.c1"),
        ] {
            let body = format!(
                "{plls}    let c = CoreCnt {{ clk: p.c0 }}\n    let e = CoreCnt {{ clk: {second} }}\n"
            );
            let src = domains(kind) + pll + CORE_CNT + OSC_CHILD + &top_auto(&body, "c.q ^ e.q");
            let d = one(&format!("r5{tag}{kind}"), &src, code);
            for line in [
                "    'p.c0': give module 'CoreCnt' (instance 'c') a raw reset port of the same \
                 kind and bind it (rst: rst)"
                    .to_string(),
                format!(
                    "    '{second}': give module 'CoreCnt' (instance 'e') a raw reset port of the \
                     same kind and bind it (rst: rst)"
                ),
            ] {
                assert!(d.help.lines().any(|l| l == line), "{line:?}\n{}", d.help);
            }
            let fixed = with_raw_top(kind, &src);
            let fixed = edit(
                &fixed,
                "module CoreCnt {\n",
                &format!("module CoreCnt {{\n    {}\n", raw(kind)),
            );
            let fixed = edit(
                &fixed,
                "CoreCnt { clk: p.c0 }",
                "CoreCnt { clk: p.c0, rst: rst }",
            );
            let fixed = edit(
                &fixed,
                &format!("CoreCnt {{ clk: {second} }}"),
                &format!("CoreCnt {{ clk: {second}, rst: rst }}"),
            );
            assert_clean(&format!("r5{tag}{kind}fix"), &fixed);
        }
    }
}

/// The PLL and two counters on its clock inside a child of Top (ADR-0158:
/// the child's inner clock samples Top's reset as `w.p.c0`): the raw reset
/// goes down to the child, where the two counters go into one module.
#[test]
fn two_grandchildren_on_an_instance_clock_inside_a_child_round_trip() {
    const PLL_CNT2: &str = "
module PllCnt2 {
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    let c = CoreCnt { clk: p.c0 }
    let e = CoreCnt { clk: p.c0 }
    q = c.q ^ e.q
}
";
    for (kind, code) in kinds() {
        let src = domains(kind)
            + PLL
            + CORE_CNT
            + OSC_CHILD
            + PLL_CNT2
            + &top_auto("    let w = PllCnt2 { refclk: osc }\n", "w.q");
        let d = one(&format!("r5hier{kind}"), &src, code);
        assert!(
            d.help.contains(&format!(
                "give every module on the way down to instance 'w' a raw reset port of the same \
                 kind, bound at each level (rst: rst): module 'PllCnt2' (instance 'w'); in module \
                 'PllCnt2', {}",
                group_help("'c' and 'e'", "p.c0")
            )),
            "{}",
            d.help
        );
        let child = edit(
            &edit(
                &edit(
                    PLL_CNT2,
                    "module PllCnt2 {\n",
                    &format!("module PllCnt2 {{\n    {}\n", raw(kind)),
                ),
                "    let c = CoreCnt { clk: p.c0 }\n    let e = CoreCnt { clk: p.c0 }\n",
                "    let blk = Blk { clk: p.c0, rst: rst }\n",
            ),
            "q = c.q ^ e.q",
            "q = blk.q",
        );
        let top = edit(
            &with_raw_top(
                kind,
                &top_auto("    let w = PllCnt2 { refclk: osc }\n", "w.q"),
            ),
            "PllCnt2 { refclk: osc }",
            "PllCnt2 { refclk: osc, rst: rst }",
        );
        let fixed =
            domains(kind) + PLL + CORE_CNT + OSC_CHILD + &block(kind, &["c", "e"]) + &child + &top;
        assert_clean(&format!("r5hier{kind}fix"), &fixed);
    }
}

/// One child on p.c0: the help gives it the raw reset (unchanged since
/// ADR-0150), and applied it is clean.
#[test]
fn one_child_on_an_instance_clock_sharing_the_reset_round_trips() {
    for (kind, code) in kinds() {
        let body = "    let p = Pll { refclk: osc }\n    let c = CoreCnt { clk: p.c0 }\n";
        let src = domains(kind) + PLL + CORE_CNT + OSC_CHILD + &top_auto(body, "c.q");
        let d = one(&format!("r5one{kind}"), &src, code);
        assert!(
            d.help.contains(
                "give the child clocked by 'p.c0' (instance 'c') a raw reset port of the same \
                 kind and bind it (rst: rst)"
            ),
            "{}",
            d.help
        );
        let fixed = edit(
            &edit(
                &with_raw_top(kind, &src),
                "module CoreCnt {\n",
                &format!("module CoreCnt {{\n    {}\n", raw(kind)),
            ),
            "CoreCnt { clk: p.c0 }",
            "CoreCnt { clk: p.c0, rst: rst }",
        );
        assert_clean(&format!("r5one{kind}fix"), &fixed);
    }
}

/// #541's mixed group: Top's own PLL clock (`p.c0`, instance c) and a
/// clock inside the child w (`w.p.c0`) share Top's automatic reset. The
/// help names a child for each clock: c takes the raw reset, and the
/// route into w gives it to the counter on w's PLL clock. Before the fix
/// the help named the route into w alone; applied, c got E4011.
#[test]
fn an_instance_clock_and_a_clock_inside_a_child_sharing_the_reset_round_trip() {
    const FAST: &str = "
extern module PllF {
    in  refclk : clock @Osc
    out c0     : clock @Fast
}
module FastCnt {
    in  clk : clock @Fast
    out q   : u8 @Fast
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}
";
    const PLL_CNT: &str = "
module PllCnt {
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    let c = CoreCnt { clk: p.c0 }
    q = c.q
}
";
    const TOP: &str = "
pub module Top {
    in  osc : clock @Osc
    out q   : u8 @Core
    out z   : u8 @Fast
    let p = PllF { refclk: osc }
    let c = FastCnt { clk: p.c0 }
    let w = PllCnt { refclk: osc }
    q = w.q
    z = c.q
}
";
    for (kind, code) in kinds() {
        let fast = format!(
            "domain Fast {{ clock = posedge, reset = {kind} active_high, frequency = 200.mhz }}\n"
        );
        let src = domains(kind) + &fast + PLL + FAST + CORE_CNT + PLL_CNT + TOP;
        let d = one(&format!("r5mixed{kind}"), &src, code);
        assert!(
            d.help.starts_with(&format!(
                "'p.c0' and 'w.p.c0' are clocks of instance outputs or inside instances, so this \
                 module cannot add a reset synchronizer for them: declare the reset as a raw input \
                 port here (in rst : reset({kind}, active_high)) and give each of these clocks its \
                 own child that takes the raw reset and adds the synchronizer on it:\n"
            )),
            "{}",
            d.help
        );
        for line in [
            "    'p.c0': give module 'FastCnt' (instance 'c') a raw reset port of the same kind \
             and bind it (rst: rst)",
            "    'w.p.c0': give every module on the way down a raw reset port of the same kind, \
             bound at each level (rst: rst): module 'PllCnt' (instance 'w'), module 'CoreCnt' \
             (instance 'w.c')",
        ] {
            assert!(d.help.lines().any(|l| l == line), "{line:?}\n{}", d.help);
        }
        let mut fixed = src.clone();
        for m in ["Top", "PllCnt", "CoreCnt", "FastCnt"] {
            let pre = if m == "Top" { "pub module" } else { "module" };
            fixed = edit(
                &fixed,
                &format!("{pre} {m} {{\n"),
                &format!("{pre} {m} {{\n    {}\n", raw(kind)),
            );
        }
        for (from, to) in [
            ("FastCnt { clk: p.c0 }", "FastCnt { clk: p.c0, rst: rst }"),
            ("PllCnt { refclk: osc }", "PllCnt { refclk: osc, rst: rst }"),
            ("CoreCnt { clk: p.c0 }", "CoreCnt { clk: p.c0, rst: rst }"),
        ] {
            fixed = edit(&fixed, from, to);
        }
        assert_clean(&format!("r5mixed{kind}fix"), &fixed);
    }
}
