//~ E2021
// #209 (ADR-0151, Limits): a bit or range selection of a constant is not
// evaluated at compile time yet, so as a reset value it is E2021 like a
// signal. The help says to write the value directly (here = 0x5).
const K : u8 = 0xA5

module M {
    in  clk : clock
    out y   : u4

    reg r : u4 = K[3:0] as u4
//~^ ERROR not a compile-time constant
    on clk { r <= r + 1 }
    y = r
}
