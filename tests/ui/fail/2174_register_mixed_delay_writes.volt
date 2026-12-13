//~ E5010
// #217: a register written in an on block from a 1-cycle value in one
// branch and a 2-cycle value in the other holds values of different
// cycles, the same as `r <= if x[0] { a } else { b }` (ADR-0037: a
// register is its source's delay + 1). A hold write `r <= r` stays out of
// the comparison (the stall pattern, type-inference.md §12).

@strict_timing
module RegisterMixedDelay {
    in  clk : clock
    in  x   : u32
    out y   : u32
    out z   : u32

    reg a : Delayed<u32, 1> = 0
    reg b : Delayed<u32, 2> = 0
    reg r : u32 = 0
    reg h : u32 = 0
    on clk {
        a <= x
        b <= a
        if x[0] { r <= a } else { r <= b }
        //~^ ERROR timing misalignment
        if x[1] { h <= b } else if x[2] { h <= a } else { h <= h }
        //~^ ERROR timing misalignment
    }
    y = r
    z = h
}
