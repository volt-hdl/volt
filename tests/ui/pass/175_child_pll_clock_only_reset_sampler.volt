// A PLL inside a child clocks a counter, and nothing else in the design
// samples the automatic reset: Top's clock goes to the child only, where
// it feeds the PLL (an extern binding carries no reset). The reset `rst`
// is sampled by one clock, `w.p.c0`: no sharing (ADR-0065 R5', ADR-0158,
// #539). The same design in one module is clean too.
domain Osc  { clock = posedge, reset = sync active_high, frequency = 50.mhz }
domain Core { clock = posedge, reset = sync active_high, frequency = 100.mhz }

extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}

module CoreCnt {
    in  clk : clock @Core
    out q   : u8 @Core
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}

module PllCnt {
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    let c = CoreCnt { clk: p.c0 }
    q = c.q
}

module Top {
    in  osc : clock @Osc
    out q   : u8 @Core
    let w = PllCnt { refclk: osc }
    q = w.q
}

// Output net (ADR-0079):
//~ NET-SKIP: the extern PLL has no @source body on purpose (the fixture shows which clocks sample a reset); the design is incomplete without external SV
