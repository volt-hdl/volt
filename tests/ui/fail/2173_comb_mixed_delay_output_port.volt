//~ E5010
// #217: an output port written in a comb block from a 1-cycle and a
// 2-cycle value, undeclared and declared. Undeclared, it is the same
// choice as `y = if x[0] { a } else { b }`. Declared `Delayed<u32, 2>`, the
// declaration is the module's promise at its boundary, not a retiming
// assertion: the mix among its drivers is still E5010 (ADR-0126,
// type-inference.md §12).

@strict_timing
module CombMixedDelayPorts {
    in  clk : clock
    in  x   : u32
    out y   : u32
    out z   : Delayed<u32, 2>

    reg a : Delayed<u32, 1> = 0
    reg b : Delayed<u32, 2> = 0
    on clk {
        a <= x
        b <= a
    }

    comb { if x[0] { y = a } else { y = b } }
    //~^ ERROR timing misalignment
    comb { if x[1] { z = b } else { z = a } }
    //~^ ERROR timing misalignment
}
