//~ E2003
// #480 (ADR-0149): a shift amount must be unsigned. SystemVerilog reads a
// shift amount as an unsigned number, so a signed amount with a negative
// value shifted by a large amount without a diagnostic: for i : i3 = -1,
// x >> i was x >> 7. Convert the amount explicitly to an unsigned number
// of the same width: x >> (i as u3).

module SignedShiftRegister {
    in  clk : clock
    in  j   : i3
    in  x   : u8
    out y   : u8

    reg r : i3 = 0
    on clk {
        r <= j
    }
    y = x << r
    //~^ ERROR a shift amount must be unsigned, found 'i3'
}
