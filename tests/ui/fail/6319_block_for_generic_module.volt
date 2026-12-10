//~ E2024
//~ E2006
// #631 (ADR-0172): a `for` in a block of a generic module is checked for
// each argument (ADR-0149 Decision 6) and each iteration. With G<1>,
// `i - N` is -1 at i = 0: E2024 for the shift and E2006 for `r[i - N]`.
// 0.1.15 wrote `a = x >> (-1);` and `r[0] <= r[-1];`.

module G<const N : u32> {
    in  clk : clock
    in  x   : u8
    in  d   : bool
    out a   : u8
    out q   : bool

    reg r : bits<4> = 0 as bits<4>

    comb {
        for i in 0..1 { a = x >> (i - N) }
        //~^ ERROR invalid shift amount: -1
    }

    on clk {
        r[0] <= d
        for i in 0..4 { r[i] <= r[i - N] }
        //~^ ERROR index -1 out of bounds (width 4)
    }

    q = r[3]
}

module GenericBlockFor {
    in  clk : clock
    in  x   : u8
    in  d   : bool
    out a   : u8
    out q   : bool

    let g = G<1> { clk, x, d }
    a = g.a
    q = g.q
}
