//! Design-specific mutations: hazards that need more than a pattern to
//! write (a leak through a function, a second reset synchronizer in a
//! child), each with its near-miss twin where one exists. Every `find`
//! must occur exactly once in the design; when a design changes so that
//! it does not, the test fails and names the mutation.

pub struct Special {
    pub kind: &'static str,
    pub design: &'static str,
    pub site: &'static str,
    pub edits: &'static [(&'static str, &'static str)],
    /// Expected codes (hazard) or allowed codes (near miss).
    pub codes: &'static [&'static str],
    pub near_miss: bool,
    /// The specification rule behind `codes`.
    pub spec: &'static str,
}

const UI13: &str = "tests/ui/pass/13_cdc_correct_bridge.volt";
const UI71: &str = "tests/ui/pass/71_declassify.volt";
const UI2111: &str = "tests/ui/pass/2111_trust_annotated_secret_wire_and_let.volt";
const MIX2111: &str = "    mix = l";
const UI83: &str = "tests/ui/pass/83_rdc_raw_reset_two_clocks.volt";
const UI85: &str = "tests/ui/pass/85_rdc_raw_reset_hierarchy.volt";
const KEY_STORE: &str = "examples/crypto/key_store.volt";
const BOARD_LED: &str = "book/src/cookbook/reset-sync.md#board_led.volt";
const PRESS: &str = "book/src/cookbook/existing-project.md#press_counter.volt";
const HYBRID: &str = "examples/hybrid_accel/hybrid_top.volt";
const UI62: &str = "tests/ui/pass/62_extern_domains.volt";
const UI107: &str = "tests/ui/pass/107_struct_sync_contracts.volt";
const UI130: &str = "tests/ui/pass/130_domain_annotations.volt";
const UI168: &str = "tests/ui/pass/168_extern_pll_clock_domains.volt";
const UI174: &str = "tests/ui/pass/174_raw_reset_to_child_pll_clock.volt";
const UI177: &str = "tests/ui/pass/177_volt_pll_wrapper_clock_output.volt";
/// UI174's raw reset ports of PllCnt and CoreCnt and their bindings.
const UI174_CHILD_RAW: [(&str, &str); 3] = [
    (
        "module CoreCnt {
    in  rst : reset(async, active_high)
",
        "module CoreCnt {
",
    ),
    (
        "    in  rst    : reset(async, active_high)
",
        "",
    ),
    (
        "    let c = CoreCnt { clk: p.c0, rst: rst }",
        "    let c = CoreCnt { clk: p.c0 }",
    ),
];
const UI778: &str = "tests/ui/pass/778_type_names_in_their_places.volt";
const UI119: &str = "tests/ui/pass/119_match_expr_module.volt";
const NOT_A_VALUE: &str = "type-inference.md 3.2 (an expression that is a name has the type of the value the name stands for), #778: the name of a type or a module stands for no value; the mismatch is E2003";
const LITERAL_OPERAND: &str = "type-inference.md 4 (an unsuffixed literal must fit the type its context gives it, E2010) and ADR-0025 (u8 + u8 into a u8 target is computed at 8 bits), #786";
const LITERAL_TREE: &str = "type-inference.md 4 (an unsuffixed literal must fit the type its context gives it, E2010) and ADR-0197 (the value of a tree of literals is exact, whatever its operators), #793";
const LAST130: &str = "    reg last : bool @Fast = false";
const RESET_VALUE: &str = "ADR-0151 (ADR-0077 Decision 4 for every register): the reset value of a register is a compile-time constant; a signal there is E2021";
const PLL_C0: &str = "    out c0     : clock @Fast";
const DERIVED: &str = "ADR-0150 rule 1 + domain-inference.md K8/K6: an instance's clock output without an annotation, or with a symbolic domain nothing binds, is a new domain per instance (p.c0); s.q follows Sink's dst_clk, bound to p.c0, and y is @Fast: E3001";
const SLOW13: &str = "    slow_flag = sync(fast_flag, slow_clk)";
const UI44: &str = "tests/ui/pass/44_delayed_aligned.volt";
const UI57: &str = "tests/ui/pass/57_mmio_basic.volt";
const UI58: &str = "tests/ui/pass/58_mmio_access_control.volt";
const UI66: &str = "tests/ui/pass/66_handshake_basic.volt";
const UI68: &str = "tests/ui/pass/68_inout_bidirectional.volt";
const NAME_TWICE: &str =
    "name-resolution.md sec. 6 (two declarations of one name in one scope: E1003)";
const TXV: &str = "    tx.valid = valid_r";
const E4007: &str = "ADR-0050 §4 (valid reaches ready through continuous assignments, lets, comb blocks or conditions: E4007)";

// ── instance boundaries (#189, #193) ─────────────────────────────────
const CDC13: &str = "module CdcBridge {";
const SLOW_PORT13: &str = "    out slow_flag : bool  @Slow";
const PRODUCER66: &str = "module Producer {";
const K5_CHILD: &str = "domain-inference.md K5 (a combinational path keeps the join of its operands) + K2 (a clockless module is purely combinational) + K8: E3001";
const E4007_INST: &str = "ADR-0050 §4 (valid must not depend combinationally on ready, AXI A3.3.1): the instance carries the path, the deadlock is the same: E4007";
const E4007_ARB: &str =
    "docs/stdlib.md (the arbiter's grant is combinational in req, same cycle) + ADR-0050 §4: E4007";
const K5_COND: &str = "domain-inference.md K5 last paragraph / ADR-0083 Karar 8 (a condition, subject or guard is an operand: E3001)";

const STATUS: &str = "    status = declassify(key_r != 0, \"key presence only\")";
const K11: &str =
    "domain-inference.md K11 / ADR-0052 §2 (a secret value reaches a public output: E3009)";
const K11_SAFE: &str = "ADR-0052 §4 (declassify is the legal downgrade; it adds its W3008 record)";
const ANNOTATED_K11: &str = "domain-inference.md K1 (ADR-0088: the annotation of a wire or let fixes its domain) + K11 / ADR-0052 §2 (its level is the annotated domain's: a secret written into it is E3009)";
/// Probe with an unclassified input and a public output (#210).
const PROBE_PUB_OUT: &str =
    "module Probe {\n    in  a : u8\n    out y : bool @Debug\n    y = a != 0\n}\n\nmodule KeyPresence {";
const K11_UNCLASSIFIED_INPUT: &str = "domain-inference.md K11 (an unclassified signal takes the highest level written to it; binding the secret key_r to Probe's unclassified input writes a secret into it) + K11 assignment into a public output (y = a != 0, or z = b != 0 one instance down): E3009 (#210)";

// ── field-init shorthand (#204) ──────────────────────────────────────
const KEY71: &str = "module KeyPresence {";
const BOTH44: &str = "    let both  = s1_d2 + s2";
const TIMED44: &str = "@strict_timing\nmodule DelayedAligned {";
const SH_K5: &str = "grammar-full.ebnf FieldInit (`x` is `x: x`, #204) + domain-inference.md K5 (a struct literal joins its fields) + K6: E3001";
const SH_K5_CHILD: &str = "grammar-full.ebnf PortBind (`x` is `x: x`, #204) + domain-inference.md K5, K2, K8 (a clockless child keeps the join of its inputs): E3001";
const SH_K11: &str = "grammar-full.ebnf FieldInit (`x` is `x: x`, #204) + domain-inference.md K11 / ADR-0052 §2 (a secret field reaches a public output): E3009";
const SH_E4007: &str = "grammar-full.ebnf FieldInit (`x` is `x: x`, #204) + ADR-0050 §4 (valid reads a literal that reads ready): E4007";
const SH_E5010: &str = "grammar-full.ebnf FieldInit (`x` is `x: x`, #204) + ADR-0037 (a literal of a 1-cycle and a 2-cycle value under @strict_timing): E5010";

// ── generic Trit parameters (#484, #485, #697; ADR-0176) ─────────────
const UI4841: &str = "tests/ui/pass/4841_generic_trit_alias.volt";
const UI6971: &str = "tests/ui/pass/6971_generic_trit_in_module_for.volt";
const TRIT_INDEX: &str = "type-inference.md sec. 3.2 (a generic parameter declared `Trit` is a Trit wherever it is read; an alias names its target type) + sec. 3.5 / ADR-0146 (a Trit is not an index: E2003)";
const TRIT_SET: &str = "ADR-0003 (the value set of Trit is {-1, 0, +1}) + type-inference.md sec. 3.2 (an argument outside the set gets E2011, as a literal in a Trit context does)";
const TRIT_ASSIGN: &str = "type-inference.md sec. 3.2 (a generic parameter declared `Trit` is a Trit wherever it is read) + sec. 5 (a Trit is not assignable to iN: E2003)";

