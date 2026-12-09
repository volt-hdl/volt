//~ E2006
// #631 (ADR-0172): the body of a `for` in an `on` block is checked once for
// each value of the loop variable. At i = 0, `r[i - 1]` is `r[-1]`: E2006,
// as in a module-level `for` (ADR-0147, ADR-0149 Decision 6). 0.1.15
// checked the body once with a loop variable that had no value and wrote
// `r[0] <= r[-1];`, which overrides `r[0] <= d`: `d` was never stored.
// Start the loop at 1 (`for i in 1..4`) for the shift register.

module ShiftRegisterMinusOne {
    in  clk : clock
    in  d   : bool
    out q   : bool

    reg r : bits<4> = 0 as bits<4>

    on clk {
        r[0] <= d
        for i in 0..4 { r[i] <= r[i - 1] }
        //~^ ERROR index -1 out of bounds (width 4)
    }

    q = r[3]
}
