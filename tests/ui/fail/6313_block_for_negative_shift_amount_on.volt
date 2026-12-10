//~ E2024
// #631 (ADR-0172): the same rule in an `on` block. At i = 0 the amount
// `i - 1` is -1 (E2024); at i = 1 it is 0, which is valid.

module NegativeShiftOn {
    in  clk : clock
    in  x   : u8
    out a   : u8

    reg r : u8 = 0

    on clk {
        for i in 0..2 { r <= x << (i - 1) }
        //~^ ERROR invalid shift amount: -1
    }

    a = r
}