pub const SPECIALS: &[Special] = &[
    // ── a generic parameter declared through an alias of Trit (#484), an
    //    argument outside the value set for a parameter the module does not
    //    read (#485) and a parameter read in a module-level `for` (#697):
    //    before the fixes each of these compiled and the hardware took the
    //    parameter for an integer ─────────────────────────────────────────
    Special {
        kind: "trit.generic-alias",
        design: UI4841,
        site: "Scaled.e = x[S] (S : W)",
        edits: &[("    e = S == 1", "    e = x[S]")],
        codes: &["E2003"],
        near_miss: false,
        spec: TRIT_INDEX,
    },
    Special {
        kind: "trit.generic-alias",
        design: UI4841,
        site: "Chained.y = S (S : V)",
        edits: &[("    let p = -S * x\n    y = p", "    let p = -S * x\n    y = S")],
        codes: &["E2003"],
        near_miss: false,
        spec: TRIT_ASSIGN,
    },
    Special {
        kind: "trit.generic-argument-out-of-set",
        design: UI4841,
        site: "Chained<-2> (S : V, read)",
        edits: &[("Chained<-1>", "Chained<-2>")],
        codes: &["E2011"],
        near_miss: false,
        spec: TRIT_SET,
    },
    Special {
        kind: "trit.generic-argument-out-of-set",
        design: UI4841,
        site: "Idle<-2> (S : W, not read)",
        edits: &[("Idle<-1>", "Idle<-2>")],
        codes: &["E2011"],
        near_miss: false,
        spec: TRIT_SET,
    },
    Special {
        kind: "trit.generic-argument-out-of-set",
        design: UI4841,
        site: "Idle<0> (S : W, not read)",
        edits: &[("Idle<-1>", "Idle<0>")],
        codes: &[],
        near_miss: true,
        spec: TRIT_SET,
    },
    Special {
        kind: "trit.generic-alias",
        design: UI4841,
        site: "Pair.n = K + 1 (K : u8, next to S : W)",
        edits: &[("    n = K\n", "    n = K + 1\n")],
        codes: &[],
        near_miss: true,
        spec: "ADR-0148 sec. 3 (a parameter of an integer type is typed as an unsuffixed literal; the Trit parameter next to it does not change that)",
    },
    Special {
        kind: "trit.generic-in-module-for",
        design: UI6971,
        site: "Taps: ks[i] = x[S] in the for",
        edits: &[("        ks[i] = K + 1", "        ks[i] = x[S] as u8")],
        codes: &["E2003"],
        near_miss: false,
        spec: TRIT_INDEX,
    },
    Special {
        kind: "trit.generic-in-module-for",
        design: UI6971,
        site: "Taps: qs[a + b] = S in the nested for",
        edits: &[("            qs[a + b] = -S * x", "            qs[a + b] = S")],
        codes: &["E2003"],
        near_miss: false,
        spec: TRIT_ASSIGN,
    },
    Special {
        kind: "trit.generic-in-module-for",
        design: UI6971,
        site: "AliasTaps<2, 2> (S : W, read in the for)",
        edits: &[("AliasTaps<2, -1>", "AliasTaps<2, 2>")],
        codes: &["E2011"],
        near_miss: false,
        spec: TRIT_SET,
    },
    Special {
        kind: "trit.generic-in-module-for",
        design: UI6971,
        site: "Taps: ks[i] = K + 2 in the for",
        edits: &[("        ks[i] = K + 1", "        ks[i] = K + 2")],
        codes: &[],
        near_miss: true,
        spec: "ADR-0148 sec. 3 (K : u8 is typed as an unsuffixed literal; `K + 2` is literal arithmetic and fits u8)",
    },
    // ── a signal as a register's reset value (#209): loaded while reset
    //    is asserted, outside the clock-domain and trust checks ──────────
    Special {
        kind: "reset.signal-value",
        design: UI130,
        site: "Annotated.last @Fast = synced (@Slow)",
        edits: &[(LAST130, "    reg last : bool @Fast = synced")],
        codes: &["E2021"],
        near_miss: false,
        spec: RESET_VALUE,
    },
    Special {
        kind: "reset.signal-value",
        design: UI71,
        site: "KeyPresence: reg leak_r : bool = key_r != 0, status = leak_r",
        edits: &[(STATUS, "    reg leak_r : bool = key_r != 0\n    on clk { leak_r <= leak_r }\n    status = leak_r")],
        codes: &["E2021"],
        near_miss: false,
        spec: RESET_VALUE,
    },
    // ── the name of a type or a module where a value belongs (#778) ────
    Special {
        kind: "names.type-as-value",
        design: UI778,
        site: "M: the last arm of z's match gives E, the enum itself",
        edits: &[("_ => 0 }", "_ => E }")],
        codes: &["E2003"],
        near_miss: false,
        spec: NOT_A_VALUE,
    },
    Special {
        kind: "names.type-as-value",
        design: UI778,
        site: "M: r.lo takes Echo, the module, for its instance's output d.b",
        edits: &[("lo: d.b,", "lo: Echo.b,")],
        codes: &["E2003"],
        near_miss: false,
        spec: NOT_A_VALUE,
    },
    // ── a name that is no signal as an assignment target (#781) ───────
    Special {
        kind: "names.assign-to-constant",
        design: UI119,
        site: "MatchExprModule: K, a constant, is assigned beside r4",
        edits: &[("    r4 = K\n", "    r4 = K\n    K = a\n")],
        codes: &["E2003"],
        near_miss: false,
        spec: "type-inference.md 11 (an assignment is a driver of a signal), #781: a constant is no signal; the mismatch is E2003",
    },
    // ── an integer type name of an invalid width (#780) ──────────────
    Special {
        kind: "types.invalid-int-name",
        design: UI119,
        site: "SEL, a constant a match reads, declared as u0",
        edits: &[("const SEL : u2 = 2", "const SEL : u0 = 2")],
        codes: &["E2025"],
        near_miss: false,
        spec: "grammar-full.ebnf (the uN / iN family starts at u1) and const-eval.md (E2025: a width of 0), #780",
    },
    // ── a literal operand cut to the width of a division (#786) ──────
    Special {
        kind: "types.literal-divisor-cut",
        design: UI119,
        site: "MatchExprModule: r2's Add arm divides the u8..u9 sum by 256 in a u8 context",
        edits: &[("AluOp::Add => a + b,", "AluOp::Add => (a + b) / 256,")],
        codes: &["E2010"],
        near_miss: false,
        spec: LITERAL_OPERAND,
    },
    Special {
        kind: "types.literal-divisor-cut",
        design: UI119,
        site: "MatchExprModule: r2's Add arm divides the sum by 255, which fits 8 bits",
        edits: &[("AluOp::Add => a + b,", "AluOp::Add => (a + b) / 255,")],
        codes: &["W2015"],
        near_miss: true,
        spec: LITERAL_OPERAND,
    },
    // ── a tree of literals cut to the width of its place (#793) ──────
    Special {
        kind: "types.literal-tree-cut",
        design: UI119,
        site: "MatchExprModule: r2's Add arm is 256 | 1 = 257 in a u8 context",
        edits: &[("AluOp::Add => a + b,", "AluOp::Add => 256 | 1,")],
        codes: &["E2010"],
        near_miss: false,
        spec: LITERAL_TREE,
    },
    Special {
        kind: "types.literal-tree-cut",
        design: UI119,
        site: "MatchExprModule: r2's Add arm is 254 | 1 = 255, which fits 8 bits",
        edits: &[("AluOp::Add => a + b,", "AluOp::Add => 254 | 1,")],
        codes: &[],
        near_miss: true,
        spec: LITERAL_TREE,
    },
    // ── clock domains ────────────────────────────────────────────────
    // A PLL's clock output loses its declared domain (#208): the value
    // synchronized onto the PLL clock leaks into a @Fast output.
    Special {
        kind: "cdc.leak-derived-clock",
        design: UI168,
        site: "Pll.c0: @Fast dropped",
        edits: &[(PLL_C0, "    out c0     : clock")],
        codes: &["E3001"],
        near_miss: false,
        spec: DERIVED,
    },
    Special {
        kind: "cdc.leak-derived-clock",
        design: UI168,
        site: "Pll.c0: @Fast -> symbolic @PllOut",
        edits: &[(PLL_C0, "    out c0     : clock @PllOut")],
        codes: &["E3001"],
        near_miss: false,
        spec: DERIVED,
    },
    Special {
        kind: "rdc.capture-clock-shared-reset",
        design: UI13,
        site: "CdcBridge: raw ext_rst dropped, Fast and Slow async",
        edits: &[
            ("    in  ext_rst   : reset(sync, active_high)
", ""),
            (
                "domain Fast {
    clock = posedge
    reset = sync active_high",
                "domain Fast {
    clock = posedge
    reset = async active_high",
            ),
            (
                "domain Slow {
    clock = posedge
    reset = sync active_high",
                "domain Slow {
    clock = posedge
    reset = async active_high",
            ),
        ],
        codes: &["E3003"],
        near_miss: false,
        spec: "ADR-0065 R5 + domain-inference.md K8c (ADR-0156, #531): fast_clk drives the capture register of fast_flag and slow_clk the stages; two async domains on one automatic `rst`: E3003",
    },
    // ── a reset sampled on a clock inside a child (#539, ADR-0158) ──
    Special {
        kind: "rdc.reset-on-child-instance-clock",
        design: UI174,
        site: "every raw reset port dropped: Top's automatic rst reaches osc and w.p.c0",
        edits: &[
            UI174_CHILD_RAW[0],
            UI174_CHILD_RAW[1],
            UI174_CHILD_RAW[2],
            (
                "module Top {
    in  rst : reset(async, active_high)
",
                "module Top {
",
            ),
            (
                "    let w = PllCnt { refclk: osc, rst: rst }",
                "    let w = PllCnt { refclk: osc }",
            ),
        ],
        codes: &["E3003"],
        near_miss: false,
        spec: "ADR-0065 R5 + ADR-0150 rule 2 + domain-inference.md K8c (ADR-0158, #539): OscChild runs on osc and CoreCnt, inside PllCnt, on the PLL output w.p.c0; two async domains sample Top's automatic `rst`, as in the same design in one module: E3003",
    },
    Special {
        kind: "rdc.raw-reset-on-child-instance-clock",
        design: UI174,
        site: "raw reset kept in Top, dropped in PllCnt and CoreCnt",
        edits: &[
            UI174_CHILD_RAW[0],
            UI174_CHILD_RAW[1],
            UI174_CHILD_RAW[2],
            (
                "    let w = PllCnt { refclk: osc, rst: rst }",
                "    let w = PllCnt { refclk: osc }",
            ),
        ],
        codes: &["E4011"],
        near_miss: false,
        spec: "sv-mapping.md sec. 7.1 step 3 (ADR-0158, #539): the registers of w run on w.p.c0, the output of a PLL inside it; Top has no reset synchronizer for that clock, as in the same design in one module: E4011",
    },
    // ── a reset sampled on the clock output of a Volt child (#495,
    //    ADR-0159) ────────────────────────────────────────────────────
    Special {
        kind: "rdc.reset-on-child-clock-output",
        design: UI177,
        site: "Osc and Core async; PllWrap counts on its clock output c0, Top on osc",
        edits: &[
            (
                "domain Osc  { clock = posedge, reset = sync active_high",
                "domain Osc  { clock = posedge, reset = async active_high",
            ),
            (
                "reset = none, frequency = 100.mhz",
                "reset = async active_high, frequency = 100.mhz",
            ),
            (
                "    c0 = p.c0
}",
                "    c0 = p.c0
    reg t : u8 = 0
    on c0 { t <= t + 1 }
}",
            ),
            (
                "    out q   : u8 @Core
    let g = ClockGen { refclk: osc }
    let c = Ticker { clk: g.core }
    q = c.q",
                "    out q   : u8 @Osc
    let g = ClockGen { refclk: osc }
    reg z : u8 = 0
    on osc { z <= z + 1 }
    q = z",
            ),
        ],
        codes: &["E3003"],
        near_miss: false,
        spec: "ADR-0065 R5 + ADR-0150 rule 2 + domain-inference.md K8c (ADR-0159, #495): PllWrap runs a register on its clock output c0 (Core), two levels below Top; Top runs one on osc (Osc); two async domains sample Top's automatic `rst`, as with the extern PLL and both registers in one module: E3003",
    },
    Special {
        kind: "cdc.sync-multibit",
        design: UI13,
        site: "fast_flag/slow_flag widened to u4",
        edits: &[
            ("    in  fast_flag : bool  @Fast", "    in  fast_flag : u4    @Fast"),
            ("    out slow_flag : bool  @Slow", "    out slow_flag : u4    @Slow"),
        ],
        codes: &["W3003"],
        near_miss: false,
        spec: "domain-inference.md K9 (multi-bit sync(): W3003)",
    },
    Special {
        kind: "near.constant-crossing",
        design: UI13,
        site: "slow_flag = false",
        edits: &[("    slow_flag = sync(fast_flag, slow_clk)", "    slow_flag = false")],
        // fast_flag is no longer read: W1001 is not a safety code.
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md §1 and K6 (a constant is Timeless and fits every domain)",
    },
    Special {
        kind: "near.constant-crossing",
        design: UI83,
        site: "slow_out = true",
        edits: &[("    slow_out = sync(fast_in, slow_clk)", "    slow_out = true")],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md §1 and K6 (a constant is Timeless and fits every domain)",
    },
    Special {
        kind: "cdc.leak-if-expr",
        design: UI13,
        site: "slow_flag = if fast_flag { true } else { false }",
        edits: &[(SLOW13, "    slow_flag = if fast_flag { true } else { false }")],
        codes: &["E3001"],
        near_miss: false,
        spec: K5_COND,
    },
    Special {
        kind: "cdc.leak-match",
        design: UI13,
        site: "slow_flag = match fast_flag { true => true, _ => false }",
        edits: &[(SLOW13, "    slow_flag = match fast_flag { true => true, _ => false }")],
        codes: &["E3001"],
        near_miss: false,
        spec: K5_COND,
    },
    Special {
        kind: "cdc.leak-comb-if",
        design: UI13,
        site: "comb { if fast_flag { slow_flag = true } else { slow_flag = false } }",
        edits: &[(SLOW13, "    comb {\n        if fast_flag { slow_flag = true } else { slow_flag = false }\n    }")],
        codes: &["E3001"],
        near_miss: false,
        spec: K5_COND,
    },
    Special {
        kind: "cdc.leak-comb-match",
        design: UI13,
        site: "comb { match fast_flag { .. } }",
        edits: &[(SLOW13, "    comb {\n        match fast_flag {\n            true => { slow_flag = true }\n            _ => { slow_flag = false }\n        }\n    }")],
        codes: &["E3001"],
        near_miss: false,
        spec: K5_COND,
    },
    Special {
        kind: "cdc.leak-comb-default",
        design: UI13,
        site: "comb { slow_flag = false; if fast_flag { slow_flag = true } }",
        edits: &[(SLOW13, "    comb {\n        slow_flag = false\n        if fast_flag { slow_flag = true }\n    }")],
        codes: &["E3001"],
        near_miss: false,
        spec: K5_COND,
    },
    Special {
        kind: "cdc.leak-fn",
        design: UI13,
        site: "slow_flag = pass(fast_flag)",
        edits: &[
            ("module CdcBridge {", "fn pass(a: bool) -> bool {\n    a\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    slow_flag = pass(fast_flag)"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K5 (a call's domain is the join of its arguments) + K6: E3001",
    },
    Special {
        kind: "cdc.leak-wire-chain",
        design: UI13,
        site: "fast_flag -> w1 -> w2 -> slow_flag",
        edits: &[(SLOW13, "    wire w1 : bool\n    wire w2 : bool\n    w1 = fast_flag\n    w2 = w1\n    slow_flag = w2")],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K5/K6 (unannotated wires take their driver's domain; the last assignment crosses: E3001)",
    },
    Special {
        kind: "cdc.leak-clockless-child",
        design: UI13,
        site: "slow_flag = p.y (Pass { a: fast_flag }, no clock)",
        edits: &[
            ("module CdcBridge {", "module Pass {\n    in  a : bool\n    out y : bool\n    y = a\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let p = Pass { a: fast_flag }\n    slow_flag = p.y"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K5 (a combinational path keeps the join of its operands; a clockless module is combinational, K2) + K8: E3001",
    },
    Special {
        kind: "cdc.leak-single-clock-child",
        design: UI13,
        site: "slow_flag = p.y (Pass { clk: slow_clk, a: fast_flag })",
        edits: &[
            ("module CdcBridge {", "module Pass {\n    in  clk : clock\n    in  a   : bool\n    out y   : bool\n    y = a\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let p = Pass { clk: slow_clk, a: fast_flag }\n    slow_flag = p.y"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K8 (the child's ports are in the domain of the clock bound to it; a is bound from Fast: E3001)",
    },
    Special {
        kind: "cdc.extern-port-cross",
        design: UI62,
        site: "dly.d bound to sys_d",
        edits: &[("        d:   f.rd_data,", "        d:   sys_d,")],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K8a (a single-clock extern's ports are in its clock's domain; sys_d is SysDomain, dly.clk is pix_clk: E3001)",
    },
    Special {
        kind: "cdc.on-condition",
        design: UI130,
        site: "on slow_clk { if req { .. } }",
        edits: &[("        if bump {", "        if req {")],
        codes: &["E3012"],
        near_miss: false,
        spec: "domain-inference.md K5 last paragraph / K7 (a condition in an `on` block from another domain: E3012)",
    },
    Special {
        kind: "cdc.sync-multibit-struct",
        design: UI107,
        site: "Flags gets a second field",
        edits: &[
            ("struct Flags {\n    ok : bool\n", "struct Flags {\n    ok : bool\n    go : bool\n"),
            ("Flags { ok: false }", "Flags { ok: false, go: false }"),
        ],
        codes: &["W3003"],
        near_miss: false,
        spec: "domain-inference.md K9 (sync() of a value wider than one bit: W3003)",
    },
    Special {
        kind: "cdc.sync-multibit-enum",
        design: UI13,
        site: "fast_flag/slow_flag as a three-variant enum",
        edits: &[
            ("module CdcBridge {", "enum Lvl { Lo, Mid, Hi }\n\nmodule CdcBridge {"),
            ("    in  fast_flag : bool  @Fast", "    in  fast_flag : Lvl   @Fast"),
            ("    out slow_flag : bool  @Slow", "    out slow_flag : Lvl   @Slow"),
        ],
        codes: &["W3003"],
        near_miss: false,
        spec: "domain-inference.md K9 (sync() of a value wider than one bit: W3003)",
    },
    // #419: a Trit is two bits (ADR-0003) and an array is element ×
    // length bits (ADR-0056); before the fix both crossed without W3003.
    Special {
        kind: "cdc.sync-multibit-trit",
        design: UI13,
        site: "fast_flag/slow_flag as Trit",
        edits: &[
            ("    in  fast_flag : bool  @Fast", "    in  fast_flag : Trit  @Fast"),
            ("    out slow_flag : bool  @Slow", "    out slow_flag : Trit  @Slow"),
        ],
        codes: &["W3003"],
        near_miss: false,
        spec: "domain-inference.md K9 (sync() of a value wider than one bit: W3003) + ADR-0003 (a Trit is two bits)",
    },
    Special {
        kind: "cdc.sync-multibit-array",
        design: UI13,
        site: "fast_flag/slow_flag as [bool; 2]",
        edits: &[
            ("    in  fast_flag : bool  @Fast", "    in  fast_flag : [bool; 2] @Fast"),
            ("    out slow_flag : bool  @Slow", "    out slow_flag : [bool; 2] @Slow"),
        ],
        codes: &["W3003"],
        near_miss: false,
        spec: "domain-inference.md K9 (sync() of a value wider than one bit: W3003) + ADR-0056 (an array is element × length bits)",
    },
    Special {
        kind: "cdc.merge-in-clockless-child",
        design: UI13,
        site: "And2 { a: fast_flag, b: slow_in }, y unread",
        edits: &[
            (CDC13, "module And2 {\n    in  a : bool\n    in  b : bool\n    out y : bool\n    y = a && b\n}\n\nmodule CdcBridge {"),
            ("    in  fast_flag : bool  @Fast", "    in  fast_flag : bool  @Fast\n    in  slow_in   : bool  @Slow"),
            (SLOW13, "    let g = And2 { a: fast_flag, b: slow_in }\n    slow_flag = sync(fast_flag, slow_clk)"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K5 (Fast and Slow joined in one combinational expression: E3001; the same gate as a fn call is E3001 at the call) + K2: the clockless module is that expression",
    },
    Special {
        kind: "cdc.leak-clockless-nested",
        design: UI13,
        site: "slow_flag = o.y (Outer { a: fast_flag } holds Pass, no clock)",
        edits: &[
            (CDC13, "module Pass {\n    in  a : bool\n    out y : bool\n    y = a\n}\n\nmodule Outer {\n    in  a : bool\n    out y : bool\n    let p = Pass { a: a }\n    y = !p.y\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let o = Outer { a: fast_flag }\n    slow_flag = o.y"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: K5_CHILD,
    },
    Special {
        kind: "cdc.leak-clockless-extern",
        design: UI13,
        site: "slow_flag = i.y (extern Inv { a: fast_flag }, no clock)",
        edits: &[
            (CDC13, "extern module Inv {\n    in  a : bool\n    out y : bool\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let i = Inv { a: fast_flag }\n    slow_flag = i.y"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K5 + K6 (the value reaching slow_flag is fast_flag through a combinational gate: E3001); the extern's body is unseen, so its output may depend on every input (ADR-0114 K4 replaces K8a's Timeless reading)",
    },
    Special {
        kind: "cdc.leak-clockless-annotated-output",
        design: UI13,
        site: "slow_flag = p.y (Pass { a: fast_flag }, no clock, y declared @Slow)",
        edits: &[
            (CDC13, "module Pass {\n    in  a : bool\n    out y : bool @Slow\n    y = a\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let p = Pass { a: fast_flag }\n    slow_flag = p.y"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K5 (a combinational path keeps the join of its operands; a clockless module is combinational, K2) + K8b (an annotated output of a clockless module keeps its domain, the inputs it depends on must carry it): E3001",
    },
    Special {
        kind: "cdc.leak-clockless-target-index",
        design: UI13,
        site: "slow_flag = p.y[1] (Pick { sel: fast_flag, d: true }, no clock, y[sel as u1] = d)",
        edits: &[
            (CDC13, "module Pick {\n    in  sel : bool\n    in  d   : bool\n    out y   : u2\n    comb {\n        y = 0\n        y[sel as u1] = d\n    }\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let p = Pick { sel: fast_flag, d: true }\n    slow_flag = p.y[1]"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K5 (a target index is an operand: which bit of y carries d changes with sel) + K8b (a clockless output carries the domain of the inputs it depends on): E3001",
    },
    Special {
        kind: "cdc.leak-clockless-annotated-output-late-driver",
        design: UI13,
        site: "wire w; let p = Pass { a: w }; slow_flag = p.y; w = fast_flag (Pass: no clock, y declared @Slow)",
        edits: &[
            (CDC13, "module Pass {\n    in  a : bool\n    out y : bool @Slow\n    y = a\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    wire w : bool\n    let p = Pass { a: w }\n    slow_flag = p.y\n    w = fast_flag"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: "domain-inference.md K8b (the inputs an annotated output of a clockless module depends on must carry its domain) + K6 (the check does not depend on statement order): E3001",
    },
    // ── clockless child: safe twins ───────────────────────────────────
    Special {
        kind: "near.clockless-annotated-output-same-domain",
        design: UI13,
        site: "let py = p.y; slow_flag = sync(py, slow_clk) (Pass { a: fast_flag }, no clock, y declared @Fast)",
        edits: &[
            (CDC13, "module Pass {\n    in  a : bool\n    out y : bool @Fast\n    y = a\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let p = Pass { a: fast_flag }\n    let py = p.y\n    slow_flag = sync(py, slow_clk)"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K8b (the input carries the output's declared domain) + K9 (sync() is the legal bridge into the destination domain)",
    },
    Special {
        kind: "near.clockless-independent-paths",
        design: UI13,
        site: "Two { a1: fast_flag, a2: slow_in }: y1 synchronized, y2 stays Slow",
        edits: &[
            (CDC13, "module Two {\n    in  a1 : bool\n    in  a2 : bool\n    out y1 : bool\n    out y2 : bool\n    y1 = a1\n    y2 = a2\n}\n\nmodule CdcBridge {"),
            ("    in  fast_flag : bool  @Fast", "    in  fast_flag : bool  @Fast\n    in  slow_in   : bool  @Slow"),
            (SLOW_PORT13, "    out slow_flag : bool  @Slow\n    out slow_echo : bool  @Slow"),
            (SLOW13, "    let t = Two { a1: fast_flag, a2: slow_in }\n    let ty1 = t.y1\n    slow_flag = sync(ty1, slow_clk)\n    slow_echo = t.y2"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K5 (y2 = a2 reads only the Slow input; y1 crosses through sync(), K9)",
    },
    Special {
        kind: "near.clockless-target-index-synchronized",
        design: UI13,
        site: "let py = p.y[1]; slow_flag = sync(py, slow_clk) (Pick { sel: fast_flag, d: true }, no clock)",
        edits: &[
            (CDC13, "module Pick {\n    in  sel : bool\n    in  d   : bool\n    out y   : u2\n    comb {\n        y = 0\n        y[sel as u1] = d\n    }\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let p = Pick { sel: fast_flag, d: true }\n    let py = p.y[1]\n    slow_flag = sync(py, slow_clk)"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K8b (p.y carries @Fast through the index) + K9 (sync() is the legal bridge into the destination domain)",
    },
    Special {
        kind: "near.clockless-annotated-output-late-synced-driver",
        design: UI13,
        site: "wire w; let p = Pass { a: w }; slow_flag = p.y; w = sync(fast_flag, slow_clk) (y declared @Slow)",
        edits: &[
            (CDC13, "module Pass {\n    in  a : bool\n    out y : bool @Slow\n    y = a\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    wire w : bool\n    let p = Pass { a: w }\n    slow_flag = p.y\n    let ws = sync(fast_flag, slow_clk)\n    w = ws"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K8b (the input carries the output's declared domain) + K9 (sync() is the legal bridge into the destination domain)",
    },
    Special {
        kind: "near.clockless-constant-output",
        design: UI13,
        site: "K { a: fast_flag }: k = true reaches Slow, y synchronized",
        edits: &[
            (CDC13, "module K {\n    in  a : bool\n    out y : bool\n    out k : bool\n    y = a\n    k = true\n}\n\nmodule CdcBridge {"),
            (SLOW_PORT13, "    out slow_flag : bool  @Slow\n    out slow_echo : bool  @Slow"),
            (SLOW13, "    let k = K { a: fast_flag }\n    let ky = k.y\n    slow_flag = sync(ky, slow_clk)\n    slow_echo = k.k"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md §1 and K6 (k is a constant: Timeless, it fits every domain)",
    },
    Special {
        kind: "near.sync-after-clockless-nested",
        design: UI13,
        site: "let oy = o.y; slow_flag = sync(oy, slow_clk) (Outer holds Pass, no clock)",
        edits: &[
            (CDC13, "module Pass {\n    in  a : bool\n    out y : bool\n    y = a\n}\n\nmodule Outer {\n    in  a : bool\n    out y : bool\n    let p = Pass { a: a }\n    y = !p.y\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let o = Outer { a: fast_flag }\n    let oy = o.y\n    slow_flag = sync(oy, slow_clk)"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K9 (sync() is the legal bridge into the destination domain)",
    },
    Special {
        kind: "near.sync-after-clockless-extern",
        design: UI13,
        site: "let iy = i.y; slow_flag = sync(iy, slow_clk) (extern Inv, no clock)",
        edits: &[
            (CDC13, "extern module Inv {\n    in  a : bool\n    out y : bool\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let i = Inv { a: fast_flag }\n    let iy = i.y\n    slow_flag = sync(iy, slow_clk)"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K9 (sync() is the legal bridge into the destination domain)",
    },
    Special {
        kind: "near.clockless-extern-annotated",
        design: UI13,
        site: "extern Bank { a1 @Fast, a2 @Slow }: annotated independent paths",
        edits: &[
            (CDC13, "extern module Bank {\n    in  a1 : bool @Fast\n    in  a2 : bool @Slow\n    out y1 : bool @Fast\n    out y2 : bool @Slow\n}\n\nmodule CdcBridge {"),
            ("    in  fast_flag : bool  @Fast", "    in  fast_flag : bool  @Fast\n    in  slow_in   : bool  @Slow"),
            (SLOW_PORT13, "    out slow_flag : bool  @Slow\n    out slow_echo : bool  @Slow"),
            (SLOW13, "    let bk = Bank { a1: fast_flag, a2: slow_in }\n    let by1 = bk.y1\n    slow_flag = sync(by1, slow_clk)\n    slow_echo = bk.y2"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K8a (an annotated extern port keeps its own domain; each output is read in its domain, y1 through sync(), K9)",
    },
    // ── clockless child, synchronized: the safe twin of the miss ─────
    Special {
        kind: "near.sync-after-clockless-child",
        design: UI13,
        site: "let py = p.y; slow_flag = sync(py, slow_clk) (Pass { a: fast_flag }, no clock)",
        edits: &[
            ("module CdcBridge {", "module Pass {\n    in  a : bool\n    out y : bool\n    y = a\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let p = Pass { a: fast_flag }\n    let py = p.y\n    slow_flag = sync(py, slow_clk)"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K9 (sync() is the legal bridge into the destination domain)",
    },
    // ── bidirectional read without sync(), bare form ──────────────────
    Special {
        kind: "bidir.bare-read",
        design: UI68,
        site: "pin_s = pin",
        edits: &[("    pin_s = sync(pin.read(), clk)", "    pin_s = pin")],
        codes: &["W3007"],
        near_miss: false,
        spec: "domain-inference.md K2a (`p.read()` or a bare `p` outside sync(): W3007)",
    },
    // ── handshake: valid from ready, other forms ──────────────────────
    Special {
        kind: "handshake.valid-via-let",
        design: UI66,
        site: "let r = tx.ready; tx.valid = valid_r && r",
        edits: &[(TXV, "    let r = tx.ready\n    tx.valid = valid_r && r")],
        codes: &["E4007"],
        near_miss: false,
        spec: E4007,
    },
    Special {
        kind: "handshake.valid-via-condition",
        design: UI66,
        site: "tx.valid = if tx.ready { valid_r } else { false }",
        edits: &[(TXV, "    tx.valid = if tx.ready { valid_r } else { false }")],
        codes: &["E4007"],
        near_miss: false,
        spec: E4007,
    },
    Special {
        kind: "handshake.valid-via-comb",
        design: UI66,
        site: "comb { tx.valid = false; if tx.ready { tx.valid = valid_r } }",
        edits: &[(TXV, "    comb {\n        tx.valid = false\n        if tx.ready { tx.valid = valid_r }\n    }")],
        codes: &["E4007"],
        near_miss: false,
        spec: E4007,
    },
    Special {
        kind: "handshake.valid-via-fn",
        design: UI66,
        site: "tx.valid = both(valid_r, tx.ready)",
        edits: &[
            ("module Producer {", "fn both(a: bool, b: bool) -> bool {\n    a && b\n}\n\nmodule Producer {"),
            (TXV, "    tx.valid = both(valid_r, tx.ready)"),
        ],
        codes: &["E4007"],
        near_miss: false,
        spec: "ADR-0050 §4 + ADR-0081 (a function call is expanded at the call site: its arguments are operands): E4007",
    },
    Special {
        kind: "handshake.valid-via-target-index",
        design: UI66,
        site: "comb { vv = 0; vv[tx.ready as u1] = valid_r }; tx.valid = vv[1]",
        edits: &[(TXV, "    wire vv : u2\n    comb {\n        vv = 0\n        vv[tx.ready as u1] = valid_r\n    }\n    tx.valid = vv[1]")],
        codes: &["E4007"],
        near_miss: false,
        spec: "ADR-0050 §4 + domain-inference.md K5 (a target index is an operand: which bit carries valid_r changes with ready): E4007",
    },
    // ── handshake: valid from ready through an instance (#193) ───────
    Special {
        kind: "handshake.valid-via-instance",
        design: UI66,
        site: "tx.valid = g.y (AndGate { a: valid_r, b: tx.ready }, no clock)",
        edits: &[
            (PRODUCER66, "module AndGate {\n    in  a : bool\n    in  b : bool\n    out y : bool\n    y = a && b\n}\n\nmodule Producer {"),
            (TXV, "    let g = AndGate { a: valid_r, b: tx.ready }\n    tx.valid = g.y"),
        ],
        codes: &["E4007"],
        near_miss: false,
        spec: E4007_INST,
    },
    Special {
        kind: "handshake.valid-via-clocked-instance",
        design: UI66,
        site: "tx.valid = g.y (AndClk { clk: clk, a: valid_r, b: tx.ready }, y = a && b)",
        edits: &[
            (PRODUCER66, "module AndClk {\n    in  clk : clock\n    in  a   : bool\n    in  b   : bool\n    out y   : bool\n    y = a && b\n}\n\nmodule Producer {"),
            (TXV, "    let g = AndClk { clk: clk, a: valid_r, b: tx.ready }\n    tx.valid = g.y"),
        ],
        codes: &["E4007"],
        near_miss: false,
        spec: E4007_INST,
    },
    Special {
        kind: "handshake.valid-via-for-instance",
        design: UI66,
        site: "tx.valid = go[0] (for i in 0..1 { AndGate { b: tx.ready } })",
        edits: &[
            (PRODUCER66, "module AndGate {\n    in  a : bool\n    in  b : bool\n    out y : bool\n    y = a && b\n}\n\nmodule Producer {"),
            (TXV, "    wire go : [bool; 1]\n    for i in 0..1 {\n        let g = AndGate { a: valid_r, b: tx.ready }\n        go[i] = g.y\n    }\n    tx.valid = go[0]"),
        ],
        codes: &["E4007"],
        near_miss: false,
        spec: E4007_INST,
    },
    Special {
        kind: "handshake.valid-via-clockless-extern",
        design: UI66,
        site: "tx.valid = g.y (extern AndExt { a: valid_r, b: tx.ready }, no clock)",
        edits: &[
            (PRODUCER66, "extern module AndExt {\n    in  a : bool\n    in  b : bool\n    out y : bool\n}\n\nmodule Producer {"),
            (TXV, "    let g = AndExt { a: valid_r, b: tx.ready }\n    tx.valid = g.y"),
        ],
        codes: &["E4007"],
        near_miss: false,
        spec: "ADR-0050 §4: a clockless extern is combinational and its body is unseen, so y may depend on b = tx.ready (ADR-0114 K4, worst case): E4007",
    },
    Special {
        kind: "handshake.valid-via-edgedetect",
        design: UI66,
        site: "tx.valid = valid_r && ed.rising (EdgeDetect { signal: tx.ready })",
        edits: &[(TXV, "    let ed = EdgeDetect { clk: clk, signal: tx.ready }\n    tx.valid = valid_r && ed.rising")],
        codes: &["E4007"],
        near_miss: false,
        spec: "docs/stdlib.md (EdgeDetect: rising is derived from signal and the one-cycle history register, signal itself is not registered) + ADR-0050 §4: E4007",
    },
    Special {
        kind: "handshake.valid-via-priority-arbiter",
        design: UI66,
        site: "tx.valid = arb.grant[0] (PriorityArbiter<2>, req[0] = valid_r && tx.ready)",
        edits: &[(TXV, "    wire req : bits<2>\n    req[0] = valid_r && tx.ready\n    req[1] = false\n    let arb = PriorityArbiter<2> { clk: clk, req: req }\n    tx.valid = arb.grant[0]")],
        codes: &["E4007"],
        near_miss: false,
        spec: E4007_ARB,
    },
    Special {
        kind: "handshake.valid-via-round-robin-arbiter",
        design: UI66,
        site: "tx.valid = arb.grant[0] (RoundRobinArbiter<2>, req[0] = valid_r && tx.ready)",
        edits: &[(TXV, "    wire req : bits<2>\n    req[0] = valid_r && tx.ready\n    req[1] = false\n    let arb = RoundRobinArbiter<2> { clk: clk, req: req }\n    tx.valid = arb.grant[0]")],
        codes: &["E4007"],
        near_miss: false,
        spec: E4007_ARB,
    },
    // ── handshake through an instance: safe twins ────────────────────
    Special {
        kind: "near.valid-from-registered-child",
        design: UI66,
        site: "tx.valid = valid_r && rr.q (ReadyReg registers tx.ready)",
        edits: &[
            (PRODUCER66, "module ReadyReg {\n    in  clk : clock\n    in  r   : bool\n    out q   : bool\n    reg q_r : bool = false\n    on clk { q_r <= r }\n    q = q_r\n}\n\nmodule Producer {"),
            (TXV, "    let rr = ReadyReg { clk: clk, r: tx.ready }\n    tx.valid = valid_r && rr.q"),
        ],
        codes: &[],
        near_miss: true,
        spec: "ADR-0050 §4 (an `on` block is a register: it cuts the combinational path, inside a child too)",
    },
    Special {
        kind: "near.valid-from-builtin-register",
        design: UI66,
        site: "tx.valid = valid_r && sr.data_out (ShiftRegister<bool, 2> fed tx.ready)",
        edits: &[(TXV, "    let sr = ShiftRegister<bool, 2> { clk: clk, data_in: tx.ready, shift_en: true }\n    tx.valid = valid_r && sr.data_out")],
        codes: &[],
        near_miss: true,
        spec: "docs/stdlib.md (ShiftRegister: data_out is the oldest stage, a register) + ADR-0050 §4 (a register cuts the path)",
    },
    Special {
        kind: "near.fifo-drain-clocked-extern",
        design: UI66,
        site: "tx.valid = !f.empty (extern VendorFifo { clk, rd_en: tx.fired })",
        edits: &[
            (PRODUCER66, "extern module VendorFifo {\n    in  clk   : clock\n    in  wr_en : bool\n    in  din   : u8\n    in  rd_en : bool\n    out dout  : u8\n    out empty : bool\n}\n\nmodule Producer {"),
            (TXV, "    let f = VendorFifo { clk: clk, wr_en: valid_r, din: count, rd_en: tx.fired }\n    tx.valid = !f.empty"),
        ],
        codes: &[],
        near_miss: true,
        spec: "the standard FIFO drain: empty is the FIFO's registered state, rd_en = fired only pops (ADR-0050 §4 has no path); a clocked extern stays opaque for E4007 (ADR-0114 K5)",
    },
    Special {
        kind: "near.fifo-drain-syncfifo",
        design: UI66,
        site: "tx.valid = !f.empty (SyncFifo<u8, 4> { rd_en: tx.fired })",
        edits: &[(TXV, "    let f = SyncFifo<u8, 4> { clk: clk, wr_data: count, wr_en: valid_r, rd_en: tx.fired }\n    tx.valid = !f.empty")],
        codes: &[],
        near_miss: true,
        spec: "docs/stdlib.md (SyncFifo: empty is count == 0, count is a register) + ADR-0050 §4 (a register cuts the path)",
    },
    Special {
        kind: "near.valid-from-registered-ready",
        design: UI66,
        site: "tx.valid = valid_r && ready_r (ready_r <= tx.ready)",
        edits: &[(TXV, "    reg ready_r : bool = false\n    on clk { ready_r <= tx.ready }\n    tx.valid = valid_r && ready_r")],
        codes: &[],
        near_miss: true,
        spec: "ADR-0050 §4 (an `on` block is a register: it cuts the combinational path)",
    },
    // ── MMIO: other write forms ───────────────────────────────────────
    Special {
        kind: "mmio.continuous-write",
        design: UI57,
        site: "regs.direction.pins = pin_values",
        edits: &[("    let dir = regs.direction.pins", "    regs.direction.pins = pin_values\n    let dir = regs.direction.pins")],
        codes: &["E4006"],
        near_miss: false,
        spec: "ADR-0044 §3 (a bus-owned field written with `=` from RTL: E4006)",
    },
    Special {
        kind: "mmio.constant-field-write",
        design: UI58,
        site: "on clk { regs.id.value <= 1 }",
        edits: &[("    irq   = regs.status.expired", "    on clk { regs.id.value <= 1 }\n    irq   = regs.status.expired")],
        codes: &["E4006"],
        near_miss: false,
        spec: "ADR-0044 §2 (ReadOnly, not volatile: a constant field; RTL may not write it: E4006)",
    },
    // #220, #244: the register map of an @mmio module read the last of two
    // `base` arguments, accepted a base off the word boundary, and took an
    // item named like an AXI bundle for the bundle.
    Special {
        kind: "mmio.base-written-twice",
        design: UI57,
        site: "@mmio(base = 0x4000_0000, bus = AXI4Lite, base = 0x4000_1000)",
        edits: &[("@mmio(base = 0x4000_0000, bus = AXI4Lite)\n", "@mmio(base = 0x4000_0000, bus = AXI4Lite, base = 0x4000_1000)\n")],
        codes: &["E1003"],
        near_miss: false,
        spec: "ADR-0191 (an argument of @mmio is written once; the second one is E1003, the rule of ADR-0140)",
    },
    Special {
        kind: "mmio.unaligned-base",
        design: UI57,
        site: "@mmio(base = 0x4000_0002, ...)",
        edits: &[("@mmio(base = 0x4000_0000, bus = AXI4Lite)\n", "@mmio(base = 0x4000_0002, bus = AXI4Lite)\n")],
        codes: &["E0015"],
        near_miss: false,
        spec: "ADR-0044 §1 + ADR-0191 (registers are 32-bit words at base + offset: a base that is not a multiple of 4 is E0015)",
    },
    // #759: base + offset was summed in 64 bits and wrapped around.
    Special {
        kind: "mmio.offset-wraps",
        design: UI57,
        site: "@reg(offset = 0xFFFF_FFFF_FFFF_FFFC, ...) at base 0x4000_0000",
        edits: &[("@reg(offset = 0x0C, access = ReadWrite)", "@reg(offset = 0xFFFF_FFFF_FFFF_FFFC, access = ReadWrite)")],
        codes: &["E0015"],
        near_miss: false,
        spec: "ADR-0044 §1, §6 (a register sits at the 32-bit address base + offset; an offset out of range is E0015)",
    },
    Special {
        kind: "mmio.bundle-name-taken",
        design: UI57,
        site: "enum AxiWriteAddr { A, B } next to the @mmio module",
        edits: &[("@mmio(base = 0x4000_0000, bus = AXI4Lite)\n", "enum AxiWriteAddr { A, B }\n\n@mmio(base = 0x4000_0000, bus = AXI4Lite)\n")],
        codes: &["E1003"],
        near_miss: false,
        spec: "ADR-0191 (an item with the name of an AXI4-Lite bundle that is not the bundle itself is E1003 at the item)",
    },
    // ── timing: stages combined through a function call ──────────────
    Special {
        kind: "timing.combine-via-fn",
        design: UI44,
        site: "let both = mix(s1, s2)",
        edits: &[
            ("@strict_timing\nmodule DelayedAligned {", "fn mix(a: u32, b: u32) -> u32 {\n    a ^ b\n}\n\n@strict_timing\nmodule DelayedAligned {"),
            (BOTH44, "    let both  = mix(s1, s2)"),
        ],
        codes: &["E5010"],
        near_miss: false,
        spec: "domain-inference.md K5 function paragraph / ADR-0037 (arguments of different delays: E5010 at the call)",
    },
    Special {
        kind: "near.aligned-via-fn",
        design: UI44,
        site: "let both = mix(s1_d2, s2)",
        edits: &[
            ("@strict_timing\nmodule DelayedAligned {", "fn mix(a: u32, b: u32) -> u32 {\n    a ^ b\n}\n\n@strict_timing\nmodule DelayedAligned {"),
            (BOTH44, "    let both  = mix(s1_d2, s2)"),
        ],
        codes: &[],
        near_miss: true,
        spec: "ADR-0037 (a register adds one cycle: s1_d2 <= s1 is 2 cycles, like s2; equal delays combine freely)",
    },
    // ── reset domains ────────────────────────────────────────────────
    // The child takes the raw reset and synchronizes it itself; the
    // parent has no flop on that clock, so the tree still holds one
    // chain per (clock, raw reset).
    Special {
        kind: "near.child-takes-raw-reset",
        design: UI85,
        site: "Child synchronizes rst_n, Top has no flop on clk",
        edits: &[
            ("    in  clk : clock @Core\n", "    in  clk : clock @Core\n    in  rst_n : reset(async, active_low)\n"),
            ("        clk: clk,\n", "        clk: clk,\n        rst_n: rst_n,\n"),
        ],
        codes: &[],
        near_miss: true,
        spec: "ADR-0065 R6 (at most one chain per (clock, raw reset) in the instance tree: here there is one)",
    },
    Special {
        kind: "near.child-takes-raw-reset",
        design: BOARD_LED,
        site: "Blinker synchronizes rst_n, Board has no flop on core_clk",
        edits: &[
            ("    in  clk : clock @Core\n", "    in  clk : clock @Core\n    in  rst_n : reset(async, active_low)\n"),
            ("Blinker { clk: core_clk }", "Blinker { clk: core_clk, rst_n: rst_n }"),
        ],
        codes: &[],
        near_miss: true,
        spec: "ADR-0065 R6 (at most one chain per (clock, raw reset) in the instance tree: here there is one)",
    },
    // #507: Child gets a leading clock in another reset domain whose one
    // use is an extern binding; Top's raw reset gives that clock a chain too.
    // The extern carries no reset, so Child's automatic rst_n takes the
    // chain of clk, where its register runs. A generator that picked the
    // chain of aux would release the register asynchronously; its last
    // check refuses that connection (E3003), so this near miss stays
    // silent while the choice is right.
    Special {
        kind: "near.child-clock-to-extern",
        design: UI85,
        site: "Child's leading clock aux drives an extern and nothing else",
        edits: &[
            (
                "domain Core {",
                "domain Aux {\n    clock = posedge\n    reset = async active_low\n}\n\n\
                 extern module Probe {\n    in  clk : clock @Aux\n    in  x   : u8 @Aux\n    out y   : u8 @Aux\n}\n\n\
                 domain Core {",
            ),
            ("module Child {\n    in  clk : clock @Core\n", "module Child {\n    in  aux : clock @Aux\n    in  clk : clock @Core\n"),
            // Two clocks: the data ports name their domain (E3010).
            ("    in  d   : u8\n    out q   : u8\n", "    in  d   : u8 @Core\n    out q   : u8 @Core\n"),
            ("    in  d     : u8\n    out q     : u8\n", "    in  d     : u8 @Core\n    out q     : u8 @Core\n"),
            ("    q = r\n", "    q = r\n    let p = Probe { clk: aux, x: 0 }\n"),
            ("module Top {\n    in  clk   : clock @Core\n", "module Top {\n    in  aux   : clock @Aux\n    in  clk   : clock @Core\n"),
            ("        clk: clk,\n", "        aux: aux,\n        clk: clk,\n"),
        ],
        codes: &[],
        near_miss: true,
        spec: "ADR-0065 sec. 5.2 + ADR-0152 (an extern binding carries no reset; the child's automatic reset port takes the chain of the clock its registers run on: no diagnostic)",
    },
    Special {
        kind: "rdc.child-resync",
        design: HYBRID,
        site: "TernaryCtl synchronizes rst again on t_clk",
        edits: &[
            ("module TernaryCtl {\n    in  clk   : clock\n", "module TernaryCtl {\n    in  clk   : clock\n    in  rst   : reset(sync, active_high)\n"),
            ("TernaryCtl { clk: t_clk, start", "TernaryCtl { clk: t_clk, rst: rst, start"),
        ],
        codes: &["E3003"],
        near_miss: false,
        spec: "ADR-0065 R6 (HybridTop releases rst on t_clk for t_sum, TernaryCtl releases it again on the same clock: E3003)",
    },
    Special {
        kind: "rdc.child-resync",
        design: HYBRID,
        site: "BinaryFront synchronizes rst again on b_clk",
        edits: &[
            ("module BinaryFront {\n    in  clk   : clock\n", "module BinaryFront {\n    in  clk   : clock\n    in  rst   : reset(sync, active_high)\n"),
            ("BinaryFront { clk: b_clk, empty", "BinaryFront { clk: b_clk, rst: rst, empty"),
        ],
        codes: &["E3003"],
        near_miss: false,
        spec: "ADR-0065 R6 (HybridTop releases rst on b_clk for b_sum, BinaryFront releases it again on the same clock: E3003)",
    },
    Special {
        kind: "rdc.raw-reset-to-extern",
        design: PRESS,
        site: "raw rst bound to RisePulse",
        edits: &[
            ("    in  clk   : clock\n    in  level : bool\n", "    in  clk   : clock\n    in  rst   : reset(sync, active_high)\n    in  level : bool\n"),
            ("    in  clk    : clock\n    in  button : bool\n", "    in  clk    : clock\n    in  rst    : reset(sync, active_high)\n    in  button : bool\n"),
            ("RisePulse { clk: clk, level: button }", "RisePulse { clk: clk, rst: rst, level: button }"),
        ],
        codes: &["W3011"],
        near_miss: false,
        spec: "ADR-0103 (raw reset to an extern while the registers use its synchronized copy: W3011)",
    },
    // #420: a second reset field gave the SV a synchronizer and the XDC
    // no ASYNC_REG for it; a field key written twice is E1003.
    Special {
        kind: "rdc.domain-reset-written-twice",
        design: UI83,
        site: "Fast gets reset = none before its reset line",
        edits: &[("domain Fast {\n", "domain Fast {\n    reset = none\n")],
        codes: &["E1003"],
        near_miss: false,
        spec: "ADR-0140 (a field key written twice in one domain declaration: E1003, both fields shown)",
    },
    // #155: the parser expands a bundle port and the register handle of an
    // @mmio module before name resolution; a second declaration of their
    // name compiled. The twin declares the flat name in a block: another
    // scope (W1002), and `rx.data` still reads the port (#154).
    Special {
        kind: "names.bundle-port-twice",
        design: UI66,
        site: "Consumer: wire rx : u8 next to in rx : Handshake<u8>",
        edits: &[("    reg acc  : u8   = 0\n", "    reg acc  : u8   = 0\n    wire rx : u8\n    rx = 0\n")],
        codes: &["E1003"],
        near_miss: false,
        spec: NAME_TWICE,
    },
    Special {
        kind: "names.register-handle-twice",
        design: UI57,
        site: "let regs : u8 = 0 in the @mmio module",
        edits: &[("    let dir = regs.direction.pins\n", "    let regs : u8 = 0\n    let dir = regs.direction.pins\n")],
        codes: &["E1003"],
        near_miss: false,
        spec: NAME_TWICE,
    },
    Special {
        kind: "near.flat-name-in-a-block",
        design: UI66,
        site: "Consumer: let rx_data : u8 = acc in the on block",
        edits: &[("        if rx.fired {\n            acc  <= acc + rx.data\n", "        let rx_data : u8 = acc\n        if rx.fired {\n            acc  <= rx_data + rx.data\n")],
        codes: &["W1002"],
        near_miss: true,
        spec: "name-resolution.md sec. 2 and 6 (a block is an inner scope: its name shadows the flat port name, W1002)",
    },
    // ── trust levels: leak forms on 71_declassify, each with a twin ─
    Special {
        kind: "trust.leak-bit",
        design: UI71,
        site: "status = key_r[3]",
        edits: &[(STATUS, "    status = key_r[3]")],
        codes: &["E3009"],
        near_miss: false,
        spec: K11,
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = declassify(key_r[3], ..)",
        edits: &[(STATUS, "    status = declassify(key_r[3], \"r\")")],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-if-expr",
        design: UI71,
        site: "status = if key_r != 0 { true } else { false }",
        edits: &[(STATUS, "    status = if key_r != 0 { true } else { false }")],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K5 last paragraph / ADR-0083 Karar 8 (the condition joins the result's trust level: E3009)",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = if declassify(key_r != 0, ..) { true } else { false }",
        edits: &[(STATUS, "    status = if declassify(key_r != 0, \"r\") { true } else { false }")],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-comb-if",
        design: UI71,
        site: "comb { if key_r != 0 { status = true } else { status = false } }",
        edits: &[(STATUS, "    comb {\n        if key_r != 0 { status = true } else { status = false }\n    }")],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K11 (implicit flow: the condition is part of the source) / ADR-0052 §2 K7",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "comb { if declassify(key_r != 0, ..) { .. } }",
        edits: &[(STATUS, "    comb {\n        if declassify(key_r != 0, \"r\") { status = true } else { status = false }\n    }")],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-match",
        design: UI71,
        site: "status = match key_r { 0 => false, _ => true }",
        edits: &[(STATUS, "    status = match key_r { 0 => false, _ => true }")],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K5 last paragraph (the match subject joins the result: E3009)",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = match declassify(key_r, ..) { .. }",
        edits: &[(STATUS, "    status = match declassify(key_r, \"r\") { 0 => false, _ => true }")],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-wire",
        design: UI71,
        site: "status = leak_w (wire = key_r != 0)",
        edits: &[(STATUS, "    wire leak_w : bool\n    leak_w = key_r != 0\n    status = leak_w")],
        codes: &["E3009"],
        near_miss: false,
        spec: K11,
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = declassify(leak_w, ..)",
        edits: &[(STATUS, "    wire leak_w : bool\n    leak_w = key_r != 0\n    status = declassify(leak_w, \"r\")")],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    // #211: the trust annotation of a wire and a let is its level (K1,
    // ADR-0088; K11, ADR-0052 §2). In UI71's secret clock, a probe declared
    // @Debug (public) that holds a secret is E3009 at the write, even when
    // nothing public reads it.
    Special {
        kind: "trust.leak-annotated-wire",
        design: UI71,
        site: "wire probe : bool @Debug; probe = key_r[0]",
        edits: &[(STATUS, "    status = declassify(key_r != 0, \"key presence only\")\n    wire probe : bool @Debug\n    probe = key_r[0]")],
        codes: &["E3009"],
        near_miss: false,
        spec: ANNOTATED_K11,
    },
    Special {
        kind: "trust.leak-annotated-let",
        design: UI71,
        site: "let probe : bool @Debug = key_r[0]",
        edits: &[(STATUS, "    status = declassify(key_r != 0, \"key presence only\")\n    let probe : bool @Debug = key_r[0]")],
        codes: &["E3009"],
        near_miss: false,
        spec: ANNOTATED_K11,
    },
    Special {
        kind: "trust.leak-annotated-let",
        design: UI71,
        site: "on clk { let probe : bool @Debug = key_r[0] }",
        edits: &[("    on clk {\n", "    on clk {\n        let probe : bool @Debug = key_r[0]\n")],
        codes: &["E3009"],
        near_miss: false,
        spec: ANNOTATED_K11,
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "let probe : bool @Debug = declassify(key_r[0], ..)",
        edits: &[(STATUS, "    status = declassify(key_r != 0, \"key presence only\")\n    let probe : bool @Debug = declassify(key_r[0], \"r\")")],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    // The other direction of #211: in a public clock, a wire and a let
    // declared @Sec hold a secret without E3009.
    Special {
        kind: "near.trust-annotated-secret",
        design: UI2111,
        site: "wire probe : u8 @Sec; probe = key",
        edits: &[(MIX2111, "    mix = l\n    wire probe : u8 @Sec\n    probe = key")],
        codes: &[],
        near_miss: true,
        spec: "ADR-0052 §1-2 (a wire declared secret holds a secret: same level, no E3009)",
    },
    Special {
        kind: "near.trust-annotated-secret",
        design: UI2111,
        site: "let probe : u8 @Sec = key",
        edits: &[(MIX2111, "    mix = l\n    let probe : u8 @Sec = key")],
        codes: &[],
        near_miss: true,
        spec: "ADR-0052 §1-2 (a let declared secret holds a secret: same level, no E3009)",
    },
    // #212: declassify() stays in the copies of a module-level for loop.
    Special {
        kind: "near.declassify-in-for",
        design: UI71,
        site: "for i in 0..1 { status = declassify(key_r != 0, ..) }",
        edits: &[(STATUS, "    for i in 0..1 {\n        status = declassify(key_r != 0, \"key presence only\")\n    }")],
        codes: &["W3008"],
        near_miss: true,
        spec: "ADR-0056 (a module-level for is its copies) + ADR-0052 §4 (declassify is the legal downgrade; W3008)",
    },
    Special {
        kind: "trust.leak-register",
        design: UI71,
        site: "status = leak_r (on clk: if key_r != 0 { leak_r <= true })",
        edits: &[(STATUS, "    reg leak_r : bool = false\n    on clk {\n        if key_r != 0 { leak_r <= true }\n    }\n    status = leak_r")],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K11 (an unclassified register takes the highest level written to it; the condition is implicit flow): E3009",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = declassify(leak_r, ..)",
        edits: &[(STATUS, "    reg leak_r : bool = false\n    on clk {\n        if key_r != 0 { leak_r <= true }\n    }\n    status = declassify(leak_r, \"r\")")],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-fn",
        design: UI71,
        site: "status = nonzero(key_r)",
        edits: &[
            ("module KeyPresence {", "fn nonzero(x: u8) -> bool {\n    x != 0\n}\n\nmodule KeyPresence {"),
            (STATUS, "    status = nonzero(key_r)"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K5 (function call: the trust level is the highest of the arguments) + K11: E3009",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = declassify(nonzero(key_r), ..)",
        edits: &[
            ("module KeyPresence {", "fn nonzero(x: u8) -> bool {\n    x != 0\n}\n\nmodule KeyPresence {"),
            (STATUS, "    status = declassify(nonzero(key_r), \"r\")"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-instance",
        design: UI71,
        site: "status = pr.y (Probe { a: key_r })",
        edits: &[
            ("module KeyPresence {", "module Probe {\n    in  a : u8\n    out y : bool\n    y = a != 0\n}\n\nmodule KeyPresence {"),
            (STATUS, "    let pr = Probe { a: key_r }\n    status = pr.y"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K11 instance rule (an unclassified output carries the highest classified input: E3009)",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = declassify(pr.y, ..)",
        edits: &[
            ("module KeyPresence {", "module Probe {\n    in  a : u8\n    out y : bool\n    y = a != 0\n}\n\nmodule KeyPresence {"),
            (STATUS, "    let pr = Probe { a: key_r }\n    status = declassify(pr.y, \"r\")"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-unclassified-input",
        design: UI71,
        site: "status = pr.y (Probe { a: key_r }, y @Debug)",
        edits: &[
            ("module KeyPresence {", PROBE_PUB_OUT),
            (STATUS, "    let pr = Probe { a: key_r }\n    status = pr.y"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: K11_UNCLASSIFIED_INPUT,
    },
    Special {
        kind: "trust.leak-unclassified-input",
        design: UI71,
        site: "status = pr.y (Probe { a: key_r } -> Inner { b: a }, y and z @Debug)",
        edits: &[
            ("module KeyPresence {", "module Inner {\n    in  b : u8\n    out z : bool @Debug\n    z = b != 0\n}\n\nmodule Probe {\n    in  a : u8\n    out y : bool @Debug\n    let i = Inner { b: a }\n    y = i.z\n}\n\nmodule KeyPresence {"),
            (STATUS, "    let pr = Probe { a: key_r }\n    status = pr.y"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: K11_UNCLASSIFIED_INPUT,
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = pr.y (Probe { a: key_r }, y = declassify(..) @Debug)",
        edits: &[
            ("module KeyPresence {", "module Probe {\n    in  a : u8\n    out y : bool @Debug\n    y = declassify(a != 0, \"r\")\n}\n\nmodule KeyPresence {"),
            (STATUS, "    let pr = Probe { a: key_r }\n    status = pr.y"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "near.public-through-unclassified-input",
        design: UI71,
        site: "status = pr.y (Probe { a: load }, y @Debug)",
        edits: &[
            ("module KeyPresence {", "module Probe {\n    in  a : bool\n    out y : bool @Debug\n    y = !a\n}\n\nmodule KeyPresence {"),
            (STATUS, "    let pr = Probe { a: load }\n    status = pr.y"),
        ],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K11: Probe's unclassified input takes the highest level bound to it, here the public `load`; y = !a into the public output y is public to public, no hazard",
    },
    Special {
        kind: "trust.leak-builtin-fifo",
        design: UI71,
        site: "status = q.rd_data != 0 (SyncFifo fed key_r)",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    let q = SyncFifo<u8, 4> { clk: clk, wr_data: key_r, wr_en: load, rd_en: load }"),
            (STATUS, "    status = q.rd_data != 0"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K11 instance rule (an unclassified output carries the highest classified input; a builtin is an instance): E3009",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = q.rd_data != 0 (SyncFifo fed key_r), declassified",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    let q = SyncFifo<u8, 4> { clk: clk, wr_data: key_r, wr_en: load, rd_en: load }"),
            (STATUS, "    status = declassify(q.rd_data != 0, \"r\")"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-builtin-shiftreg",
        design: UI71,
        site: "status = sr.data_out != 0 (ShiftRegister fed key_r)",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    let sr = ShiftRegister<u8, 2> { clk: clk, data_in: key_r, shift_en: load }"),
            (STATUS, "    status = sr.data_out != 0"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K11 instance rule (builtin instance): E3009",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = sr.data_out != 0 (ShiftRegister fed key_r), declassified",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    let sr = ShiftRegister<u8, 2> { clk: clk, data_in: key_r, shift_en: load }"),
            (STATUS, "    status = declassify(sr.data_out != 0, \"r\")"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-extern",
        design: UI71,
        site: "status = p.y != 0 (extern Pass8 fed key_r)",
        edits: &[
            ("module KeyPresence {", "extern module Pass8 {\n    in  a : u8\n    out y : u8\n}\n\nmodule KeyPresence {"),
            ("    key    = key_r", "    key    = key_r\n    let p = Pass8 { a: key_r }"),
            (STATUS, "    status = p.y != 0"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K11 instance rule (an extern's unclassified output carries its classified inputs): E3009",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = p.y != 0 (extern Pass8 fed key_r), declassified",
        edits: &[
            ("module KeyPresence {", "extern module Pass8 {\n    in  a : u8\n    out y : u8\n}\n\nmodule KeyPresence {"),
            ("    key    = key_r", "    key    = key_r\n    let p = Pass8 { a: key_r }"),
            (STATUS, "    status = declassify(p.y != 0, \"r\")"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-public-register",
        design: UI71,
        site: "dbg_r @Debug <= key_r[0]",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    reg dbg_r : bool @Debug = false\n    on clk {\n        dbg_r <= key_r[0]\n    }"),
            (STATUS, "    status = dbg_r"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K11 / ADR-0088 (a register annotated with a public domain is written from a secret value: E3009)",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "dbg_r @Debug <= key_r[0], declassified",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    reg dbg_r : bool @Debug = false\n    on clk {\n        dbg_r <= declassify(key_r[0], \"r\")\n    }"),
            (STATUS, "    status = dbg_r"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-match-guard",
        design: UI71,
        site: "status = match load { true if key_r != 0 => true, _ => false }",
        edits: &[
            (STATUS, "    status = match load { true if key_r != 0 => true, _ => false }"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K5 last paragraph (a guard's trust label joins the result): E3009",
    },
    Special {
        kind: "trust.leak-child-input",
        design: UI71,
        site: "Sink { a: key_r[0] } with a public input",
        edits: &[
            ("module KeyPresence {", "module Sink {\n    in  a : bool @Debug\n    out y : bool @Debug\n    y = a\n}\n\nmodule KeyPresence {"),
            ("    key    = key_r", "    key    = key_r\n    let sk = Sink { a: key_r[0] }"),
            (STATUS, "    status = sk.y"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K11 instance rule (a value bound to an input is at most the port's level; key_r is secret, a is public): E3009",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "Sink { a: key_r[0] } with a public input, declassified",
        edits: &[
            ("module KeyPresence {", "module Sink {\n    in  a : bool @Debug\n    out y : bool @Debug\n    y = a\n}\n\nmodule KeyPresence {"),
            ("    key    = key_r", "    key    = key_r\n    let sk = Sink { a: declassify(key_r[0], \"r\") }"),
            (STATUS, "    status = sk.y"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-public-register-implicit",
        design: UI71,
        site: "on clk { if key_r[0] { dbg_r <= true } }, dbg_r @Debug",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    reg dbg_r : bool @Debug = false\n    on clk {\n        if key_r[0] { dbg_r <= true }\n    }"),
            (STATUS, "    status = dbg_r"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K11 (implicit flow: the `on` block condition is part of the source; dbg_r is public): E3009",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "on clk { if declassify(key_r[0], ..) { dbg_r <= true } }, dbg_r @Debug",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    reg dbg_r : bool @Debug = false\n    on clk {\n        if declassify(key_r[0], \"r\") { dbg_r <= true }\n    }"),
            (STATUS, "    status = dbg_r"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.leak-index",
        design: UI71,
        site: "status = tbl[key_r[1:0]] (tbl public)",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    reg tbl : [bool; 4] @Debug = [false; 4]\n    on clk {\n        if load { tbl[0] <= true }\n    }"),
            (STATUS, "    status = tbl[key_r[1:0]]"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: "domain-inference.md K5 (an index is an operand; the result carries the highest level): E3009",
    },
    Special {
        kind: "near.declassified-leak",
        design: UI71,
        site: "status = tbl[declassify(key_r[1:0], ..)] (tbl public)",
        edits: &[
            ("    key    = key_r", "    key    = key_r\n    reg tbl : [bool; 4] @Debug = [false; 4]\n    on clk {\n        if load { tbl[0] <= true }\n    }"),
            (STATUS, "    status = tbl[declassify(key_r[1:0], \"r\")]"),
        ],
        codes: &["W3008"],
        near_miss: true,
        spec: K11_SAFE,
    },
    Special {
        kind: "trust.declassify-in-fn",
        design: UI71,
        site: "status = reveal(key_r != 0)",
        edits: &[
            ("module KeyPresence {", "fn reveal(x: bool) -> bool {\n    declassify(x, \"presence\")\n}\n\nmodule KeyPresence {"),
            (STATUS, "    status = reveal(key_r != 0)"),
        ],
        codes: &["E3015"],
        near_miss: false,
        spec: "domain-inference.md K5 (declassify inside a function body: E3015)",
    },
    Special {
        kind: "trust.leak-bit",
        design: KEY_STORE,
        site: "debug_out = key_r[7:0] as u8",
        edits: &[(
            "    debug_out = declassify(cnt_r as u8, \"load progress counter, not key bits\")",
            "    debug_out = key_r[7:0] as u8",
        )],
        codes: &["E3009"],
        near_miss: false,
        spec: K11,
    },
    Special {
        kind: "near.trust-upward",
        design: UI71,
        site: "key = if load { key_r } else { 0 }",
        edits: &[("    key    = key_r", "    key    = if load { key_r } else { 0 }")],
        codes: &[],
        near_miss: true,
        spec: "ADR-0052 §1 (public → secret is free)",
    },
    Special {
        kind: "near.trust-contract-read",
        design: UI71,
        site: "cover: key_r[3]",
        edits: &[("    key    = key_r", "    key    = key_r\n    cover: key_r[3]")],
        codes: &[],
        near_miss: true,
        spec: "domain-inference.md K11 / ADR-0052 §5 (contracts are observation, not flow)",
    },
    Special {
        kind: "near.trust-secret-via-register",
        design: UI71,
        site: "key = copy_r (on clk: copy_r <= key_r)",
        edits: &[(
            "    key    = key_r",
            "    reg copy_r : u8 = 0\n    on clk {\n        copy_r <= key_r\n    }\n    key    = copy_r",
        )],
        codes: &[],
        near_miss: true,
        spec: "ADR-0052 §1 (secret → secret: same level)",
    },
    Special {
        kind: "near.declassify-and-public",
        design: UI71,
        site: "status = declassify(..) && load",
        edits: &[(STATUS, "    status = declassify(key_r != 0, \"key presence only\") && load")],
        codes: &[],
        near_miss: true,
        spec: "ADR-0052 §4 (only the inner expression is downgraded; `load` is public)",
    },
    // ── field-init shorthand (#204): the hazard written as `x` ────────
    Special {
        kind: "cdc.shorthand-field",
        design: UI13,
        site: "let w = Flag { fast_flag }; slow_flag = w.fast_flag",
        edits: &[
            (CDC13, "struct Flag {\n    fast_flag : bool,\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let w = Flag { fast_flag }\n    slow_flag = w.fast_flag"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: SH_K5,
    },
    Special {
        kind: "cdc.shorthand-instance",
        design: UI13,
        site: "let p = Pass { fast_flag }; slow_flag = p.y (Pass: no clock)",
        edits: &[
            (CDC13, "module Pass {\n    in  fast_flag : bool\n    out y : bool\n    y = fast_flag\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let p = Pass { fast_flag }\n    slow_flag = p.y"),
        ],
        codes: &["E3001"],
        near_miss: false,
        spec: SH_K5_CHILD,
    },
    Special {
        kind: "trust.shorthand-field",
        design: UI71,
        site: "let w = Wrap { key_r }; status = w.key_r != 0",
        edits: &[
            (KEY71, "struct Wrap {\n    key_r : u8,\n}\n\nmodule KeyPresence {"),
            (STATUS, "    let w = Wrap { key_r }\n    status = w.key_r != 0"),
        ],
        codes: &["E3009"],
        near_miss: false,
        spec: SH_K11,
    },
    Special {
        kind: "handshake.shorthand-field",
        design: UI66,
        site: "let ready = tx.ready; let g = Gate { ready }; tx.valid = valid_r && g.ready",
        edits: &[
            (PRODUCER66, "struct Gate {\n    ready : bool,\n}\n\nmodule Producer {"),
            (TXV, "    let ready = tx.ready\n    let g = Gate { ready }\n    tx.valid = valid_r && g.ready"),
        ],
        codes: &["E4007"],
        near_miss: false,
        spec: SH_E4007,
    },
    Special {
        kind: "timing.shorthand-field",
        design: UI44,
        site: "let st = Pair { s1, s2 }; let both = st.s1 + st.s2",
        edits: &[
            (TIMED44, "struct Pair {\n    s1 : u32,\n    s2 : u32,\n}\n\n@strict_timing\nmodule DelayedAligned {"),
            (BOTH44, "    let st = Pair { s1, s2 }\n    let both  = st.s1 + st.s2"),
        ],
        codes: &["E5010"],
        near_miss: false,
        spec: SH_E5010,
    },
    // ── field-init shorthand: safe twins ──────────────────────────────
    Special {
        kind: "near.shorthand-field-synchronized",
        design: UI13,
        site: "let slow_view = sync(fast_flag, slow_clk); let w = View { slow_view }; slow_flag = w.slow_view",
        edits: &[
            (CDC13, "struct View {\n    slow_view : bool,\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let slow_view = sync(fast_flag, slow_clk)\n    let w = View { slow_view }\n    slow_flag = w.slow_view"),
        ],
        codes: &[],
        near_miss: true,
        spec: "grammar-full.ebnf FieldInit (`x` is `x: x`, #204) + domain-inference.md K9 (the synchronized value is in the Slow domain)",
    },
    Special {
        kind: "near.shorthand-instance-synchronized",
        design: UI13,
        site: "let slow_view = sync(fast_flag, slow_clk); let p = Pass { slow_view }; slow_flag = p.y (Pass: no clock)",
        edits: &[
            (CDC13, "module Pass {\n    in  slow_view : bool\n    out y : bool\n    y = slow_view\n}\n\nmodule CdcBridge {"),
            (SLOW13, "    let slow_view = sync(fast_flag, slow_clk)\n    let p = Pass { slow_view }\n    slow_flag = p.y"),
        ],
        codes: &[],
        near_miss: true,
        spec: "grammar-full.ebnf PortBind (`x` is `x: x`, #204) + domain-inference.md K9 + K8 (the child's output keeps the Slow domain of its input)",
    },
    Special {
        kind: "near.shorthand-field-same-trust",
        design: UI71,
        site: "let w = Wrap { key_r }; key = w.key_r",
        edits: &[
            (KEY71, "struct Wrap {\n    key_r : u8,\n}\n\nmodule KeyPresence {"),
            ("    key    = key_r", "    let w = Wrap { key_r }\n    key    = w.key_r"),
        ],
        codes: &[],
        near_miss: true,
        spec: "grammar-full.ebnf FieldInit (`x` is `x: x`, #204) + ADR-0052 §1 (secret → secret: same level)",
    },
    Special {
        kind: "near.shorthand-field-registered-valid",
        design: UI66,
        site: "let g = Gate { valid_r }; tx.valid = g.valid_r",
        edits: &[
            (PRODUCER66, "struct Gate {\n    valid_r : bool,\n}\n\nmodule Producer {"),
            (TXV, "    let g = Gate { valid_r }\n    tx.valid = g.valid_r"),
        ],
        codes: &[],
        near_miss: true,
        spec: "grammar-full.ebnf FieldInit (`x` is `x: x`, #204) + ADR-0050 §4 (valid from a register does not wait for ready)",
    },
    Special {
        kind: "near.shorthand-field-aligned",
        design: UI44,
        site: "let al = s1_d2; let st = Pair { al, s2 }; let both = st.al + st.s2",
        edits: &[
            (TIMED44, "struct Pair {\n    al : u32,\n    s2 : u32,\n}\n\n@strict_timing\nmodule DelayedAligned {"),
            (BOTH44, "    let al = s1_d2\n    let st = Pair { al, s2 }\n    let both  = st.al + st.s2"),
        ],
        codes: &[],
        near_miss: true,
        spec: "grammar-full.ebnf FieldInit (`x` is `x: x`, #204) + ADR-0037 (the stage register s1_d2 is 2 cycles, like s2: equal stages combine)",
    },
];
