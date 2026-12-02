// A PLL inside a child clocks a counter; the reset reaches it as a raw
// port at every level down to the module whose clock port is bound to the
// PLL output (Top -> PllCnt -> CoreCnt, `rst: rst`). CoreCnt adds the
// reset synchronizer on its own clock, Top adds one on osc for its own
// register and for OscChild. No reset is released to a clock it is not
// synchronous to: no diagnostic (ADR-0065 sec. 2, ADR-0158, #539).
domain Osc  { clock = posedge, reset = async active_high, frequency = 50.mhz }
domain Core { clock = posedge, reset = async active_high, frequency = 100.mhz }

extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}

module CoreCnt {
    in  rst : reset(async, active_high)
    in  clk : clock @Core
    out q   : u8 @Core
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}

module OscChild {
    in  clk : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Osc
    reg r : u8 = 0
    on clk { r <= d }
    q = r
}

module PllCnt {
    in  rst    : reset(async, active_high)
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    let c = CoreCnt { clk: p.c0, rst: rst }
    q = c.q
}

module Top {
    in  rst : reset(async, active_high)
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    let w = PllCnt { refclk: osc, rst: rst }
    let o = OscChild { clk: osc, d: d }
    q = w.q
    z = o.q
}

// Output net (ADR-0079):
//~ NET-SKIP: the extern PLL has no @source body on purpose (the fixture shows the reset path to a clock of an instance output); the design is incomplete without external SV
