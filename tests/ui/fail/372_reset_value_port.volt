//~ E2021
// #209 (ADR-0151): the reset value of every register is a compile-time
// constant. A port is a run-time value; it would be loaded while reset is
// asserted, outside the clock-domain and trust checks.
module M {
    in  clk : clock
    in  a   : u8
    out y   : u8

    reg r : u8 = a
//~^ ERROR not a compile-time constant
    on clk { r <= r + 1 }
    y = r
}
