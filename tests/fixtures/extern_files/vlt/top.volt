// rtl/limit.sv compares 2 bits with a 32-bit parameter: Verilator warns
// (WIDTHEXPAND) and the waiver file rtl/waivers.vlt turns it off. A .vlt
// file goes to Verilator only, before the sources; volt verify does not
// read it (ADR-0164).
@source("rtl/limit.sv", "rtl/waivers.vlt")
extern module Limit {
    in  clk      : clock
    in  a        : u2
    out at_limit : bool
}

module Top {
    in  clk      : clock
    in  a        : u2
    out at_limit : bool

    let l = Limit { clk: clk, a: a }
    at_limit = l.at_limit

    invariant: at_limit == (a == 3)
}
