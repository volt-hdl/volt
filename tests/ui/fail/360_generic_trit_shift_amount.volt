//~ E2003
// #480 (ADR-0149): a generic const S : Trit stays a Trit (ADR-0148), and a
// Trit is no number: as a shift amount it keeps its diagnostic, "shift
// amount must be numeric", not the one for a signed amount.

module TritShift<const S : Trit> {
    in  x : u8
    out y : u8

    y = x >> S
    //~^ ERROR shift amount must be numeric, found 'Trit'
}

module Top {
    in  x : u8
    out a : u8

    let t = TritShift<1> { x: x }
    a = t.y
}
