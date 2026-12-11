//~ E2006
// #643 (ADR-0174): 255 × 256 = 65 280 combinations is within the limit, so
// the body is checked for each of them: `r[j - 1]` is `r[-1]` at j = 0, in
// each of the 255 values of `i`. E2006, reported once.

module NestBelowBudget {
    in  r : [u8; 256]
    out a : u8

    comb {
        for i in 0..255 {
            for j in 0..256 { a = r[j - 1] }
            //~^ ERROR index -1 out of bounds (width 256)
        }
    }
}
