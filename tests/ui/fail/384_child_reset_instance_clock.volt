//~ E4011
// #507 (ADR-0152): Child's registers run on ca, which Top binds to the PLL
// output p.c0; cb carries no reset (its one use is an extern binding,
// ADR-0065 sec. 5.2). Top's raw reset gives osc a release chain but p.c0 has none,
// and Top has no automatic reset port: Child's 'rst' cannot be bound (the
// same answer as for a child whose sole clock is p.c0). Before, Child's
// 'rst' was bound to the chain of osc and released the registers on p.c0
// asynchronously, with no diagnostic.
domain Osc  { clock = posedge, reset = async active_high, frequency = 50.mhz }
domain Fast { clock = posedge, reset = async active_high, frequency = 200.mhz }

extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Fast
}

extern module Ext {
    in  clk : clock @Osc
    in  x   : bool @Osc
    out y   : bool @Osc
}

module Child {
    in  ca : clock @Fast
    in  cb : clock @Osc
    in  x  : bool @Osc
    in  d  : bool @Fast
    out yo : bool @Osc
    out q  : bool @Fast
    let e = Ext { clk: cb, x: x }
    yo = e.y
    reg r : bool = false
    on ca { r <= d }
    q = r
}

module Top {
    in  ext_rst : reset(async, active_high)
    in  osc : clock @Osc
    in  x   : bool @Osc
    in  d   : bool @Fast
    out yo  : bool @Osc
    out q   : bool @Fast
    let p = Pll { refclk: osc }
    let c = Child { ca: p.c0, cb: osc, x: x, d: d }
    //~^ ERROR needs the reset port 'rst'
    yo = c.yo
    q = c.q
}
