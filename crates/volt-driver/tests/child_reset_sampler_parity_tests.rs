//! #539 (ADR-0158): a reset sampled on a clock inside a Volt child.
//!
//! The rule under test: the clocks that sample an automatic reset port are
//! the same whether a design is written in one module or split into
//! children (ADR-0065 R5/R5', ADR-0150 rule 2, domain-inference.md K8c). A
//! child whose own reset samplers include a clock inside it (the output of
//! a PLL it instantiates) brings its samplers to its parent; a parent with
//! a raw reset has no synchronizer for such a clock (sv-mapping.md sec.
//! 7.1, step 3: E4011).
//!
//! The first test compiles every hierarchical design of the measurement
//! of #539 (`ornek-saat-reset-secenekler.md`, designs 01-08, async and
//! sync) and the same design written in one module, and asks for the same
//! set of codes. A code the hierarchical form adds is listed with the pair
//! and its reason: the child's own sharing, reported in the child as
//! before, and W3009 of a root module whose sharing is reported in a child.
//! The expected codes of the other tests are from the specification, by
//! hand; the help tests apply the help as written and ask for no
//! diagnostic (ADR-0099).
//!
//! Before the fix: 01-04 got W3009 (async) or nothing (sync), the flat
//! forms E3003/W3010; 06r1 got nothing, the flat form E4011.
//!
//! #495 (ADR-0159): 09, 09r and 09w put the PLL behind a Volt wrapper with
//! a clock output (`out c0 : clock @Core`, `c0 = p.c0`). The clock output
//! of a Volt child samples a reset in its parent as the clock output of an
//! extern does (`w.c0`, ADR-0150 rule 2). Before the fix the wrapper could
//! not be instantiated (E4011, an unbound "input" `c0`).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("volt-539-{tag}-{}", std::process::id()));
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
    line: u64,
    /// The secondary spans: (line, label).
    labels: Vec<(u64, String)>,
}

/// `volt check --format json` on `src`.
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
            line: d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .and_then(|s| s["start"]["line"].as_u64())
                .unwrap_or(0),
            labels: d["spans"]
                .as_array()
                .map(|a| a.as_slice())
                .unwrap_or_default()
                .iter()
                .filter(|s| s["primary"] == false)
                .map(|s| {
                    (
                        s["start"]["line"].as_u64().unwrap_or(0),
                        s["label"].as_str().unwrap_or_default().to_string(),
                    )
                })
                .collect(),
        })
        .collect()
}

fn code_set(d: &[Diag]) -> BTreeSet<String> {
    d.iter().map(|d| d.code.clone()).collect()
}

fn codes(d: &[Diag]) -> Vec<&str> {
    let mut c: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
    c.sort_unstable();
    c
}

// ── design parts (the measurement of #539; `KIND` is async or sync) ──

