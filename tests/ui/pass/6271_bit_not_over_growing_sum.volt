// #627: `~` over a sum or product whose width grows, as an operand in a
// narrower context (`x & ~(v * w)`), while one operand of the sum is a
// narrowing cast: a part-select of an expression, a chain of casts, or the
// `let` of a fn that is expanded in a block. `~` has its operand's type
// (type-inference.md sec. 3.4) and the context takes its low bits. 0.1.20
// wrote `11'(22'(~(...)))`: the 22-bit cast put the 11-bit operand of `>>`
// and `%` into a wider context, and Verilator stopped with WIDTHEXPAND. The
// values were right; crates/volt-driver/tests/bit_not_context_width_tests.rs
// checks them and the lint.

fn keep(a : u21, s : u21) -> u21 {
    let t = a * s
    a & ~(a % 3 + (t as u21))                                 // W2010
}

fn plain(a : u21, s : u21) -> u21 {
    a & ~(a % 1 + s)
}

module BitNotOverGrowingSum {
    in  clk : clock
    in  c   : bool
    in  a   : u21
    in  s   : u21
    in  b   : bits<23>
    in  d   : bits<23>
    in  x   : u11
    in  y   : u11
    in  n   : u4
    in  p   : u12
    in  q   : i3
    in  m   : u12
    out f_comb : u21
    out f_loop : u21
    out f_one  : u21
    out mul    : u11
    out add    : u11
    out chain  : u12
    out left   : u11
    out flip   : u11
    out arm    : u11
    out pick   : u11
    out cmp    : bool
    out sum    : u11
    out shr    : u11
    out wide   : u16
    out nested : u11
    out sub    : u11

    reg r : [u21; 2] = [0; 2]

    comb {
        f_comb = keep(a, s)
        f_one  = plain(a, s)
    }
    on clk {
        for k in 0..2 { r[k] <= keep(a, s) }
    }
    f_loop = if c { r[0] } else { r[1] }

    mul    = x & ~((b | d)[16:6] as u11 * (y >> n))
    add    = x & ~((b | d)[16:6] as u11 + (y >> n))
    chain  = ~(p % 3 + q as i22 as u12) & m                   // W2010
    left   = ~(x % 3 + (b | d)[16:6] as u11) & x
    flip   = x ^ ~(x % 3 + (b | d)[16:6] as u11)
    arm    = if c { x & ~(x % 3 + (b | d)[16:6] as u11) } else { x }
    pick   = x & ~(if c { x % 3 + (b | d)[16:6] as u11 } else { y / 3 + x })
    cmp    = (x & ~(x % 3 + (b | d)[16:6] as u11)) == y
    sum    = x + (y & ~(x % 3 + (b | d)[16:6] as u11))
    shr    = (x & ~(x % 3 + (b | d)[16:6] as u11)) >> n
    wide   = x & ~(x % 3 + (b | d)[16:6] as u11)
    nested = x & ~((x & ~(x % 3 + (b | d)[16:6] as u11)) % 7 + y)
    sub    = x & ~((b | d)[16:6] as u11 - y % 5)
}
