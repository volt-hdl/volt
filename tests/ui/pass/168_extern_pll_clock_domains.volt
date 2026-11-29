// A PLL as an extern module (ADR-0150, clock identity): its clock output
// carries a declared domain (Fast), the crossing from osc into the PLL
// clock is synchronized in a child whose destination clock port is bound
// to p.c0 (sync() cannot name p.c0 in Top), and the raw reset reaches the
// PLL clock through that child's own reset synchronizer (Top cannot add a
// synchronizer for a clock of an instance output).
domain Osc  { clock = posedge, reset = sync active_high, frequency = 50.mhz }
domain Fast { clock = posedge, reset = sync active_high, frequency = 200.mhz }
domain Src  { clock = posedge, reset = sync active_high }
domain Dst  { clock = posedge, reset = sync active_high }

extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Fast
}

module Sink {
    in  src_clk : clock @Src
    in  dst_clk : clock @Dst
    in  rst     : reset(sync, active_high)
    in  a       : bool @Src
    out q       : bool @Dst
    reg a_r  : bool = false
    reg seen : bool = false
    on src_clk { a_r <= a }
    let a_dst = sync(a_r, dst_clk)
    on dst_clk { seen <= a_dst }
    q = seen
}

module Top {
    in  osc : clock @Osc
    in  rst : reset(sync, active_high)
    in  x   : bool @Osc
    out y   : bool @Fast
    let p = Pll { refclk: osc }
    let s = Sink { src_clk: osc, dst_clk: p.c0, rst: rst, a: x }
    y = s.q
}

// Output net (ADR-0079):
//~ NET-SKIP: the extern PLL has no @source body on purpose (the fixture shows the domain of an instance's clock output); the design is incomplete without external SV
