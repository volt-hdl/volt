//~ E2021
// #209 (ADR-0151): a let is a run-time value, not a compile-time constant.
module M {
    in  clk : clock
    in  a   : u8
    out y   : u8

    let l = a + 1
    reg r : u8 = l
//~^ ERROR not a compile-time constant
    on clk { r <= r + 1 }
    y = r
}
