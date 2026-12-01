//! Clock identity (ADR-0150, #208, #79): in CDC and in reset sharing
//! (R5/R5') a clock is its domain. An instance's clock output that has no
//! annotation, or a symbolic domain nothing binds, opens a new domain per
//! instance (`p.c0`); reset sharing counts clocks by domain, counts the
//! clocks of instance outputs, and does not count a clock output port that
//! drives no flop. R6 (reset convergence, #371) counts clock nets and does
//! not change: `rdc_converge_tests.rs`.
//!
//! The expected codes come from the specification and ADR-0150, by hand
//! (the repro forms of the decision note: 208a-p, 79a-g).

use volt_diagnostics::Diagnostic;
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

fn diags(src: &str) -> Vec<Diagnostic> {
    volt_diagnostics::set_lang(volt_diagnostics::Lang::En);
    let parsed = parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    analyze(&parsed.ast).diagnostics
}

/// Every code but W1001 (an unused port of a fixture), sorted: the order
/// of passes is not the point here.
fn codes(src: &str) -> Vec<String> {
    let mut c: Vec<String> = diags(src)
        .iter()
        .map(|d| d.code.as_str().to_string())
        .filter(|c| c != "W1001")
        .collect();
    c.sort();
    c
}

fn only(src: &str, code: &str) -> Vec<Diagnostic> {
    diags(src)
        .into_iter()
        .filter(|d| d.code.as_str() == code)
        .collect()
}

const OSC: &str = "domain Osc { clock = posedge, reset = sync active_high, frequency = 50.mhz }\n";

/// A register stage on its own clock (`clk` unannotated, K2).
const A: &str = "module A {\n    in clk : clock\n    in d : u8\n    out q : u8\n    \
                 reg r : u8 = 0\n    on clk { r <= d + 1 }\n    q = r\n}\n";

/// A one-bit register stage.
const B: &str = "module B {\n    in clk : clock\n    in d : bool\n    out q : bool\n    \
                 reg r : bool = false\n    on clk { r <= d }\n    q = r\n}\n";

/// The correct crossing: `sync()` inside a child whose destination clock
/// port is bound to the PLL output (the help of the E3001 below).
const CROSS: &str = "domain Src { clock = posedge, reset = sync active_high }\n\
                     domain Dst { clock = posedge, reset = sync active_high }\n\
                     module Cross {\n    in  src_clk : clock @Src\n    in  dst_clk : clock @Dst\n    \
                     in  a : bool @Src\n    out b : bool @Dst\n    b = sync(a, dst_clk)\n}\n";

/// 208a: osc -> c0 -> c1 -> osc through three register stages.
fn pll_chain(outputs: &str, extra: &str) -> String {
    format!(
        "{OSC}{extra}extern module Pll2 {{\n    in refclk : clock\n{outputs}}}\n{A}\
         module Top {{\n    in osc : clock @Osc\n    in x : u8 @Osc\n    out y : u8 @Osc\n    \
         let p = Pll2 {{ refclk: osc }}\n    let a0 = A {{ clk: p.c0, d: x }}\n    \
         let a1 = A {{ clk: p.c1, d: a0.q }}\n    y = a1.q\n}}\n"
    )
}

fn w3010_names(src: &str) -> Vec<String> {
    only(src, "W3010")
        .iter()
        .map(|d| d.message.clone())
        .collect()
}

// ═══ #208: the instance's clock output has a domain ═════════════════

#[test]
fn unannotated_pll_outputs_are_new_domains_208a() {
    let src = pll_chain("    out c0 : clock\n    out c1 : clock\n", "");
    assert_eq!(codes(&src), ["E3001", "E3001", "E3001", "W3010"]);
    // osc drives no flop in Top (only the extern's input, which carries
    // no reset): ADR-0065 R5' counts the clocks that sample the reset.
    let w = w3010_names(&src);
    assert!(w[0].contains("2 clocks ('p.c0', 'p.c1')"), "{}", w[0]);
}

