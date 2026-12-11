//~ E2027
// #643: the body of a `for` inside `comb` or `on` was checked once for each
// combination of the values of its nested loops, up to 65 535 combinations
// (ADR-0172); an inner loop past that count was checked once without the
// value of its variable, while the emitter still unrolled every
// combination. Here 4096 × 16 = 65 536: `x >> (j - 1)` is a shift by -1 at
// j = 0 (E2024 at module level and in a nest within the limit), and 0.1.16
// wrote `a = x >> (-1);`, which SystemVerilog reads as a shift by
// 2^32 - 1, with no diagnostic. A nest past 65 535 combinations is
// rejected with E2027 (ADR-0174, const-eval.md §8), as a module-level
// `for` past the unrolling budget is.

module NestOverBudget {
    in  x : u32
    out a : u32

    comb {
        for i in 0..4096 {
            for j in 0..16 { a = x >> (j - 1) }
        }
    }
}
