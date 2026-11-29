//~ W3010
// ADR-0150 (clock identity), #208: reset sharing (ADR-0065 R5') counts the
// clock of an instance output. Top's automatic reset 'rst' is sampled by
// the register on osc and by the stage clocked by the PLL output p.c0, a
// clock of its own domain: W3010. This module cannot synchronize a reset
// to p.c0, so the help gives the raw reset to the child on p.c0
// (tests/ui/pass/168_extern_pll_clock_domains.volt).
domain Osc { clock = posedge, reset = sync active_high }

extern module Pll {
    in  refclk : clock
    out c0     : clock
}

module Stage {
    in  clk : clock
    in  d   : bool
    out q   : bool
    reg r : bool = false
    on clk { r <= d }
    q = r
}

module Top {
    in  osc : clock @Osc
    //~^ ERROR W3010
    in  x   : bool @Osc
    out y   : bool @Osc
    reg seen : bool = false
    on osc { seen <= x }
    y = seen
    let p = Pll { refclk: osc }
    let s = Stage { clk: p.c0, d: false }
}