#[test]
fn unbound_symbolic_pll_outputs_are_new_domains_208b() {
    let src = pll_chain("    out c0 : clock @Out0\n    out c1 : clock @Out1\n", "")
        .replace("in refclk : clock\n", "in refclk : clock @Ref\n");
    assert_eq!(codes(&src), ["E3001", "E3001", "E3001", "W3010"]);
}

#[test]
fn declared_pll_outputs_keep_their_domains_and_share_the_reset_208c() {
    let decls = "domain Fast { clock = posedge, reset = sync active_high, frequency = 200.mhz }\n\
                 domain Slow { clock = posedge, reset = sync active_high, frequency = 25.mhz }\n";
    let src = pll_chain(
        "    out c0 : clock @Fast\n    out c1 : clock @Slow\n",
        decls,
    )
    .replace("in refclk : clock\n", "in refclk : clock @Osc\n");
    assert_eq!(codes(&src), ["E3001", "E3001", "E3001", "W3010"]);
    // The register stages show the declared domains (unchanged by #208).
    assert!(
        only(&src, "E3001")
            .iter()
            .any(|d| d.spans.iter().any(|s| s.label == "@Fast")),
        "{:?}",
        only(&src, "E3001")
    );
}

/// 208d: an output annotated with the input clock's name is that clock
/// (a clock buffer): unchanged.
#[test]
fn an_output_named_after_its_input_clock_is_that_clock_208d() {
    let src = format!(
        "{OSC}domain Oth {{ clock = posedge, reset = sync active_high }}\n\
         extern module Buf {{\n    in i : clock\n    out o : clock @i\n}}\n{A}\
         module Top {{\n    in osc : clock @Osc\n    in oth : clock @Oth\n    in x : u8 @Oth\n    \
         out y : u8 @Osc\n    let b = Buf {{ i: osc }}\n    let a0 = A {{ clk: b.o, d: x }}\n    \
         y = a0.q\n}}\n"
    );
    // x (@Oth) into a stage on osc: one crossing; a0.q is @Osc.
    assert_eq!(only(&src, "E3001").len(), 1, "{:?}", codes(&src));
}

/// 208p: the crossing into the PLL clock is written correctly; the path
/// back into osc is not synchronized.
#[test]
fn an_unsynchronized_path_back_from_the_pll_clock_is_e3001_208p() {
    let src = format!(
        "{OSC}{CROSS}{B}extern module Pll {{\n    in refclk : clock\n    out c0 : clock\n}}\n\
         module Top {{\n    in osc : clock @Osc\n    in x : bool @Osc\n    out y : bool @Osc\n    \
         let p = Pll {{ refclk: osc }}\n    let c = Cross {{ src_clk: osc, dst_clk: p.c0, a: x }}\n    \
         let b0 = B {{ clk: p.c0, d: c.b }}\n    y = b0.q\n}}\n"
    );
    // W3010 twice: Top's automatic reset on osc and p.c0, and Cross's on
    // src_clk (the capture register of `a`) and dst_clk (the stages):
    // domain-inference.md K8c, ADR-0156 (#531).
    assert_eq!(codes(&src), ["E3001", "W3010", "W3010"]);
    assert_cross_shares_its_reset(&src);
}

/// Cross's W3010: its capture clock and its destination clock share the
/// automatic reset (ADR-0156). Cross is declared in every unit that uses
/// [`CROSS`], instantiated or not.
fn assert_cross_shares_its_reset(src: &str) {
    let w = only(src, "W3010");
    assert!(
        w.iter()
            .any(|d| d.message.contains("('src_clk', 'dst_clk')")),
        "{w:?}"
    );
}

/// Two instances of one PLL are two clocks (one new domain per instance).
#[test]
fn two_instances_of_one_pll_are_two_domains() {
    let src = format!(
        "{OSC}extern module Pll {{\n    in refclk : clock\n    out c0 : clock\n}}\n{A}\
         module Top {{\n    in osc : clock @Osc\n    in x : u8 @Osc\n    out y : u8 @Osc\n    \
         let p = Pll {{ refclk: osc }}\n    let q = Pll {{ refclk: osc }}\n    \
         let a0 = A {{ clk: p.c0, d: 0 }}\n    let a1 = A {{ clk: q.c0, d: a0.q }}\n    \
         y = 0\n}}\n"
    );
    let e = only(&src, "E3001");
    assert_eq!(e.len(), 1, "{:?}", codes(&src));
    let labels: Vec<&str> = e[0].spans.iter().map(|s| s.label.as_str()).collect();
    assert!(
        labels.contains(&"@q.c0") && labels.contains(&"@p.c0"),
        "{labels:?}"
    );
}

