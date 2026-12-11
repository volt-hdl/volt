//~ E2027
// #645 (ADR-0174): three nested loops of 4096 inside `comb`. 0.1.16 checked
// the literal arithmetic of `i - j - k` for each of the 4096³ = 2^36
// combinations and `volt check` did not finish within 120 s. 4096 × 4096 =
// 16 777 216 combinations reach `for j`, past the limit of 65 535: E2027,
// before the body is checked.

module H {
    in  x : u32
    out y : u32
    comb {
        for i in 0..4096 {
            for j in 0..4096 {
            //~^ ERROR the nested loops 'for i', 'for j' unroll 16777216 combinations, the limit is 65535
                for k in 0..4096 {
                    y = x >> (i - j - k)
                }
            }
        }
    }
}
