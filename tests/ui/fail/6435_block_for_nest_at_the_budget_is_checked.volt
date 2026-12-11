//~ E2006
// #643 (ADR-0174): 3 × 5 × 17 × 257 = 65 535 combinations is the limit
// itself, so the body is checked for each of them: `r[l - 1]` is `r[-1]`
// at l = 0. E2006, reported once.

module NestAtBudget {
    in  r : [u8; 257]
    out a : u8

    comb {
        for i in 0..3 {
            for j in 0..5 {
                for k in 0..17 {
                    for l in 0..257 { a = r[l - 1] }
                    //~^ ERROR index -1 out of bounds (width 257)
                }
            }
        }
    }
}
