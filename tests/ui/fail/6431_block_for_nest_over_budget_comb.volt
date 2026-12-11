//~ E2027
// #643 (ADR-0174): the body of a `for` inside `comb` is checked once for
// each combination of the values of its nested loops, up to 65 535
// combinations. 4096 × 16 = 65 536 is one past the limit: E2027 on the
// loop that takes the nest past it, once. 0.1.16 checked the inner loop
// once without the value of `j`, so `x >> (j - 1)` (-1 at j = 0, E2024)
// got no diagnostic and was written to SystemVerilog. Split the outer loop
// in two (`0..2048` and `2048..4096`, the same body) to keep each nest
// within the limit.

module NestOverBudgetComb {
    in  x : u32
    out a : u32

    comb {
        for i in 0..4096 {
            for j in 0..16 { a = x >> (j - 1) }
            //~^ ERROR the nested loops 'for i', 'for j' unroll 65536 combinations, the limit is 65535
        }
    }
}