fn domains(kind: &str, osc: &str, core: &str) -> String {
    let reset = |r: &str| {
        if r.is_empty() {
            format!("reset = {kind} active_high")
        } else {
            r.to_string()
        }
    };
    format!(
        "domain Osc  {{ clock = posedge, {}, frequency = 50.mhz }}\n\
         domain Core {{ clock = posedge, {}, frequency = 100.mhz }}\n",
        reset(osc),
        reset(core)
    )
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

const PLL_CNT: &str = "
module PllCnt {
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    let c = CoreCnt { clk: p.c0 }
    q = c.q
}
";

/// Top with `w = <inst>` and `OscChild` on osc; `raw`: a raw reset port.
fn top(inst: &str, raw: Option<&str>, bind: &str) -> String {
    let r = raw.map_or(String::new(), |k| {
        format!("    in  rst : reset({k}, active_high)\n")
    });
    format!(
        "
pub module Top {{
{r}    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    let w = {inst} {{ refclk: osc{bind} }}
    let o = OscChild {{ clk: osc, d: d }}
    q = w.q
    z = o.q
}}
"
    )
}

/// The flat Top: `body` in place of the child, `OscChild` on osc.
fn flat_top(raw: Option<&str>, body: &str, q: &str) -> String {
    let r = raw.map_or(String::new(), |k| {
        format!("    in  rst : reset({k}, active_high)\n")
    });
    format!(
        "
pub module Top {{
{r}    in  osc : clock @Osc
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

const FLAT_PLL_CNT: &str = "    let p = Pll { refclk: osc }\n    let c = CoreCnt { clk: p.c0 }\n";

/// 01: the issue. The PLL and the counter in a child of Top.
fn d01(k: &str) -> String {
    domains(k, "", "") + PLL + CORE_CNT + OSC_CHILD + PLL_CNT + &top("PllCnt", None, "")
}

/// 00: 01 in one module.
fn d00(k: &str) -> String {
    domains(k, "", "") + PLL + CORE_CNT + OSC_CHILD + &flat_top(None, FLAT_PLL_CNT, "c.q")
}

/// 02: the counter one level further down (PllMid -> Mid -> CoreCnt).
fn d02(k: &str) -> String {
    domains(k, "", "")
        + PLL
        + CORE_CNT
        + OSC_CHILD
        + "
module Mid {
    in  clk : clock @Core
    out q   : u8 @Core
    let c = CoreCnt { clk: clk }
    q = c.q
}
module PllMid {
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    let m = Mid { clk: p.c0 }
    q = m.q
}
" + &top("PllMid", None, "")
}

const OUTER: &str = "
module Outer {
    in  refclk : clock @Osc
    out q      : u8 @Core
    let w = PllCnt { refclk: refclk }
    q = w.q
}
";

/// 03: the PLL in a grandchild (Top -> Outer -> PllCnt -> CoreCnt).
fn d03(k: &str) -> String {
    domains(k, "", "") + PLL + CORE_CNT + OSC_CHILD + PLL_CNT + OUTER + &top("Outer", None, "")
}

/// 04: two PLLs of one declared domain (Core) in the child.
fn d04(k: &str) -> String {
    domains(k, "", "")
        + PLL
        + CORE_CNT
        + OSC_CHILD
        + "
module Pll2Cnt {
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    let r = Pll { refclk: refclk }
    let c = CoreCnt { clk: p.c0 }
    let e = CoreCnt { clk: r.c0 }
    q = c.q ^ e.q
}
" + &top("Pll2Cnt", None, "")
}

fn d04_flat(k: &str) -> String {
    domains(k, "", "")
        + PLL
        + CORE_CNT
        + OSC_CHILD
        + &flat_top(
            None,
            "    let p = Pll { refclk: osc }\n    let r = Pll { refclk: osc }\n\
             \x20   let c = CoreCnt { clk: p.c0 }\n    let e = CoreCnt { clk: r.c0 }\n",
            "c.q ^ e.q",
        )
}

/// 04u: two PLL outputs without a domain (two clocks) in the child.
const PLLU_CNT: &str = "
extern module PllU {
    in  refclk : clock @Osc
    out c0     : clock
}
module Cnt {
    in  clk : clock
    out q   : u8
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}
";

fn osc_only(k: &str) -> String {
    format!("domain Osc  {{ clock = posedge, reset = {k} active_high, frequency = 50.mhz }}\n")
}

fn d04u(k: &str) -> String {
    osc_only(k)
        + PLLU_CNT
        + OSC_CHILD
        + "
module PllUCnt {
    in  refclk : clock @Osc
    out q      : bool
    let p = PllU { refclk: refclk }
    let r = PllU { refclk: refclk }
    let c = Cnt { clk: p.c0 }
    let e = Cnt { clk: r.c0 }
    q = c.q == e.q
}
pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : bool
    out z   : u8 @Osc
    let w = PllUCnt { refclk: osc }
    let o = OscChild { clk: osc, d: d }
    q = w.q
    z = o.q
}
"
}

fn d04u_flat(k: &str) -> String {
    osc_only(k)
        + PLLU_CNT
        + OSC_CHILD
        + "
pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : bool
    out z   : u8 @Osc
    let p = PllU { refclk: osc }
    let r = PllU { refclk: osc }
    let c = Cnt { clk: p.c0 }
    let e = Cnt { clk: r.c0 }
    let o = OscChild { clk: osc, d: d }
    q = c.q == e.q
    z = o.q
}
"
}

/// 05: the child's own input clock drives a register too.
const PLL_MIX: &str = "
module PllMix {
    in  refclk : clock @Osc
    in  d      : u8 @Osc
    out q      : u8 @Core
    out z      : u8 @Osc
    let p = Pll { refclk: refclk }
    let c = CoreCnt { clk: p.c0 }
    reg r : u8 = 0
    on refclk { r <= d }
    q = c.q
    z = r
}
";

fn d05(k: &str) -> String {
    domains(k, "", "")
        + PLL
        + CORE_CNT
        + PLL_MIX
        + "
pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    let w = PllMix { refclk: osc, d: d }
    q = w.q
    z = w.z
}
"
}

fn d05_flat(k: &str) -> String {
    domains(k, "", "")
        + PLL
        + CORE_CNT
        + "
pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    let p = Pll { refclk: osc }
    let c = CoreCnt { clk: p.c0 }
    reg r : u8 = 0
    on osc { r <= d }
    q = c.q
    z = r
}
"
}

/// 05b: nothing else samples the reset; osc goes to the child only.
const TOP_05B: &str = "
pub module Top {
    in  osc : clock @Osc
    out q   : u8 @Core
    let w = PllCnt { refclk: osc }
    q = w.q
}
";

fn d05b(k: &str) -> String {
    domains(k, "", "") + PLL + CORE_CNT + PLL_CNT + TOP_05B
}

fn d05b_flat(k: &str) -> String {
    domains(k, "", "")
        + PLL
        + CORE_CNT
        + "
pub module Top {
    in  osc : clock @Osc
    out q   : u8 @Core
    let p = Pll { refclk: osc }
    let c = CoreCnt { clk: p.c0 }
    q = c.q
}
"
}

/// 06r1: a raw reset in Top, automatic resets in the children.
fn d06r1(k: &str) -> String {
    domains(k, "", "") + PLL + CORE_CNT + OSC_CHILD + PLL_CNT + &top("PllCnt", Some(k), "")
}

fn d06r1_flat(k: &str) -> String {
    domains(k, "", "") + PLL + CORE_CNT + OSC_CHILD + &flat_top(Some(k), FLAT_PLL_CNT, "c.q")
}

/// 09 (#495, ADR-0159): the PLL wrapper passes the PLL clock out
/// (`c0 = p.c0`) and runs its counter on its own clock output.
const PLL_OUT: &str = "
module PllOut {
    in  refclk : clock @Osc
    out c0     : clock @Core
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    c0 = p.c0
    reg r : u8 = 0
    on c0 { r <= r + 1 }
    q = r
}
";

fn d09(k: &str) -> String {
    domains(k, "", "") + PLL + OSC_CHILD + PLL_OUT + &top("PllOut", None, "")
}

/// 09r: 09 with a raw reset in Top; the flat form is 06r1's.
fn d09r(k: &str) -> String {
    domains(k, "", "") + PLL + OSC_CHILD + PLL_OUT + &top("PllOut", Some(k), "")
}

/// 09w: the wrapper passes the PLL clock out and nothing else; Top runs the
/// counter on the wrapper's clock output `w.c0`.
fn d09w(k: &str) -> String {
    domains(k, "", "")
        + PLL
        + CORE_CNT
        + OSC_CHILD
        + "
module PllWrap {
    in  refclk : clock @Osc
    out c0     : clock @Core
    let p = Pll { refclk: refclk }
    c0 = p.c0
}
" + &flat_top(
        None,
        "    let w = PllWrap { refclk: osc }\n    let c = CoreCnt { clk: w.c0 }\n",
        "c.q",
    )
}

