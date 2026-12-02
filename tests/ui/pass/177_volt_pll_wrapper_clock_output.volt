// ADR-0159: a Volt module passes the clock of a PLL out (`c0 = p.c0`), and a
// second Volt module wraps the first (two levels). The clock output of each
// wrapper takes its declared domain (Core), as the clock output of the
// extern PLL does (ADR-0150 rule 2); the counter in Top runs on `g.core`.
// Core has no reset, so no reset is shared between Osc and Core.
domain Osc  { clock = posedge, reset = sync active_high, frequency = 50.mhz }
domain Core { clock = posedge, reset = none, frequency = 100.mhz }

@source("rtl/177_pll.sv")
extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}

module PllWrap {
    in  refclk : clock @Osc
    out c0     : clock @Core
    let p = Pll { refclk: refclk }
    c0 = p.c0
}

module ClockGen {
    in  refclk : clock @Osc
    out core   : clock @Core
    let w = PllWrap { refclk: refclk }
    core = w.c0
}

module Ticker {
    in  clk : clock @Core
    out q   : u8 @Core
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}

module Top {
    in  osc : clock @Osc
    out q   : u8 @Core
    let g = ClockGen { refclk: osc }
    let c = Ticker { clk: g.core }
    q = c.q
}
