// #643 (ADR-0174): 3 × 5 × 17 × 257 = 65 535 combinations is the limit
// itself: the body is checked for each combination and the nest compiles.

module NestAtBudget {
    in  r : [u8; 257]
    out a : u8

    comb {
        for i in 0..3 {
            for j in 0..5 {
                for k in 0..17 {
                    for l in 0..257 { a = r[l] }
                }
            }
        }
    }
}
