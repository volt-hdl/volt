//~ E2021
// #631 (ADR-0172, maintainer decision 2026-12-09): a type in the body of a
// `for` inside `comb` or `on` has one width for every iteration, so its
// width cannot read the loop variable. 0.1.15 compiled
// `let t : uint<i + 1> = i` without a diagnostic and wrote one 1-bit
// local `t`: at i = 2, `t = 3'd2` stored 0 and `ys[2]` was `x`, not
// `x + 2`. Write the loop at module level, where each iteration declares
// its own `t`.

module TypeWidthReadsLoopVariable {
    in  x  : u8
    out ys : [u8; 3]

    comb {
        for i in 0..3 {
            let t : uint<i + 1> = i
            //~^ ERROR expected a constant expression
            ys[i] = x + (t as u8)
        }
    }
}
