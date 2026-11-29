//~ E2021
// #209 (ADR-0151): an expression of ports is a run-time value.
module M {
    in  clk : clock
    in  a   : u8
    in  b   : u8
    out y   : u8

    reg r : u8 = a + b
//~^ ERROR not a compile-time constant
    on clk { r <= r + 1 }
    y = r
}
