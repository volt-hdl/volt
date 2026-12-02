//~ E4011
// Top synchronizes its raw reset to osc and binds that chain to the
// automatic reset of `w`; the registers of `w` run on `w.p.c0`, the output
// of a PLL inside it. Top has no synchronizer for that clock: the same
// design in one module is E4011 (sv-mapping.md sec. 7.1, step 3), and so
// is the hierarchy (ADR-0158, #539). Up to 0.1.10 the generator bound
// `.rst(rst_sync_osc_stage1)` with no diagnostic. The help passes the raw
// reset down to the module clocked by the PLL output.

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

module Top {
    in  rst : reset(async, active_high)
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    reg r : u8 = 0
    on osc { r <= d }
    let w = PllCnt { refclk: osc }
    //~^ ERROR instance 'w' needs the reset port 'rst' on 'w.p.c0', a clock inside it, but module 'Top' cannot release a reset synchronously to that clock
    q = w.q
    z = r
}