/// A data output annotated with the symbolic domain of a clock output is
/// in that clock's new domain: read on the same clock it is clean, read
/// in osc it is a crossing.
#[test]
fn a_data_output_in_the_clock_outputs_symbolic_domain_follows_it() {
    let pll = "extern module Gen {\n    in refclk : clock @Ref\n    out c0 : clock @Out0\n    \
               out d : u8 @Out0\n}\n";
    let top = |body: &str| {
        format!(
            "{OSC}{pll}{A}module Top {{\n    in osc : clock @Osc\n    out y : u8 @Osc\n    \
             let p = Gen {{ refclk: osc }}\n{body}}}\n"
        )
    };
    let same = top("    let a0 = A { clk: p.c0, d: p.d }\n    y = 0\n");
    assert!(only(&same, "E3001").is_empty(), "{:?}", codes(&same));
    let cross = top("    y = p.d\n");
    assert_eq!(codes(&cross), ["E3001"]);
}

// ═══ #208: the PLL clock leaves the top module (208m) ═══════════════

fn clock_out_top(pll_out: &str, top_out: &str, extra: &str) -> String {
    format!(
        "{OSC}{extra}extern module Pll2 {{\n    in refclk : clock\n    out c0 : clock{pll_out}\n}}\n{A}\
         module Top {{\n    in osc : clock @Osc\n    in x : u8 @Osc\n    out cout : clock{top_out}\n    \
         out y : u8 @Osc\n    reg ro : u8 = 0\n    let p = Pll2 {{ refclk: osc }}\n    \
         cout = p.c0\n    let a0 = A {{ clk: p.c0, d: 0 }}\n    on osc {{ ro <= x }}\n    y = ro\n}}\n"
    )
}

#[test]
fn a_pll_clock_given_out_as_an_unannotated_clock_output_is_e3001_208m() {
    let src = clock_out_top("", "", "");
    let e = only(&src, "E3001");
    assert_eq!(e.len(), 1, "{:?}", codes(&src));
    // The output clock port drives no flop: not a clock of the reset.
    let w = w3010_names(&src);
    assert_eq!(w.len(), 1, "{:?}", codes(&src));
    assert!(w[0].contains("('osc', 'p.c0')"), "{}", w[0]);
}

/// The help for a clock assigned to a clock is the domain declaration,
/// not `sync()` (a clock is not data).
#[test]
fn the_help_for_a_clock_output_is_a_domain_declaration() {
    let e = only(&clock_out_top("", "", ""), "E3001");
    let help = e[0].help.as_deref().unwrap_or_default();
    assert!(help.contains("out c0 : clock @"), "{help}");
    assert!(help.contains("out cout : clock @"), "{help}");
    assert!(!help.contains("sync("), "{help}");
    assert!(e[0].suggestions.is_empty(), "{:?}", e[0].suggestions);
    assert!(
        e[0].spans.iter().any(|s| s.label == "@p.c0"),
        "{:?}",
        e[0].spans
    );
}

/// The help applied (208c pattern): the PLL output and the top's clock
/// output carry one declared domain. The E3001 goes and nothing new comes.
#[test]
fn the_domain_declaration_help_applied_removes_the_e3001() {
    let before = codes(&clock_out_top("", "", ""));
    let after = codes(&clock_out_top(
        " @Fast",
        " @Fast",
        "domain Fast { clock = posedge, reset = sync active_high }\n",
    ));
    assert_eq!(before, ["E3001", "W3010"]);
    assert_eq!(after, ["W3010"]);
}

// ═══ #208: the help of a crossing into a PLL clock ══════════════════

