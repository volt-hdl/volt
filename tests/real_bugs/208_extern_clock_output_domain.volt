//~ E3001
//~ W3010
// #208: the clock outputs of an extern PLL had no clock domain. An
// instance's clock output without an annotation (or with a symbolic
// domain nothing binds) was Timeless, so every register stage clocked by
// it was Timeless too and fitted every domain: the three crossings below
// (osc -> c0, c0 -> c1, c1 -> osc) had no synchronizer and `volt check`
// reported nothing. The automatic reset 'rst' also reached the stages on
// c0 and c1, two unrelated clocks, without a warning. ADR-0150 (clock
// identity) rule 1: such an output opens a new domain per instance and
// port (shown as p.c0), so each crossing is E3001 (domain-inference.md
// K6/K8); rule 2: reset sharing (ADR-0065 R5') counts the clocks of
// instance outputs, so the reset shared by p.c0 and p.c1 is W3010.
// Fixed by the pull request that closes #208.
domain Osc { clock = posedge, reset = sync active_high, frequency = 50.mhz }

extern module Pll2 {
    in  refclk : clock
    out c0     : clock
    out c1     : clock @Out1
}

module Stage {
    in  clk : clock
    in  d   : u8
    out q   : u8
    reg r : u8 = 0
    on clk { r <= d + 1 }
    q = r
}

module Top {
    in  osc : clock @Osc
    in  x   : u8 @Osc
    out y   : u8 @Osc
    let p  = Pll2 { refclk: osc }
    let a0 = Stage { clk: p.c0, d: x }
    let a1 = Stage { clk: p.c1, d: a0.q }
    y = a1.q
}
