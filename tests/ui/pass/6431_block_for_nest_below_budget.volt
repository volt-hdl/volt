// #643 (ADR-0174): 255 × 256 = 65 280 combinations is within the limit of
// 65 535: the body is checked for each combination and the nest compiles.
// Each element of `r` is read with a constant index from 0 to 255.

module NestBelowBudget {
    in  r : [u8; 256]
    out a : u8

    comb {
        for i in 0..255 {
            for j in 0..256 { a = r[j] }
        }
    }
}
