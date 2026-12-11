//~ E2027
// #643 (ADR-0174): the limit counts every loop of the nest. 16 × 16 = 256
// combinations reach the third loop, and 256 × 256 = 65 536 is past the
// limit: E2027 on `for k`. 0.1.16 checked `k` without its value, so
// `x >> (i - j - k)` got no E2024.

module ThreeLoopNest {
    in  x : u32
    out y : u32

    comb {
        for i in 0..16 {
            for j in 0..16 {
                for k in 0..256 {
                //~^ ERROR the nested loops 'for i', 'for j', 'for k' unroll 65536 combinations, the limit is 65535
                    y = x >> (i - j - k)
                }
            }
        }
    }
}
