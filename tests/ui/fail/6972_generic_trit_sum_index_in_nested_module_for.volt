//~ E2003
// #697 (ADR-0176): in a nested module-level `for`, `S + 1` (S : Trit) is
// the Trit sum i3 (type-inference.md sec. 3.3), and a signed value is not
// an index (ADR-0147). The loop expansion folded `1 + 1` to the integer
// literal 2 and `u[S + 1]` read bit 2.

module Pick<const N : u32, const S : Trit> {
    in  u  : u8
    out bs : [bool; 1]

    for a in 0..N {
        for b in 0..N {
            bs[a + b] = u[S + 1]
            //~^ ERROR an index must be unsigned, found 'i3'
        }
    }
}

module Top {
    in  u : u8
    out b : bool

    let p = Pick<1, 1> { u: u }
    b = p.bs[0]
}
