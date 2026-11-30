//~ E2021
// #209 (ADR-0151): another register is a run-time value.
module M {
    in  clk : clock
    out y   : u8

    reg r0 : u8 = 0
    reg r : u8 = r0
//~^ ERROR not a compile-time constant
    on clk {
        r0 <= r0 + 1
        r <= r + 1
    }
    y = r ^ r0
}
