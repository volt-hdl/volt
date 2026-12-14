//~ E2010
// #485 (ADR-0176): -(2^127 + 1) is a compile-time constant that does not
// fit in the parameter K : i8 (sv-mapping.md sec. 9: the value must fit
// the parameter's type, E2010). A negative literal whose magnitude is above
// 2^127 got E2008, "must be a compile-time constant".

module Hold<const K : i8> {
    in  x : u8
    out y : u8

    y = x
}

module Top {
    in  x : u8
    out y : u8

    let h = Hold<-170141183460469231731687303715884105729> { x: x }
    //~^ ERROR generic argument -170141183460469231731687303715884105729 does not fit in the parameter K : i8 of Hold (minimum -128)
    y = h.y
}