/// 06r3: the measured way out: a raw reset port at every level down to
/// the module clocked by the PLL output.
fn core_cnt_raw(k: &str) -> String {
    format!(
        "
module CoreCnt {{
    in  rst : reset({k}, active_high)
    in  clk : clock @Core
    out q   : u8 @Core
    reg r : u8 = 0
    on clk {{ r <= r + 1 }}
    q = r
}}
"
    )
}

fn d06r3(k: &str) -> String {
    domains(k, "", "")
        + PLL
        + &core_cnt_raw(k)
        + OSC_CHILD
        + &format!(
            "
module PllCnt {{
    in  rst    : reset({k}, active_high)
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll {{ refclk: refclk }}
    let c = CoreCnt {{ clk: p.c0, rst: rst }}
    q = c.q
}}
"
        )
        + &top("PllCnt", Some(k), ", rst: rst")
}

fn d06r3_flat(k: &str) -> String {
    domains(k, "", "")
        + PLL
        + &core_cnt_raw(k)
        + OSC_CHILD
        + &flat_top(
            Some(k),
            "    let p = Pll { refclk: osc }\n    let c = CoreCnt { clk: p.c0, rst: rst }\n",
            "c.q",
        )
}

/// 07a: Core is `reset = none`; 07b: Osc is.
fn d07(k: &str, osc: &str, core: &str) -> String {
    domains(k, osc, core) + PLL + CORE_CNT + OSC_CHILD + PLL_CNT + &top("PllCnt", None, "")
}

fn d07_flat(k: &str, osc: &str, core: &str) -> String {
    domains(k, osc, core) + PLL + CORE_CNT + OSC_CHILD + &flat_top(None, FLAT_PLL_CNT, "c.q")
}

/// 08: the PLL output is in a domain without a clock edge.
fn d08(k: &str, flat: bool) -> String {
    let header = format!(
        "domain Osc  {{ clock = posedge, reset = {k} active_high, frequency = 50.mhz }}\n\
         domain Edge {{ clock = none, reset = {k} active_high }}\n\
         extern module PllE {{\n    in  refclk : clock @Osc\n    out c0     : clock @Edge\n}}\n"
    );
    let user = "
module EdgeUser {
    in  refclk : clock @Osc
    out q      : bool
    let p = PllE { refclk: refclk }
    q = false
}
";
    let (child, inst) = if flat {
        ("", "    let p = PllE { refclk: osc }\n")
    } else {
        (user, "    let w = EdgeUser { refclk: osc }\n")
    };
    header
        + OSC_CHILD
        + child
        + &format!(
            "
pub module Top {{
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out z   : u8 @Osc
{inst}    let o = OscChild {{ clk: osc, d: d }}
    z = o.q
}}
"
        )
}

type Form = fn(&str) -> String;

/// A hierarchical design and the same design in one module.
struct Pair {
    name: &'static str,
    hier: Form,
    flat: Form,
    /// Codes only the hierarchical form adds, async and sync.
    extra_async: &'static [&'static str],
    extra_sync: &'static [&'static str],
    reason: &'static str,
}

