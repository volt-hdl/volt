//~ E2021
// #209 (ADR-0151): an output of an instance is a run-time value.
module Src {
    in  clk : clock
    in  d   : u8
    out q   : u8
    reg s : u8 = 0
    on clk { s <= d }
    q = s
}

module M {
    in  clk : clock
    in  a   : u8
    out y   : u8

    let src = Src { clk: clk, d: a }
    reg r : u8 = src.q
//~^ ERROR not a compile-time constant
    on clk { r <= r + 1 }
    y = r
}
