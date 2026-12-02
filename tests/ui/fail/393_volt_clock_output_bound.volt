//~ E4011
// `co` is a clock output of ClkPass: the module drives it (ADR-0159). An
// output is read as `cp.co`, never written in the instance literal (sv-mapping
// sec. 9), so binding a value to it is an error, as for a data output.

domain A { clock = posedge, reset = sync active_high, frequency = 100.mhz }

module ClkPass {
    in  ci : clock @A
    out co : clock @ci
    co = ci
}

module Top {
    in  a_clk : clock @A
    in  b_clk : clock @A
    let cp = ClkPass { ci: a_clk, co: b_clk }
    //~^ ERROR output port 'co' of instance 'cp' cannot be bound in the instance literal
}
