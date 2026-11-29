//~ E3001
// ADR-0150 (clock identity), #208: an instance's clock output without an
// annotation opens a new clock domain per instance and port (p.c0). The
// stage clocked by p.c0 reads x, a signal of osc, without a synchronizer:
// E3001 at the binding (domain-inference.md K6/K8). sync() cannot name
// p.c0 in Top; the crossing is written in a child whose clock port is
// bound to p.c0 (tests/ui/pass/168_extern_pll_clock_domains.volt).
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
    in  x   : bool @Osc
    out y   : bool
    let p = Pll { refclk: osc }
    let s = Stage { clk: p.c0, d: x }
    //~^ ERROR E3001
    y = false
}
