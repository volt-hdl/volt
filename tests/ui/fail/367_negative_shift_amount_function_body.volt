//~ E2024
// #488 (ADR-0149 Karar 6): a shift amount whose value is known at compile
// time and negative is E2024. SystemVerilog reads a shift amount as an
// unsigned number, so x >> -1 shifted by 2^32 - 1 without a diagnostic and
// gave 0. Write a non-negative amount, or the other shift operator for the
// other direction (x << 1 for x >> -1).

fn shr(x: u8) -> u8 {
    x >> -1
    //~^ ERROR invalid shift amount: -1
}

module NegativeShiftFn {
    in  x : u8
    out y : u8

    y = shr(x)
}
