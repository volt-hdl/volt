//~ E2003
// #480 (ADR-0149): a shift amount must be unsigned. SystemVerilog reads a
// shift amount as an unsigned number, so a signed amount with a negative
// value shifted by a large amount without a diagnostic: for i : i3 = -1,
// x >> i was x >> 7. Convert the amount explicitly to an unsigned number
// of the same width: x >> (i as u3).

const K : i8 = 3
const C : u8 = 1 << K
//~^ ERROR a shift amount must be unsigned, found 'i8'

module SignedShiftConstDecl {
    out y : u8

    y = C
}
