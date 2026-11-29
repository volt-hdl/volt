// ADR-0150 (clock identity), #79: reset sharing (ADR-0065 R5) counts
// clocks by domain. TwoPorts has two clock ports of one domain (Core,
// async reset): one clock, so its automatic rst_n is released in step
// with it and there is no E3003. Top gives it the reset synchronized to
// the clock bound to both ports.
domain Core { clock = posedge, reset = async active_low, frequency = 100.mhz }

module TwoPorts {
    in  c0 : clock @Core
    in  c1 : clock @Core
    in  d  : u8 @Core
    out q  : u8 @Core
    reg(c0) r0 : u8 = 0
    reg(c1) r1 : u8 = 0
    on c0 { r0 <= d }
    on c1 { r1 <= r0 }
    q = r1
}

module Top {
    in  clk   : clock @Core
    in  rst_n : reset(async, active_low)
    in  d     : u8 @Core
    out q     : u8 @Core
    let t = TwoPorts { c0: clk, c1: clk, d: d }
    q = t.q
}
