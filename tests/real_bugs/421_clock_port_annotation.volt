//~ PASS
// Guarded by crates/volt-driver/tests/sync_source_clock_tests.rs
// (issue_421_port_annotated_with_a_clock_port_is_captured_and_bounded,
// port_annotated_with_a_clock_port_is_sampled_in_its_clock_then_in_the_destination,
// clock_port_annotated_with_a_clock_port_gets_create_clock_and_no_w0022):
// the real-bug runner reads only the codes of `volt check`, which are PASS
// on 0.1.8 too; the tests read the generated constraint files and netlist.
// #421: a signal annotated with the name of a clock port (`@a_clk`) is in
// that clock's domain (docs/spec/domain-inference.md K1, ADR-0150), and
// domain inference says so. The constraint model and the SV emitter
// compared the annotation text with the domain names of the clock ports:
// - the .xdc wrote `# sync 'sync_d': ? -> b_clk` and `set_false_path
//   -from [get_ports d]`, so the crossing went untimed (ADR-0065 sec. 4.2
//   asks for set_max_delay -datapath_only with the source clock's period);
// - the SV sampled `d` on b_clk with no capture register `sync_d_src`
//   (ADR-0054: a port from another domain is first captured in its own
//   clock), which an `@A` annotation gets.
// The same reading lost the domain of a clock port annotated with another
// clock port (the child Ticks: `in c1 : clock @c0`, a comment on #421): `volt
// build --emit=sdc,xdc` warned W0022 ("clock port 'c1' has no frequency")
// and wrote no create_clock for c1, so its flops were untimed, although
// domain A declares 100 MHz. The design is valid, so `volt check` reports
// nothing (W0022 belongs to --emit=sdc,xdc). Fixed by the pull request
// that closes #421 (ADR-0153).

domain A { clock = posedge, reset = none, frequency = 100.mhz, }
domain B { clock = posedge, reset = none, frequency = 50.mhz, }

module Ticks {
    in  c0 : clock @A
    in  c1 : clock @c0
    out m  : bool  @A
    out n  : u8    @A

    reg m_r : bool = false
    on c0 {
        m_r <= !m_r
    }
    reg n_r : u8 = 0
    on c1 {
        n_r <= n_r + 1
    }
    m = m_r
    n = n_r
}

pub module ClockPortAnnotation {
    in  a_clk : clock @A
    in  b_clk : clock @B
    in  d     : bool  @a_clk
    out y     : bool  @B
    out m     : bool  @A
    out n     : u8    @A

    y = sync(d, b_clk)

    let cnt = Ticks { c0: a_clk, c1: a_clk }
    m = cnt.m
    n = cnt.n
}
