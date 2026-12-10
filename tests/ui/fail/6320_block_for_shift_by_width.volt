//~ W2013
// #631 (ADR-0172): a shift amount built from the loop variable is compared
// with the width in each iteration. At i = 2, `i + 6` is 8: an 8-bit `x`
// shifted by 8 is 0 (W2013, ADR-0120), as in a module-level `for`. 0.1.15
// gave no warning and wrote `a = x >> (8);`.

module ShiftByWidth {
    in  x : u8
    out a : u8

    comb {
        for i in 2..3 { a = x >> (i + 6) }
        //~^ WARNING shift amount 8 exceeds the width of 8 bits
    }
}
