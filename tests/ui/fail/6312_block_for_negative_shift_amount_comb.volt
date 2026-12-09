//~ E2024
// #631 (ADR-0172): in a `for` inside `comb`, `i - 2` is known at compile
// time in each iteration. At i = 0 the shift amount is -2: E2024 (ADR-0149
// Decision 6 names "an expression built from the variable of an unrolled
// `for` loop"). 0.1.15 wrote `a = x >> (-2);`, which SystemVerilog reads as
// a shift by 2^32 - 2: `a` was 0 for every input.

module NegativeShiftComb {
    in  x : u8
    out a : u8

    comb {
        for i in 0..1 { a = x >> (i - 2) }
        //~^ ERROR invalid shift amount: -2
    }
}