fn into_pll(body: &str) -> String {
    format!(
        "{OSC}{CROSS}{B}extern module Pll {{\n    in refclk : clock\n    out c0 : clock\n}}\n\
         module Top {{\n    in osc : clock @Osc\n    in x : bool @Osc\n    out z : bool\n    \
         reg ro : bool = false\n    on osc {{ ro <= x }}\n    let p = Pll {{ refclk: osc }}\n{body}    \
         z = ro\n}}\n"
    )
}

#[test]
fn the_help_into_a_pll_clock_names_a_child_and_the_domain_declaration() {
    let src = into_pll("    let b0 = B { clk: p.c0, d: x }\n");
    let e = only(&src, "E3001");
    assert_eq!(e.len(), 1, "{:?}", codes(&src));
    assert_eq!(e[0].spans[0].label, "@p.c0");
    let help = e[0].help.as_deref().unwrap_or_default();
    // sync(x, p.c0) is not supported (E0003): the help never writes it.
    assert!(!help.contains("p.c0)"), "{help}");
    assert!(!help.contains("clock of p.c0"), "{help}");
    assert!(help.contains("sync("), "{help}");
    assert!(help.contains("child module"), "{help}");
    assert!(help.contains("out c0 : clock @"), "{help}");
    assert!(e[0].suggestions.is_empty(), "{:?}", e[0].suggestions);
}

/// The help applied (208o/208p pattern): the crossing moves into a child
/// that synchronizes onto its clock port bound to `p.c0`.
#[test]
fn the_child_sync_help_applied_removes_the_e3001() {
    let before = codes(&into_pll("    let b0 = B { clk: p.c0, d: x }\n"));
    let after = codes(&into_pll(
        "    let c = Cross { src_clk: osc, dst_clk: p.c0, a: x }\n    \
         let b0 = B { clk: p.c0, d: c.b }\n",
    ));
    // Each has Cross's own W3010 (ADR-0156, #531; see 208p) next to Top's.
    assert_eq!(before, ["E3001", "W3010", "W3010"]);
    assert_eq!(after, ["W3010", "W3010"]);
    assert_cross_shares_its_reset(&into_pll(""));
}

// ═══ #79: reset sharing counts clocks by domain ═════════════════════

fn two_ports(head: &str, c0: &str, c1: &str, data: &str) -> String {
    format!(
        "{head}module TwoPorts {{\n    in  c0 : clock{c0}\n    in  c1 : clock{c1}\n    \
         in  d  : u8{data}\n    out q  : u8{data}\n    reg(c0) r0 : u8 = 0\n    \
         reg(c1) r1 : u8 = 0\n    on c0 {{ r0 <= d }}\n    on c1 {{ r1 <= r0 }}\n    q = r1\n}}\n"
    )
}

#[test]
fn a_clock_port_annotated_with_another_is_one_clock_79a() {
    let src = two_ports("", "", " @c0", " @c0");
    assert_eq!(codes(&src), Vec::<String>::new());
}

