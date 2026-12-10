//~ E2024
//~ E2006
// #631 (ADR-0172): in nested `for` loops of a block the body is checked for
// each pair (i, j). `i - j - 1` is -1 at (0, 0) and (1, 1) and -2 at (0, 1):
// two E2024s, one per value, as in a module-level `for` (ADR-0149 Decision
// 6). `z[i + j + 6]` is `z[8]` at (1, 1), past the 8 elements: E2006.
// 0.1.15 wrote `x >> (-1)`, `x >> (-2)` and `z[64 +: 8]`.

module NestedLoops {
    in  x : u8
    in  z : [u8; 8]
    out a : u8
    out b : u8

    comb {
        for i in 0..2 {
            for j in 0..2 {
                a = x >> (i - j - 1)
                //~^ ERROR invalid shift amount: -1
                //~| ERROR invalid shift amount: -2
                b = z[i + j + 6]
                //~^ ERROR index 8 out of bounds (width 8)
            }
        }
    }
}
