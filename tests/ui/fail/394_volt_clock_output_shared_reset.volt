//~ E3003
// PllOut passes the clock of its PLL out (`c0 = p.c0`) and runs a counter on
// it (`on c0`); Top's own child runs on osc. The automatic reset `rst` of Top
// reaches both: `osc` and `w.c0`, the clock output of instance `w`, are two
// async domains on one port (ADR-0065 R5). The clock output of a Volt module
// samples the reset in its parent as the clock output of an extern does
// (ADR-0150 rule 2, ADR-0159): the same design with the PLL and the counter
// in Top is E3003 too.

domain Osc  { clock = posedge, reset = async active_high, frequency = 50.mhz }
domain Core { clock = posedge, reset = async active_high, frequency = 100.mhz }

extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}

module OscChild {
    in  clk : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Osc
    reg r : u8 = 0
    on clk { r <= d }
    q = r
}

module PllOut {
    in  refclk : clock @Osc
    out c0     : clock @Core
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    c0 = p.c0
    reg r : u8 = 0
    on c0 { r <= r + 1 }
    q = r
}

module Top {
    in  osc : clock @Osc
    //~^ ERROR asynchronous reset 'rst' is shared by 2 clock domains without synchronization
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    let w = PllOut { refclk: osc }
    let o = OscChild { clk: osc, d: d }
    q = w.q
    z = o.q
}
