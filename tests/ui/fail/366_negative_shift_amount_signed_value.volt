//~ E2024
// #488 (ADR-0149 Karar 6): a shift amount whose value is known at compile
// time and negative is E2024. SystemVerilog reads a shift amount as an
// unsigned number, so x >> -1 shifted by 2^32 - 1 without a diagnostic and
// gave 0. Write a non-negative amount, or the other shift operator for the
// other direction (x << 1 for x >> -1).
// The value shifted being signed does not change the rule: s >> -1 gave -1.

module NegativeShiftSigned {
    in  s : i8
    out y : i8

    y = s >> -1
    //~^ ERROR invalid shift amount: -1
}