#[test]
fn a_forward_reference_is_one_clock_too_79b() {
    let src =
        "module TwoPorts {\n    in  c1 : clock @c0\n    in  c0 : clock\n    in  d  : u8 @c0\n    \
               out q  : u8 @c0\n    reg(c0) r0 : u8 = 0\n    reg(c1) r1 : u8 = 0\n    \
               on c0 { r0 <= d }\n    on c1 { r1 <= r0 }\n    q = r1\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

#[test]
fn two_ports_of_one_declared_domain_are_one_clock_79c() {
    let head = "domain Core { clock = posedge, reset = sync active_high, frequency = 100.mhz }\n";
    let src = two_ports(head, " @Core", " @Core", " @Core");
    assert_eq!(codes(&src), Vec::<String>::new());
}

/// 79d: the async form was a hard E3003; it compiles now. The unit root
/// keeps its R1 warning (ADR-0065: an async automatic port of the root).
#[test]
fn async_reset_of_one_declared_domain_on_two_ports_compiles_79d() {
    let head = "domain Core { clock = posedge, reset = async active_low, frequency = 100.mhz }\n";
    let src = two_ports(head, " @Core", " @Core", " @Core");
    assert_eq!(codes(&src), ["W3009"]);
}

#[test]
fn unannotated_data_in_two_same_domain_ports_stays_e3010_79e() {
    let src = two_ports("", "", " @c0", "");
    assert_eq!(codes(&src), ["E3010", "E3010"]);
}

#[test]
fn sync_between_two_ports_of_one_domain_keeps_only_w3002_79f() {
    let src = "module TwoPorts {\n    in  c0 : clock\n    in  c1 : clock @c0\n    \
               in  a  : bool @c0\n    out b  : bool @c0\n    reg(c0) r0 : bool = false\n    \
               on c0 { r0 <= a }\n    b = sync(r0, c1)\n}\n";
    assert_eq!(codes(src), ["W3002"]);
}

/// 79g: two different domains on one child's same-domain ports are E3014;
/// the parent's two domains really share its reset (W3010 stays).
#[test]
fn two_domains_into_one_childs_ports_keep_e3014_and_the_real_w3010_79g() {
    let head = "domain Fast { clock = posedge, reset = sync active_high }\n\
                domain Slow { clock = posedge, reset = sync active_high }\n";
    let src = format!(
        "{}module Top {{\n    in fc : clock @Fast\n    in sc : clock @Slow\n    in d : u8 @Fast\n    \
         out q : u8 @Fast\n    let t = TwoPorts {{ c0: fc, c1: sc, d: d }}\n    q = t.q\n}}\n",
        two_ports(head, "", " @c0", " @c0")
    );
    assert_eq!(codes(&src), ["E3014", "W3010"]);
    assert!(w3010_names(&src)[0].contains("('fc', 'sc')"));
}

// ═══ #79 + #208: the #371 design with an automatic reset ════════════

fn core_pll(reset: &str, outputs: &str, bindings: &str) -> String {
    format!(
        "domain Core {{ clock = posedge, reset = {reset} }}\n\
         extern module Pll {{\n    in  clk_in : clock @Core\n{outputs}}}\n\
         module Child {{\n    in  clk : clock @Core\n    in  d : u8 @Core\n    out q : u8 @Core\n    \
         reg r : u8 = 0\n    on clk {{ r <= d }}\n    q = r\n}}\n\
         module Top {{\n    in  clk : clock @Core\n    in  d : u8 @Core\n    out q1 : u8 @Core\n    \
         out q2 : u8 @Core\n    reg r : u8 = 0\n    on clk {{ r <= d }}\n    \
         let p = Pll {{ clk_in: clk }}\n{bindings}    q1 = a.q\n    q2 = b.q + r\n}}\n"
    )
}

/// `clk` and `p.clk_o` are both @Core: one domain, one clock of the
/// automatic reset. Without #79 the #208 counting would give a W3010 here
/// (an E3003 with an async reset).
#[test]
fn a_pll_output_in_the_input_clocks_domain_shares_no_reset() {
    let one = "    out clk_o  : clock @Core\n";
    let two = "    out clk_o  : clock @Core\n    out clk_p  : clock @Core\n";
    let same =
        "    let a = Child { clk: p.clk_o, d: d }\n    let b = Child { clk: p.clk_o, d: d }\n";
    let split =
        "    let a = Child { clk: p.clk_o, d: d }\n    let b = Child { clk: p.clk_p, d: d }\n";
    for (outputs, bindings) in [(one, same), (two, split)] {
        let sync = core_pll("sync active_high", outputs, bindings);
        assert_eq!(codes(&sync), Vec::<String>::new());
        let asynch = core_pll("async active_low", outputs, bindings);
        assert_eq!(codes(&asynch), ["W3009"]);
    }
}

/// The same design with an unannotated PLL output: the output is a clock
/// of its own, so the automatic reset is really shared (R5 / R5').
#[test]
fn an_unannotated_pll_output_shares_the_automatic_reset() {
    let outputs = "    out clk_o  : clock\n";
    let bindings =
        "    let a = Child { clk: p.clk_o, d: 0 }\n    let b = Child { clk: p.clk_o, d: 0 }\n";
    let fix = |s: String| {
        s.replace("q1 = a.q\n", "q1 = 0\n")
            .replace("q2 = b.q + r\n", "q2 = r\n")
    };
    let sync = fix(core_pll("sync active_high", outputs, bindings));
    assert_eq!(codes(&sync), ["W3010"]);
    assert!(w3010_names(&sync)[0].contains("('clk', 'p.clk_o')"));
    let asynch = fix(core_pll("async active_low", outputs, bindings));
    assert_eq!(codes(&asynch), ["E3003"]);
}

// ═══ #79: a clock output port that drives no flop ═══════════════════

/// A clock output port assigned from an input clock samples no reset
/// (208n's false W3010). One that also triggers an `on` block does.
#[test]
fn a_clock_output_port_counts_only_when_it_drives_flops() {
    let decls = "domain Fast { clock = posedge, reset = sync active_high }\n";
    let pll = "extern module Pll {\n    in refclk : clock @Osc\n    out c0 : clock @Fast\n}\n";
    let top = |body: &str| {
        format!(
            "{OSC}{decls}{pll}module Top {{\n    in osc : clock @Osc\n    out cout : clock @Fast\n    \
             in x : u8 @Osc\n    out y : u8 @Osc\n    out z : u8 @Fast\n    reg ro : u8 = 0\n    \
             on osc {{ ro <= x }}\n    y = ro\n    let p = Pll {{ refclk: osc }}\n    cout = p.c0\n{body}}}\n"
        )
    };
    let quiet = top("    z = 0\n");
    assert_eq!(codes(&quiet), Vec::<String>::new());
    let flops = top("    reg rf : u8 = 0\n    on cout { rf <= rf + 1 }\n    z = rf\n");
    assert_eq!(codes(&flops), ["W3010"]);
    assert!(w3010_names(&flops)[0].contains("('osc', 'cout')"));
}

#[test]
fn a_clock_output_assigned_from_its_input_samples_no_reset() {
    let src = "module M {\n    in ci : clock\n    out co : clock @ci\n    in d : u8 @ci\n    out q : u8 @ci\n    \
               reg r : u8 = 0\n    on ci { r <= d }\n    co = ci\n    q = r\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

// ═══ The reset help when a clock of an instance output shares it ════

fn shared_with_pll(reset: &str, top_raw: &str, child_raw: &str, bind_raw: &str) -> String {
    format!(
        "domain Osc  {{ clock = posedge, reset = {reset} }}\n\
         domain Fast {{ clock = posedge, reset = {reset} }}\n\
         extern module Pll {{\n    in refclk : clock @Osc\n    out c0 : clock @Fast\n}}\n\
         module B {{\n    in clk : clock @Fast\n{child_raw}    in d : bool @Fast\n    out q : bool @Fast\n    \
         reg r : bool = false\n    on clk {{ r <= d }}\n    q = r\n}}\n\
         module Top {{\n    in osc : clock @Osc\n{top_raw}    in x : bool @Osc\n    out y : bool @Osc\n    \
         out z : bool @Fast\n    reg ro : bool = false\n    on osc {{ ro <= x }}\n    y = ro\n    \
         let p = Pll {{ refclk: osc }}\n    let b0 = B {{ clk: p.c0, {bind_raw}d: false }}\n    z = b0.q\n}}\n"
    )
}

/// The raw-port suggestion would leave the child on `p.c0` without its
/// automatic reset (E4011): no suggestion; the help gives the raw reset
/// to that child, which synchronizes it on its own clock.
#[test]
fn a_shared_reset_with_an_instance_clock_has_no_raw_port_suggestion() {
    for (reset, code, kind) in [
        ("sync active_high", "W3010", "reset(sync, active_high)"),
        ("async active_low", "E3003", "reset(async, active_low)"),
    ] {
        let src = shared_with_pll(reset, "", "", "");
        let d = only(&src, code);
        assert_eq!(d.len(), 1, "{reset}: {:?}", codes(&src));
        assert!(d[0].suggestions.is_empty(), "{:?}", d[0].suggestions);
        let help = d[0].help.as_deref().unwrap_or_default();
        assert!(help.contains("'p.c0'") && help.contains("'b0'"), "{help}");
        assert!(help.contains(&format!(": {kind})")), "{help}");
        // The second clock's label is on the binding that clocks the child.
        assert!(
            d[0].spans.iter().any(|s| s.label.contains("also reset by")),
            "{:?}",
            d[0].spans
        );
    }
}

/// The help applied: a raw reset here and in the child on `p.c0`, bound.
#[test]
fn the_instance_clock_reset_help_applied_is_clean() {
    for (reset, raw) in [
        ("sync active_high", "reset(sync, active_high)"),
        ("async active_low", "reset(async, active_low)"),
    ] {
        let port = if reset.starts_with("sync") {
            "rst"
        } else {
            "rst_n"
        };
        let line = format!("    in {port} : {raw}\n");
        let src = shared_with_pll(reset, &line, &line, &format!("{port}: {port}, "));
        assert_eq!(codes(&src), Vec::<String>::new(), "{reset}");
    }
}

/// Without a clock of an instance output the raw-port suggestion stays.
#[test]
fn a_shared_reset_of_two_ports_keeps_the_raw_port_suggestion() {
    let src = "domain Fast { clock = posedge, reset = sync active_high }\n\
               domain Slow { clock = posedge, reset = sync active_high }\n\
               module M {\n    in fc : clock @Fast\n    in sc : clock @Slow\n    in a : u8 @Fast\n    \
               out qa : u8 @Fast\n    out qb : u8 @Slow\n    reg(fc) ra : u8 = 0\n    reg(sc) rb : u8 = 0\n    \
               on fc { ra <= a }\n    on sc { rb <= rb + 1 }\n    qa = ra\n    qb = rb\n}\n";
    let d = only(src, "W3010");
    assert_eq!(d[0].suggestions.len(), 1);
}

// ═══ The E3001 notes and the other helps that name a domain ═════════

#[test]
fn a_clock_assigned_to_a_clock_has_no_metastability_note() {
    let e = only(&clock_out_top("", "", ""), "E3001");
    let notes: Vec<&str> = e[0].notes.iter().map(|n| n.text.as_str()).collect();
    assert!(
        notes.iter().any(|n| n.contains("two unrelated clocks")),
        "{notes:?}"
    );
    assert!(
        !notes
            .iter()
            .any(|n| n.contains("metastability") || n.contains("AsyncFifo")),
        "{notes:?}"
    );
    // A data crossing keeps them.
    let data = only(&into_pll("    let b0 = B { clk: p.c0, d: x }\n"), "E3001");
    let notes: Vec<&str> = data[0].notes.iter().map(|n| n.text.as_str()).collect();
    assert!(
        notes.iter().any(|n| n.contains("metastability")),
        "{notes:?}"
    );
}

fn joined(body: &str) -> String {
    format!(
        "{OSC}extern module Pll2 {{\n    in refclk : clock\n    out c0 : clock\n    out c1 : clock\n}}\n{A}\
         module Top {{\n    in osc : clock @Osc\n    in x : u8 @Osc\n    out y : u8 @Osc\n    \
         let p = Pll2 {{ refclk: osc }}\n    let a0 = A {{ clk: p.c0, d: 0 }}\n    \
         let a1 = A {{ clk: p.c1, d: 0 }}\n{body}}}\n"
    )
}

/// A gate of an instance clock and osc: the help synchronizes into osc,
/// never into `p.c0`; a gate of two instance clocks gets the child help.
#[test]
fn a_combinational_crossing_never_names_the_clock_of_an_instance_output() {
    for body in ["    y = a0.q + x\n", "    y = x + a0.q\n"] {
        let e = only(&joined(body), "E3001");
        let help = e[0].help.as_deref().unwrap_or_default();
        assert!(help.contains("<clock of Osc>"), "{body}: {help}");
    }
    let e = only(&joined("    let s = a0.q + a1.q\n    y = 0\n"), "E3001");
    assert_eq!(e.len(), 1);
    let help = e[0].help.as_deref().unwrap_or_default();
    assert!(!help.contains("<clock of p."), "{help}");
    assert!(help.contains("child module"), "{help}");
}

/// A clockless child that joins an instance clock and osc (K8b): the help
/// synchronizes into osc.
#[test]
fn a_clockless_merge_never_names_the_clock_of_an_instance_output() {
    let src = joined(
        "    let g = Or2 { a: a0.q, b: x }\n    y = g.o\n",
    )
    .replace(
        "module Top {",
        "module Or2 {\n    in a : u8\n    in b : u8\n    out o : u8\n    o = a | b\n}\nmodule Top {",
    );
    let e = only(&src, "E3001");
    assert_eq!(e.len(), 1, "{:?}", codes(&src));
    let help = e[0].help.as_deref().unwrap_or_default();
    assert!(help.contains("<clock of Osc>"), "{help}");
}

// ═══ Boundaries of the two rules ════════════════════════════════════

/// A clock output in the symbolic domain of a bound input clock is that
/// input's clock (the input binds the symbol, K8 step 1): no new domain.
#[test]
fn a_clock_output_in_its_bound_inputs_symbolic_domain_is_that_clock() {
    let src = format!(
        "{OSC}extern module Buf {{\n    in i : clock @Sym\n    out o : clock @Sym\n}}\n{A}\
         module Top {{\n    in osc : clock @Osc\n    in x : u8 @Osc\n    out y : u8 @Osc\n    \
         let b = Buf {{ i: osc }}\n    let a0 = A {{ clk: b.o, d: x }}\n    y = a0.q\n}}\n"
    );
    assert_eq!(codes(&src), Vec::<String>::new());
}

/// A child on a PLL clock whose clock is fed by its own raw reset port
/// samples no automatic reset of the parent: only osc samples 'rst'.
#[test]
fn a_child_on_an_instance_clock_with_its_own_raw_reset_shares_nothing() {
    let src = "domain Osc  { clock = posedge, reset = sync active_high }\n\
               domain Fast { clock = posedge, reset = sync active_high }\n\
               extern module Pll {\n    in refclk : clock @Osc\n    out c0 : clock @Fast\n}\n\
               module B {\n    in clk : clock @Fast\n    in rst : reset(sync, active_high)\n    \
               in d : bool @Fast\n    out q : bool @Fast\n    reg r : bool = false\n    \
               on clk { r <= d }\n    q = r\n}\n\
               module Top {\n    in osc : clock @Osc\n    in prst : reset(sync, active_high) @Fast\n    \
               in x : bool @Osc\n    out y : bool @Osc\n    out z : bool @Fast\n    reg ro : bool = false\n    \
               on osc { ro <= x }\n    y = ro\n    let p = Pll { refclk: osc }\n    \
               let b0 = B { clk: p.c0, rst: prst, d: false }\n    z = b0.q\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

/// Data read from a register on a PLL clock into osc is an ordinary
/// crossing into a clock of this module: the sync() help and the
/// metastability note, not the help of a clock output.
#[test]
fn data_from_an_instance_clock_into_a_port_clock_keeps_the_sync_help() {
    let src = format!(
        "{OSC}{B}extern module Pll {{\n    in refclk : clock\n    out c0 : clock\n}}\n\
         module Top {{\n    in osc : clock @Osc\n    out y : bool @Osc\n    \
         let p = Pll {{ refclk: osc }}\n    let b0 = B {{ clk: p.c0, d: false }}\n    y = b0.q\n}}\n"
    );
    let e = only(&src, "E3001");
    assert_eq!(e.len(), 1, "{:?}", codes(&src));
    let help = e[0].help.as_deref().unwrap_or_default();
    assert!(help.contains("sync(") && help.contains("osc"), "{help}");
    assert!(!help.contains("out c0 : clock"), "{help}");
    let notes: Vec<&str> = e[0].notes.iter().map(|n| n.text.as_str()).collect();
    assert!(
        notes.iter().any(|n| n.contains("metastability")),
        "{notes:?}"
    );
}
