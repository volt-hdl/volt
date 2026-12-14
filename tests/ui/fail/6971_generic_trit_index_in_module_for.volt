//~ E2003
// #697 (ADR-0176): a generic `const S : Trit` is a Trit in the body of a
// module-level `for` too, and a Trit is not an index (ADR-0146). Inside the
// loop S was typed as an integer literal and `u[S]` read bit 1.

module Pick<const N : u32, const S : Trit> {
    in  u  : u8
    out bs : [bool; 1]

    for i in 0..N {
        bs[i] = u[S]
        //~^ ERROR an index must not be a Trit, found 'Trit'
    }
}

module Top {
    in  u : u8
    out b : bool

    let p = Pick<1, 1> { u: u }
    b = p.bs[0]
}
