//~ E2006
//~ E2024
// #631 (ADR-0172): a loop whose start is negative, `(0 - 2)..1`, is
// accepted (const-eval.md §8: the bounds are compile-time integers) and the
// checks apply to each value: i = -2 and i = -1 index `a[-2]` and `a[-1]`
// (E2006); at i = -2 the amount `i + 1` is -1 (E2024). 0.1.15 wrote
// `a[8 * (-2) +: 8] = x >> (-1);`.

module NegativeBound {
    in  x : u8
    out a : [u8; 3]

    comb {
        for i in (0 - 2)..1 { a[i] = x >> (i + 1) }
        //~^ ERROR index -2 out of bounds (width 3)
        //~| ERROR invalid shift amount: -1
        //~| ERROR index -1 out of bounds (width 3)
    }
}
