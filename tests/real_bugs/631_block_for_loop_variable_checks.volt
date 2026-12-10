//~ E2006
//~ E2024
// #631: in a `for` inside `comb` or `on`, an expression built from the loop
// variable skipped the constant checks. The type checker checked the loop
// body once with a loop variable that had no value, so `r[i - 1]` (r[-1]
// at i = 0, E2006, ADR-0147) and `x >> (i - 2)` (-2 at i = 0, E2024,
// ADR-0149 Decision 6) compiled without a diagnostic. The emitter wrote
// `r[0] <= r[-1];` after `r[0] <= d;`, so `d` was never stored and `q`
// stayed 0, and `a = x >> (-2);`, which SystemVerilog reads as a shift by
// 2^32 - 2: `a` was 0 for every input. The same lines in a module-level
// `for` got both diagnostics. Fixed by checking the body once for each
// value of the loop variable (ADR-0172).

module Sr {
    in  clk : clock
    in  d   : bool
    out q   : bool

    reg r : bits<4> = 0 as bits<4>

    on clk {
        r[0] <= d
        for i in 0..4 { r[i] <= r[i - 1] }
    }

    q = r[3]
}

module Ks {
    in  x : u8
    out a : u8

    comb {
        for i in 0..1 { a = x >> (i - 2) }
    }
}
