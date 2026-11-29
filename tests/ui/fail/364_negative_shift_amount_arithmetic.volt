//~ E2024
// #488 (ADR-0149 Karar 6): a shift amount whose value is known at compile
// time and negative is E2024. SystemVerilog reads a shift amount as an
// unsigned number, so x >> -1 shifted by 2^32 - 1 without a diagnostic and
// gave 0. Write a non-negative amount, or the other shift operator for the
// other direction (x << 1 for x >> -1).
// A constant expression of literals is folded: 2 - 3 is -1.

module NegativeShiftArith {
    in  x : u8
    out y : u8

    y = x >> (2 - 3)
    //~^ ERROR invalid shift amount: -1
}