const PAIRS: &[Pair] = &[
    Pair {
        name: "01 issue",
        hier: d01,
        flat: d00,
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "02 counter below a middle module",
        hier: d02,
        flat: d00,
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "03 PLL in a grandchild",
        hier: d03,
        flat: d00,
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "04 two PLLs of one domain",
        hier: d04,
        flat: d04_flat,
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "04u two PLL outputs without a domain",
        hier: d04u,
        flat: d04u_flat,
        extra_async: &["W3010"],
        extra_sync: &[],
        reason: "the child shares its reset between its two clocks: W3010 in the child, as in 0.1.10 \
         (async: the two outputs have the generated sync reset); in one module the three clocks \
         are one diagnostic",
    },
    Pair {
        name: "05 the child's input clock drives a register too",
        hier: d05,
        flat: d05_flat,
        extra_async: &["W3009"],
        extra_sync: &[],
        reason: "the sharing of refclk and p.c0 is reported in the child, which holds both (E3003); Top \
         then keeps the W3009 of a root module, as in 0.1.10",
    },
    Pair {
        name: "05b the reset reaches the PLL clock only",
        hier: d05b,
        flat: d05b_flat,
        extra_async: &["W3009"],
        extra_sync: &[],
        reason: "W3009 of Top names osc, bound to the child (ADR-0158 limits, as in 0.1.10)",
    },
    Pair {
        name: "06r1 a raw reset in Top",
        hier: d06r1,
        flat: d06r1_flat,
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "06r3 a raw reset port at every level",
        hier: d06r3,
        flat: d06r3_flat,
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "07a Core is reset = none",
        hier: |k| d07(k, "", "reset = none"),
        flat: |k| d07_flat(k, "", "reset = none"),
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "07b Osc is reset = none",
        hier: |k| d07(k, "reset = none", ""),
        flat: |k| d07_flat(k, "reset = none", ""),
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "08 a PLL output without a clock edge",
        hier: |k| d08(k, false),
        flat: |k| d08(k, true),
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "09 the wrapper runs its counter on its own clock output (#495)",
        hier: d09,
        flat: d00,
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "09r 09 with a raw reset in Top (#495)",
        hier: d09r,
        flat: d06r1_flat,
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
    Pair {
        name: "09w the wrapper passes the PLL clock out to Top (#495)",
        hier: d09w,
        flat: d00,
        extra_async: &[],
        extra_sync: &[],
        reason: "",
    },
];

#[test]
fn hierarchical_and_flat_forms_get_the_same_codes() {
    let mut bad = Vec::new();
    let mut report = String::new();
    for (i, p) in PAIRS.iter().enumerate() {
        let Pair {
            name,
            hier,
            flat,
            reason,
            ..
        } = p;
        for (kind, extra) in [("async", p.extra_async), ("sync", p.extra_sync)] {
            assert!(extra.is_empty() || !reason.is_empty(), "{name}: gerekçe");
            let h = code_set(&check(&format!("h{i}{kind}"), &hier(kind)));
            let mut f = code_set(&check(&format!("f{i}{kind}"), &flat(kind)));
            f.extend(extra.iter().map(|c| c.to_string()));
            report.push_str(&format!("{name} ({kind}): {h:?} / {f:?}\n"));
            if h != f {
                bad.push(format!(
                    "{name} ({kind}): hierarchical {h:?}, flat (+ listed) {f:?}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}\n---\n{report}", bad.join("\n"));
}

#[test]
fn issue_forms_get_the_flat_diagnostic_by_hand() {
    // ADR-0065 R5 (async: E3003) and R5' (sync: W3010): `osc` (OscChild)
    // and the PLL output inside the child are two domains on `rst`.
    for (tag, src, name) in [
        ("01", d01 as Form, "'w.p.c0'"),
        ("02", d02, "'w.p.c0'"),
        ("03", d03, "'w.w.p.c0'"),
        ("04", d04, "'w.p.c0'"),
    ] {
        let a = check(&format!("{tag}a"), &src("async"));
        assert_eq!(codes(&a), ["E3003"], "{tag} async: {a:?}");
        let s = check(&format!("{tag}s"), &src("sync"));
        assert_eq!(codes(&s), ["W3010"], "{tag} sync: {s:?}");
        assert!(
            s[0].message.contains(&format!("('osc', {name})")),
            "{tag}: {}",
            s[0].message
        );
    }
    // Raw reset in Top (sv-mapping.md sec. 7.1 step 3): E4011 on `w`.
    for kind in ["async", "sync"] {
        let d = check(&format!("06r1{kind}"), &d06r1(kind));
        assert_eq!(codes(&d), ["E4011"], "{kind}: {d:?}");
        assert!(
            d[0].message
                .contains("'rst' on 'w.p.c0', a clock inside it")
                && d[0].message.contains("module 'Top'"),
            "{}",
            d[0].message
        );
    }
}

#[test]
fn a_clock_output_of_a_volt_child_samples_like_an_extern_one() {
    // #495 (ADR-0159, ADR-0150 rule 2): the clock output `c0` of instance
    // `w` is `w.c0` in Top, of domain Core, as `p.c0` of an extern PLL is.
    // 09: the counter inside the wrapper runs on c0; 09w: Top's counter
    // runs on w.c0. With `osc` (OscChild) both are two domains on `rst`:
    // E3003 async (R5), W3010 sync (R5').
    for (tag, src) in [("09", d09 as Form), ("09w", d09w)] {
        let a = check(&format!("{tag}a"), &src("async"));
        assert_eq!(codes(&a), ["E3003"], "{tag} async: {a:?}");
        let s = check(&format!("{tag}s"), &src("sync"));
        assert_eq!(codes(&s), ["W3010"], "{tag} sync: {s:?}");
        assert!(
            s[0].message.contains("('osc', 'w.c0')"),
            "{tag}: {}",
            s[0].message
        );
    }
    // `co @ci` (a clock buffer): the output is the clock bound to `ci`, one
    // clock with `osc`; nothing is shared.
    for kind in ["async", "sync"] {
        // W3009 (async): the root contract of Top on its one clock (R1).
        let src = format!(
            "domain Osc {{ clock = posedge, reset = {kind} active_high, frequency = 50.mhz }}\n"
        ) + OSC_CHILD
            + "
module OscBuf {
    in  ci : clock @Osc
    out co : clock @ci
    out q  : u8 @Osc
    co = ci
    reg r : u8 = 0
    on co { r <= r + 1 }
    q = r
}
pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Osc
    out z   : u8 @Osc
    let b = OscBuf { ci: osc }
    let o = OscChild { clk: osc, d: d }
    q = b.q
    z = o.q
}
";
        let d = check(&format!("09b{kind}"), &src);
        let want: &[&str] = if kind == "async" { &["W3009"] } else { &[] };
        assert_eq!(codes(&d), want, "{kind}: {d:?}");
    }
}

#[test]
fn correct_designs_stay_clean() {
    // The way out (06r3), reset = none (07a sync), a clock without an
    // edge (08 sync), the PLL clock alone (05b sync) and the child's own
    // input clock (05: one diagnostic, in the child).
    for (tag, src) in [
        ("06r3a", d06r3("async")),
        ("06r3s", d06r3("sync")),
        ("07as", d07("sync", "", "reset = none")),
        ("08s", d08("sync", false)),
        ("05bs", d05b("sync")),
    ] {
        let d = check(tag, &src);
        assert!(d.is_empty(), "{tag}: {d:?}");
    }
    // Async 05b: W3009 only (the root contract of Top), no sharing.
    let d = check("05ba", &d05b("async"));
    assert_eq!(codes(&d), ["W3009"], "{d:?}");
    // 05: the child holds both clocks; its E3003 is the one diagnostic of
    // the sharing (Top does not repeat it).
    let d = check("05a", &d05("async"));
    assert_eq!(codes(&d), ["E3003", "W3009"], "{d:?}");
    assert!(d.iter().any(|d| d.message.contains("2 clock domains")));
    let d = check("05s", &d05("sync"));
    assert_eq!(codes(&d), ["W3010"], "{d:?}");
    assert!(
        d[0].message.contains("('refclk', 'p.c0')"),
        "{}",
        d[0].message
    );
}

#[test]
fn a_sharing_reported_in_the_child_is_not_repeated_with_the_parents_clock() {
    // 05 with OscChild on osc in Top: the clocks of `rst` in Top are osc
    // and w.p.c0, both among the samplers of `w` (refclk, p.c0), whose
    // E3003 names them already.
    let src = domains("async", "", "")
        + PLL
        + CORE_CNT
        + OSC_CHILD
        + PLL_MIX
        + "
pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    out y   : u8 @Osc
    let w = PllMix { refclk: osc, d: d }
    let o = OscChild { clk: osc, d: d }
    q = w.q
    z = w.z
    y = o.q
}
";
    let d = check("05o", &src);
    assert_eq!(codes(&d), ["E3003", "W3009"], "{d:?}");
    // A clock of a third domain in Top is not among them: Top reports the
    // sharing of `rst` by fclk, osc and w.p.c0.
    let src = src
        .replace(OSC_CHILD, "")
        .replace(
            "domain Core",
            "domain Fast { clock = posedge, reset = async active_high }\ndomain Core",
        )
        .replace(
            "    in  osc : clock @Osc\n",
            "    in  osc : clock @Osc\n    in  fclk : clock @Fast\n",
        )
        .replace("    out y   : u8 @Osc\n", "    out y   : u8 @Fast\n")
        .replace(
            "    let o = OscChild { clk: osc, d: d }\n    q = w.q\n    z = w.z\n    y = o.q\n",
            "    reg f : u8 @Fast = 0\n    on fclk { f <= f + 1 }\n    q = w.q\n    z = w.z\n    y = f\n",
        );
    let d = check("05f", &src);
    assert_eq!(codes(&d), ["E3003", "E3003"], "{d:?}");
    assert!(
        d.iter().any(|d| d.message.contains("3 clock domains")),
        "{d:?}"
    );
}

#[test]
fn a_child_without_an_automatic_reset_port_brings_no_sampler() {
    // 06r4: PllCntR feeds all its clocks from a raw port, so it has no
    // automatic `rst`; its counter on p.c0 is E4011 in PllCntR (sv-mapping
    // sec. 7.1 step 3) and Top binds no automatic reset to it: no E3003.
    let src = domains("async", "", "")
        + PLL
        + CORE_CNT
        + OSC_CHILD
        + "
module PllCntR {
    in  rst    : reset(async, active_high)
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    let c = CoreCnt { clk: p.c0 }
    q = c.q
}
" + &top("PllCntR", None, "");
    let d = check("06r4", &src);
    assert_eq!(codes(&d), ["E4011", "E4011", "W3009"], "{d:?}");
}

#[test]
fn a_child_without_an_inner_sampler_keeps_the_conservative_count() {
    // ADR-0158 A-narrow: a child that samples the reset on its clock
    // ports only is not summarized; a clock bound to it samples the reset
    // in the parent (sv-mapping.md sec. 7.1, conservative), as before.
    // Passive's clock port drives nothing, Top's own PLL output drives
    // CoreCnt: osc and p.c0 on one async `rst`, E3003 (unchanged).
    let src = domains("async", "", "")
        + PLL
        + CORE_CNT
        + "
module Passive {
    in  _clk : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Osc
    q = d
}
pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    let p = Pll { refclk: osc }
    let c = CoreCnt { clk: p.c0 }
    let s = Passive { _clk: osc, d: d }
    q = c.q
    z = s.q
}
";
    let d = check("passive", &src);
    assert_eq!(codes(&d), ["E3003"], "{d:?}");
}

/// The E3003/W3010 help of 01 and 03, applied as written: Top declares
/// the raw reset, every module on the route gets a raw port of the same
/// kind and its instance binds `rst: rst`.
#[test]
fn help_of_the_shared_reset_round_trips() {
    for kind in ["async", "sync"] {
        let d = check(&format!("h01{kind}"), &d01(kind));
        assert_eq!(d.len(), 1, "{d:?}");
        let help = &d[0].help;
        let decl = format!("in rst : reset({kind}, active_high)");
        assert!(help.contains(&format!("({decl})")), "{help}");
        assert!(
            help.contains(
                "module 'PllCnt' (instance 'w'), module 'CoreCnt' (instance 'w.c'); the last"
            ),
            "{help}"
        );
        // Applied: d06r3 is that design.
        let fixed = d01(kind)
            .replace(
                "module CoreCnt {\n",
                &format!("module CoreCnt {{\n    {decl}\n"),
            )
            .replace(
                "module PllCnt {\n",
                &format!("module PllCnt {{\n    {decl}\n"),
            )
            .replace("CoreCnt { clk: p.c0 }", "CoreCnt { clk: p.c0, rst: rst }")
            .replace(
                "pub module Top {\n",
                &format!("pub module Top {{\n    {decl}\n"),
            )
            .replace("PllCnt { refclk: osc }", "PllCnt { refclk: osc, rst: rst }");
        let d = check(&format!("h01{kind}fix"), &fixed);
        assert!(d.is_empty(), "{kind}: {d:?}\n{fixed}");

        let d = check(&format!("h03{kind}"), &d03(kind));
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(
            d[0].help.contains(
                "module 'Outer' (instance 'w'), module 'PllCnt' (instance 'w.w'), \
                 module 'CoreCnt' (instance 'w.w.c')"
            ),
            "{}",
            d[0].help
        );
        let fixed = d03(kind)
            .replace(
                "module CoreCnt {\n",
                &format!("module CoreCnt {{\n    {decl}\n"),
            )
            .replace(
                "module PllCnt {\n",
                &format!("module PllCnt {{\n    {decl}\n"),
            )
            .replace(
                "module Outer {\n",
                &format!("module Outer {{\n    {decl}\n"),
            )
            .replace("CoreCnt { clk: p.c0 }", "CoreCnt { clk: p.c0, rst: rst }")
            .replace(
                "PllCnt { refclk: refclk }",
                "PllCnt { refclk: refclk, rst: rst }",
            )
            .replace(
                "pub module Top {\n",
                &format!("pub module Top {{\n    {decl}\n"),
            )
            .replace("Outer { refclk: osc }", "Outer { refclk: osc, rst: rst }");
        let d = check(&format!("h03{kind}fix"), &fixed);
        assert!(d.is_empty(), "{kind}: {d:?}\n{fixed}");
    }
}

/// The E4011 help of 06r1, applied as written.
#[test]
fn help_of_the_raw_reset_on_a_clock_inside_a_child_round_trips() {
    for kind in ["async", "sync"] {
        let src = d06r1(kind).replace("    in  rst : reset", "    in  ext_rst : reset");
        let d = check(&format!("r{kind}"), &src);
        assert_eq!(codes(&d), ["E4011"], "{d:?}");
        let decl = format!("in rst : reset({kind}, active_high)");
        let help = &d[0].help;
        for line in [
            format!("    {decl}    (in module 'PllCnt')"),
            "    rst: ext_rst    (in the binding of 'w')".to_string(),
            format!("    {decl}    (in module 'CoreCnt')"),
            "    rst: rst    (in the binding of 'w.c')".to_string(),
        ] {
            assert!(help.lines().any(|l| l == line), "{line:?}\n{help}");
        }
        let fixed = src
            .replace(
                "module CoreCnt {\n",
                &format!("module CoreCnt {{\n    {decl}\n"),
            )
            .replace(
                "module PllCnt {\n",
                &format!("module PllCnt {{\n    {decl}\n"),
            )
            .replace("CoreCnt { clk: p.c0 }", "CoreCnt { clk: p.c0, rst: rst }")
            .replace(
                "PllCnt { refclk: osc }",
                "PllCnt { refclk: osc, rst: ext_rst }",
            );
        let d = check(&format!("r{kind}fix"), &fixed);
        assert!(d.is_empty(), "{kind}: {d:?}\n{fixed}");
    }
}

/// The ui/fail files of #539: exactly their code, on the marked line.
#[test]
fn ui_fail_files_report_their_code_on_the_marked_line() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/ui/fail");
    for (file, code) in [
        ("391_child_instance_clock_shared_reset.volt", "E3003"),
        ("392_child_instance_clock_raw_reset.volt", "E4011"),
    ] {
        let src = std::fs::read_to_string(root.join(file)).expect("okunmalı");
        assert_eq!(src.lines().next(), Some(format!("//~ {code}").as_str()));
        let line = src
            .lines()
            .position(|l| l.trim_start().starts_with("//~^ ERROR"))
            .expect("işaret") as u64;
        let d = check(file, &src);
        let got: Vec<(&str, u64)> = d.iter().map(|d| (d.code.as_str(), d.line)).collect();
        assert_eq!(got, [(code, line)], "{file}: {d:?}");
    }
}

#[test]
fn a_child_clock_port_fed_by_a_raw_reset_in_the_parent_samples_no_automatic_reset() {
    // Top feeds Osc from a raw port (`@Osc`, ADR-0065 sec. 1); Fast has
    // the automatic `rst`. The child's refclk is bound to osc: its
    // registers get the release chain of osc, not `rst` (sv-mapping.md
    // sec. 7.1 step 2). `rst` of Top is sampled by fclk and by w.p.c0
    // (ADR-0158): two domains, E3003, as in one module (fclk and p.c0).
    // The child shares its own `rst` between refclk and p.c0: E3003 there.
    let head = "domain Fast { clock = posedge, reset = async active_high }\n".to_string()
        + &domains("async", "", "")
        + PLL
        + CORE_CNT;
    let top = |inner: &str, q: &str| {
        format!(
            "
pub module Top {{
    in  rst_osc : reset(async, active_high) @Osc
    in  osc  : clock @Osc
    in  fclk : clock @Fast
    in  d    : u8 @Osc
    out q    : u8 @Core
    out y    : u8 @Fast
    reg f : u8 = 0
    on fclk {{ f <= f + 1 }}
{inner}    q = {q}
    y = f
}}
"
        )
    };
    let hier = head.clone() + PLL_MIX + &top("    let w = PllMix { refclk: osc, d: d }\n", "w.q");
    let flat = head + &top(FLAT_PLL_CNT, "c.q");
    let d = check("fedh", &hier);
    assert_eq!(codes(&d), ["E3003", "E3003"], "{d:?}");
    let top_diag = d
        .iter()
        .find(|d| d.message.contains("2 clock domains") && d.help.contains("'w.p.c0'"))
        .unwrap_or_else(|| panic!("{d:?}"));
    assert!(
        top_diag.help.contains("module 'PllMix' (instance 'w')"),
        "{}",
        top_diag.help
    );
    // The flat form does not read `d` (PllMix's register on refclk is
    // fed by the raw port there): W1001 aside, E3003.
    let f = check("fedf", &flat);
    let f: Vec<Diag> = f.into_iter().filter(|d| d.code != "W1001").collect();
    assert_eq!(codes(&f), ["E3003"], "{f:?}");
    assert!(f[0].message.contains("2 clock domains"), "{}", f[0].message);
}

#[test]
fn the_order_of_the_module_declarations_does_not_change_the_codes() {
    // A module's samplers are computed after its children's (ADR-0158),
    // whatever order the source declares them in: 01 and 03 with Top
    // declared first and every child after its parent get the codes of
    // the child-first order (E3003 async, W3010 sync).
    for kind in ["async", "sync"] {
        let want = if kind == "async" { "E3003" } else { "W3010" };
        let d01r =
            domains(kind, "", "") + &top("PllCnt", None, "") + PLL_CNT + OSC_CHILD + CORE_CNT + PLL;
        let d = check(&format!("o01{kind}"), &d01r);
        assert_eq!(codes(&d), [want], "{kind}: {d:?}");
        let d03r = domains(kind, "", "")
            + &top("Outer", None, "")
            + OUTER
            + PLL_CNT
            + OSC_CHILD
            + CORE_CNT
            + PLL;
        let d = check(&format!("o03{kind}"), &d03r);
        assert_eq!(codes(&d), [want], "{kind}: {d:?}");
    }
}

/// A clock buffer: its output is annotated with its input clock, so the
/// two are one clock (ADR-0150: the clock's identity is its domain).
const BUF_CNT: &str = "
extern module Buf {
    in  refclk : clock
    out c0     : clock @refclk
}
module Cnt {
    in  clk : clock
    out q   : u8
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}
";

#[test]
fn a_child_clock_buffered_from_its_clock_port_is_the_clock_bound_to_that_port() {
    // The child's p.c0 is in the implicit domain of its clock port clk
    // (`@refclk`), so in Top it is the clock Top binds to clk, the clock
    // Top's own register runs on: one clock samples `rst`, no sharing, as
    // in one module. Counted as a clock of its own, p.c0 would share
    // `rst` with clk (W3010: the implicit domain's reset is sync).
    let hier = BUF_CNT.to_string()
        + "
module W {
    in  clk : clock
    out q   : u8
    let p = Buf { refclk: clk }
    let c = Cnt { clk: p.c0 }
    q = c.q
}
pub module Top {
    in  clk : clock
    out q   : u8
    out z   : u8
    reg r : u8 = 0
    on clk { r <= r + 1 }
    let w = W { clk: clk }
    q = w.q
    z = r
}
";
    let flat = BUF_CNT.to_string()
        + "
pub module Top {
    in  clk : clock
    out q   : u8
    out z   : u8
    reg r : u8 = 0
    on clk { r <= r + 1 }
    let p = Buf { refclk: clk }
    let c = Cnt { clk: p.c0 }
    q = c.q
    z = r
}
";
    for (tag, src) in [("bufh", &hier), ("buff", &flat)] {
        let d = check(tag, src);
        assert!(d.is_empty(), "{tag}: {d:?}");
    }
    // Without the buffer annotation p.c0 is a clock of its own: W3010 in
    // both forms (the check sees the samplers at all; the output q of p.c0
    // now crosses into clk, E3001, beside it).
    for (tag, src) in [("bufuh", &hier), ("bufuf", &flat)] {
        let src = src.replace("out c0     : clock @refclk", "out c0     : clock");
        let d = check(tag, &src);
        assert!(code_set(&d).contains("W3010"), "{tag}: {d:?}");
    }
}

#[test]
fn a_parent_clock_known_through_the_child_keeps_its_reset_label() {
    // 05f: osc is bound to w only; Top counts it through w's samplers.
    // The E3003 of Top labels the reset of each domain that samples `rst`,
    // as the one-module form does: Osc's (line 1) and Fast's (line 2).
    let src = "domain Osc  { clock = posedge, reset = async active_high, frequency = 50.mhz }\n\
               domain Fast { clock = posedge, reset = async active_high }\n\
               domain Core { clock = posedge, reset = async active_high, frequency = 100.mhz }\n"
        .to_string()
        + PLL
        + CORE_CNT
        + PLL_MIX
        + "
pub module Top {
    in  osc  : clock @Osc
    in  fclk : clock @Fast
    in  d    : u8 @Osc
    out q    : u8 @Core
    out z    : u8 @Osc
    out y    : u8 @Fast
    let w = PllMix { refclk: osc, d: d }
    reg f : u8 @Fast = 0
    on fclk { f <= f + 1 }
    q = w.q
    z = w.z
    y = f
}
";
    let d = check("label", &src);
    assert_eq!(codes(&d), ["E3003", "E3003"], "{d:?}");
    let top = d
        .iter()
        .find(|d| d.message.contains("3 clock domains"))
        .unwrap_or_else(|| panic!("{d:?}"));
    for line in [1, 2] {
        assert!(
            top.labels
                .iter()
                .any(|(l, text)| *l == line && text.contains("'rst'")),
            "line {line}: {:?}",
            top.labels
        );
    }
}

/// PllU and Cnt of 04u in Top, PllCnt of 01 as Top's child.
fn mixed(k: &str, child: bool) -> String {
    let w = if child {
        "    let w = PllCnt { refclk: osc }\n    q = w.q\n"
    } else {
        "    let o = OscChild { clk: osc, d: d }\n    q = o.q\n"
    };
    domains(k, "", "")
        + PLL
        + CORE_CNT
        + OSC_CHILD
        + PLL_CNT
        + PLLU_CNT
        + &format!(
            "
pub module Top {{
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8
    out z   : u8
    let p = PllU {{ refclk: osc }}
    let c = Cnt {{ clk: p.c0 }}
{w}    z = c.q
}}
"
        )
}

#[test]
fn the_help_of_a_sharing_names_the_route_to_every_clock() {
    // Top's `rst` is sampled by p.c0 of its own PLL (on instance c) and by
    // w.p.c0 inside w. Neither can get a synchronizer in Top: each gets
    // its own child with the raw reset (ADR-0150 decision 5, one such
    // child per clock), so the help names both routes: c on p.c0, and the
    // route into w. Before #515 it named the route into w alone; applied,
    // c got E4011 (the round trip is in instance_clock_reset_help_tests).
    // Only the sharing diagnostic is asked about here.
    let shared = |tag: &str, src: &str, want: &str| -> String {
        let d = check(tag, src);
        let hits: Vec<&Diag> = d.iter().filter(|d| d.code == want).collect();
        assert_eq!(hits.len(), 1, "{tag}: {d:?}");
        hits[0].help.clone()
    };
    for kind in ["async", "sync"] {
        let want = if kind == "async" { "E3003" } else { "W3010" };
        let help = &shared(&format!("mix{kind}"), &mixed(kind, true), want);
        assert!(
            help.starts_with(
                "'p.c0' and 'w.p.c0' are clocks of instance outputs or inside instances"
            ),
            "{help}"
        );
        for line in [
            "    'p.c0': give module 'Cnt' (instance 'c') a raw reset port of the same kind and \
             bind it (rst: rst)",
            "    'w.p.c0': give every module on the way down a raw reset port of the same kind, \
             bound at each level (rst: rst): module 'PllCnt' (instance 'w'), module 'CoreCnt' \
             (instance 'w.c')",
        ] {
            assert!(help.lines().any(|l| l == line), "{line:?}\n{help}");
        }
        // With no clock inside a child, the help is the one of the
        // instance output (#515): p.c0 on c, osc on OscChild.
        let help = &shared(&format!("out{kind}"), &mixed(kind, false), want);
        assert!(
            help.contains("'p.c0' is the clock of an instance output")
                && help.contains("(instance 'c')"),
            "{help}"
        );
    }
}
