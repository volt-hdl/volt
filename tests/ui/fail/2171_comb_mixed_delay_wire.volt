//~ E5010
// #217: a comb block that writes a 1-cycle value and a 2-cycle value to
// one wire in two branches combines values of different cycles, the same
// choice as `let w = if x[0] { a } else { b }` (ADR-0037: a combinational
// value is the join of what drives it; type-inference.md §12). The comb
// form gets the same E5010, at the same places: the value of the earlier
// write and the value that does not match it.

@strict_timing
module CombMixedDelayWire {
    in  clk : clock
    in  x   : u32
    out y   : u32

    reg a : Delayed<u32, 1> = 0
    reg b : Delayed<u32, 2> = 0
    on clk {
        a <= x
        b <= a
    }

    wire w : u32
    comb { if x[0] { w = a } else { w = b } }
    //~^ ERROR timing misalignment
    y = w + a
}
