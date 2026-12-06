// #422: every check sees the value that `as` cuts. `9 as u3` keeps its
// low three bits, 1, so shifting a u8 by it is no "always 0" W2013 (only
// the W2010 of the cut). `K as u8` with K = -1 is 255: the amount shifts
// every bit of `z` out, so W2013 is right there; the type checker no
// longer reads it as -1. `x[K as u3]` (the code of E2003's help) is index
// 7, not -1, so no E2006; its SystemVerilog selects bit 7 of `x`, not bits
// of the literal K folds to (#595).
const K : i8 = -1

module ConstCastCutValue {
    in  x : u8
    out y : u8
    out z : u8
    out b : bool

    y = x << (9 as u3)
    z = x >> (K as u8)
    b = x[K as u3]
}
