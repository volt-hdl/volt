//~ E2027
// #152: the fit check of literal arithmetic with `comb` loop variables
// (added for #144) evaluated every combination of the loop variables but
// gave up silently above 65 536 combinations; the emitter still unrolled
// every combination and wrote the folded value cut to the context width.
// Here 41^3 = 68 921 combinations: the last value 40 * 40 * 40 = 64 000
// was written as 64 000 mod 32 768 = 31 232 without a diagnostic.
// type-inference.md §4 and const-eval.md §1, §8 (a loop variable is a
// constant; the exact value must fit the expected type): 64 000 does not
// fit u15 (0..=32767), E2010. Found and fixed on the branch of PR #151
// before it was merged. Since #643 (ADR-0174, const-eval.md §8) a nest of
// loops inside `comb` or `on` past 65 535 combinations is rejected with
// E2027, as a module-level `for` past the unrolling budget is: this nest
// no longer reaches SystemVerilog at all. A nest within the limit is still
// checked in every combination (40³ = 64 000 gets the E2010 of 39³ =
// 59 319, `literal_fold.rs`).
module Cap {
    out y : u15
    comb {
        for i in 0..41 {
            for j in 0..41 {
                for k in 0..41 {
                    y = i * j * k
                }
            }
        }
    }
}
