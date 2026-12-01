//~ PASS
// Guarded by crates/volt-driver/tests/instance_clock_constraints_tests.rs
// (issue_514_pll_clock_bridges_are_bounded_in_the_parent_files): the
// real-bug runner reads the codes of `volt check`, which are PASS on
// 0.1.9 too, and W0022 is not one of them: it is reported when a
// constraint file is requested (`volt build --emit=sdc,xdc`); the test
// reads the generated .sdc and .xdc and the warnings of that build.
// #514: the clock outputs of the extern PLL carry declared domains with a
// frequency (Core 100 MHz, Io 25 MHz), and Fabric's clock ports are bound
// to them. Fabric's own .xdc bounds its bridges with the period of their
// source clock (ADR-0065 sec. 4.2): the gray pointers of the AsyncFifo get
// set_max_delay -datapath_only 10.000 (wgray, Core) and 40.000 (rgray, Io)
// with set_bus_skew, the sync() of done_r 10.000. Top's files did not know
// the PLL clocks: every bridge clocked by them was '? -> ?' and
// set_false_path, set_bus_skew was lost, and no diagnostic said so.
// ADR-0157: the constraint model reads the domain of p.c0 and p.c1 from
// domain inference, the bridges in Top's files get the same bounds as in
// Fabric's, and W0022 names each PLL clock, which gets no create_clock in
// Top's files. Fixed by the pull request that closes #514.

domain Osc  { clock = posedge, reset = sync active_high, frequency = 50.mhz }
domain Core { clock = posedge, reset = sync active_high, frequency = 100.mhz }
domain Io   { clock = posedge, reset = sync active_high, frequency = 25.mhz }

extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
    out c1     : clock @Io
}

module Fabric {
    in  core_clk : clock @Core
    in  io_clk   : clock @Io
    in  rst      : reset(sync, active_high)
    in  d        : u8 @Core
    in  v        : bool @Core
    out q        : u8 @Io
    out done     : bool @Io

    reg n : u8 = 0
    reg done_r : bool = false
    on core_clk {
        n <= n + 1
        done_r <= n == 255
    }
    wire pop : bool @Io
    let f = AsyncFifo<u8, 8> { wr_clk: core_clk, wr_data: d, wr_en: v, rd_clk: io_clk, rd_en: pop }
    pop = !f.rd_empty
    reg o : u8 = 0
    on io_clk { o <= f.rd_data }
    q = o
    done = sync(done_r, io_clk)
}

pub module Top {
    in  osc  : clock @Osc
    in  rst  : reset(sync, active_high)
    in  d    : u8 @Core
    in  v    : bool @Core
    out q    : u8 @Io
    out done : bool @Io
    let p = Pll { refclk: osc }
    let fab = Fabric { core_clk: p.c0, io_clk: p.c1, rst: rst, d: d, v: v }
    q = fab.q
    done = fab.done
}
