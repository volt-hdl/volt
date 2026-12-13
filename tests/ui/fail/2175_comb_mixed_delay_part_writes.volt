//~ E5010
// #217: a wire whose bits are written from values of different cycles,
// in a comb block, combines them like `(b & 0xFFFF0000) | (a & 0xFFFF)`
// does: the wire is the join of what drives it (ADR-0037,
// type-inference.md §12), and a 1-cycle and a 2-cycle value do not join.

@strict_timing
module CombMixedDelayParts {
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
    comb {
        w[15:0] = a[15:0]
        //~^ ERROR timing misalignment
        w[31:16] = b[31:16]
    }
    y = w
}
