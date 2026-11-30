//~ E2021
// #209 (ADR-0151): a wire is a run-time value.
module M {
    in  clk : clock
    in  b   : u8
    out y   : u8

    wire w : u8
    w = b ^ 3
    reg r : u8 = w
//~^ ERROR not a compile-time constant
    on clk { r <= r + 1 }
    y = r
}
