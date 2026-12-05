// #422: every check sees the value that `as` cuts. `9 as u3` keeps its
// low three bits, 1, so shifting a u8 by it is no "always 0" W2013 (only
// the W2010 of the cut). `K as u3` with K = -1 is 0b111 = 7, a valid
// index of a u8 (no E2006 "index -1"): this is the code that the help of
// E2003 gives for a signed index.
const K : i8 = -1

module ConstCastCutValue {
    in  x : u8
    out y : u8
    out b : bool

    y = x << (9 as u3)
    b = x[K as u3]
}
