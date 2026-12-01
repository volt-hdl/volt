//~ PASS
// Guarded by crates/volt-driver/tests/sync_source_clock_tests.rs
// (issue_372_sources_behind_nine_lets_an_instance_output_and_a_wire_are_bounded):
// the real-bug runner reads only the codes of `volt check`, which are PASS
// on 0.1.8 too; the test reads the generated .sdc and .xdc.
// #372: the constraint files took the source clock of a sync() from a
// shallow trace of the source text (eight let steps; no instance output,
// no wire driven in a comb block). Domain inference put every source below
// in domain A, yet the .xdc wrote `# sync 'sync_l9': ? -> b_clk` and
// `set_false_path` for the path into each first synchronizer stage: Vivado
// did not time it at all, while the same crossing through eight lets got
// `set_max_delay -datapath_only 10.000` (ADR-0065 sec. 4.2: T is the period
// of the source clock; a false path only when the source has no clock or
// its clock no frequency, docs/spec/cli-contract.md). The design is valid:
// every crossing goes through sync(), so `volt check` reports nothing.
// Fixed by the pull request that closes #372 (ADR-0153): the constraint
// model reads the source's domain from domain inference.

domain A { clock = posedge, reset = none, frequency = 100.mhz, }
domain B { clock = posedge, reset = none, frequency = 50.mhz, }

module Src {
    in  clk : clock @A
    in  d   : bool  @A
    out o   : bool  @A

    reg r : bool = false
    on clk {
        r <= d
    }
    o = r
}

pub module SyncSourceClock {
    in  a_clk : clock @A
    in  b_clk : clock @B
    in  d     : bool  @A
    out y9    : bool  @B
    out yi    : bool  @B
    out yw    : bool  @B

    reg r : bool = false
    on a_clk {
        r <= d
    }

    // Nine lets: the trace gave up after eight.
    let l1 = r
    let l2 = l1
    let l3 = l2
    let l4 = l3
    let l5 = l4
    let l6 = l5
    let l7 = l6
    let l8 = l7
    let l9 = l8
    y9 = sync(l9, b_clk)

    // An instance output bound by a let.
    let s  = Src { clk: a_clk, d: d }
    let so = s.o
    yi = sync(so, b_clk)

    // A wire driven in a comb block.
    wire w : bool
    comb {
        w = !r
    }
    yw = sync(w, b_clk)
}
