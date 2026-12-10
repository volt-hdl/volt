//~ E2008
// #631 (ADR-0172, maintainer decision 2026-12-09): the body of a `for` in a
// block is written once for all iterations, and every expression in it has
// one type. `x[i : 0]` is 1 bit wide at i = 0 and 2 bits wide at i = 1, so
// it keeps the E2008 it had in 0.1.15. A range of constant width built from
// the loop variable, `x[i + 1 : i]`, is accepted (tests/ui/pass/6311).
// Without the rule, the block `let t` was one 1-bit local and `cs[1]` read
// `x[0]`.

module RangeWidthChanges {
    in  x  : bits<8>
    out cs : [bool; 2]

    comb {
        for i in 0..2 {
            let t = x[i : 0]
            //~^ ERROR range bounds must be compile-time constants
            cs[i] = t[0]
        }
    }
}
