//~ E3003
// A PLL two levels down (Top -> Outer -> PllCnt) clocks a counter on its
// output c0; Top's own register runs on osc. The automatic reset `rst` of
// Top reaches both: `osc` and `w.w.p.c0`, a clock inside instance `w`, are
// two async domains on one port (ADR-0065 R5). A child brings the reset
// samplers it has inside it to its parent, so the hierarchy gets the
// diagnostic the same design gets in one module (ADR-0158, #539). The help
// names every module on the way down to the one clocked by the PLL output.

domain Osc  { clock = posedge, reset = async active_high, frequency = 50.mhz }
domain Core { clock = posedge, reset = async active_high, frequency = 100.mhz }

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

module Outer {
    in  refclk : clock @Osc
    out q      : u8 @Core
    let w = PllCnt { refclk: refclk }
    q = w.q
}

module Top {
    in  osc : clock @Osc
    //~^ ERROR asynchronous reset 'rst' is shared by 2 clock domains without synchronization
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    reg r : u8 = 0
    on osc { r <= d }
    let w = Outer { refclk: osc }
    q = w.q
    z = r
}
