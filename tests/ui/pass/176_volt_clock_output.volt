// ADR-0159: a Volt module with a clock output port. `co` passes the input
// clock on (`co = ci`); the module runs a register on it, and the parent
// runs a counter on the instance's output `cp.co`. The port is an SV output,
// the instance binds it to the wire `cp_co`, and its domain is the domain of
// the clock bound to `ci` (ADR-0150 rule 2, as for an extern clock buffer).
domain A { clock = posedge, reset = sync active_high, frequency = 100.mhz }

module ClkPass {
    in  ci : clock @A
    in  d  : u8 @A
    out co : clock @ci
    out q  : u8 @A
    co = ci
    reg r : u8 = 0
    on co { r <= d }
    q = r
}

module Ticker {
    in  clk : clock @A
    out q   : u8 @A
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}

module Top {
    in  a_clk : clock @A
    in  d     : u8 @A
    out q     : u8 @A
    out n     : u8 @A
    let cp = ClkPass { ci: a_clk, d: d }
    let c  = Ticker { clk: cp.co }
    q = cp.q
    n = c.q
}
