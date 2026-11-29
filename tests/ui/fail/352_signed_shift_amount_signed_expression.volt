//~ E2003
// #480 (ADR-0149): a shift amount must be unsigned. SystemVerilog reads a
// shift amount as an unsigned number, so a signed amount with a negative
// value shifted by a large amount without a diagnostic: for i : i3 = -1,
// x >> i was x >> 7. Convert the amount explicitly to an unsigned number
// of the same width: x >> (i as u3).

module SignedShiftExpression {
    in  a : i8
    in  b : i8
    in  x : u8
    out y : u8

    y = x >> (a + b)
    //~^ ERROR a shift amount must be unsigned, found 'i9'
}
