// #626: a generic `const S : Trit` with literals (`S + (-1)`, `S + 1 + 1`)
// is Trit arithmetic, i3 like the same sum with a Trit signal
// (type-inference.md sec. 3.3, ADR-0148), not an unsized literal: the
// bitwise operation beside it is done at i3, the width of its operands.

module Weigh<const S : Trit> {
    in  p : i3
    in  t : Trit
    out a : i4
    out b : i4
    out c : i4
    out d : bool
    out e : i3
    a = 0b11 - (S + (-1) | p + 0b1)
    b = (S + 1 + 1 + 1) | p
    c = ~(S + 1) | p
    d = S - 1 < p
    e = t * (S + 1)
}

module Top {
    in  p  : i3
    in  t  : Trit
    out a1 : i4
    out a0 : i4
    out an : i4
    out b1 : i4
    out c1 : i4
    out d1 : bool
    out e1 : i3

    let w1 = Weigh<1> { p: p, t: t }
    let w0 = Weigh<0> { p: p, t: t }
    let wn = Weigh<0 - 1> { p: p, t: t }
    a1 = w1.a
    a0 = w0.a
    an = wn.a
    b1 = w1.b
    c1 = w1.c
    d1 = w1.d
    e1 = w1.e
}
