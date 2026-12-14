//~ E2003
// #484 (ADR-0176): a generic `const S : W` whose type is an alias of Trit
// (`type W = Trit`) is a Trit, as `const S : Trit` is (ADR-0148), and a
// Trit is not an index (ADR-0146). The alias form was typed as an integer
// literal and `x[S]` read bit 1 without a diagnostic.

type W = Trit

module Pick<const S : W> {
    in  x : u8
    out y : bool

    y = x[S]
    //~^ ERROR an index must not be a Trit, found 'Trit'
}

module Top {
    in  x : u8
    out y : bool

    let p = Pick<1> { x: x }
    y = p.y
}
