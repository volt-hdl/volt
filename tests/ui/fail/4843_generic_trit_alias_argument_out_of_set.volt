//~ E2011
// #484 (ADR-0176): the argument of a generic parameter whose type is an
// alias of Trit must be -1, 0 or +1 (ADR-0003), as for `const S : Trit`
// (ADR-0148). The alias form took 2 as an integer and `S * x` was 2 * x.

type W = Trit

module Scale<const S : W> {
    in  x : i8
    out y : i8

    y = S * x
    //~^ ERROR Trit literal must be {-1, 0, +1}
}

module Top {
    in  x : i8
    out y : i8

    let s = Scale<2> { x: x }
    y = s.y
}
