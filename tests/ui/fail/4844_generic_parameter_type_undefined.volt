//~ E1001
// ADR-0176 (#484): the declared type of a generic const parameter is
// resolved in the instantiated module too. An undefined type name there was
// reported for a generic module nothing instantiates, and accepted without
// a diagnostic once the module had an instance.

module Hold<const S : Missing> {
    //~^ ERROR undefined name: 'Missing'
    in  x : u8
    out y : u8

    y = x
}

module Top {
    in  x : u8
    out y : u8

    let h = Hold<1> { x: x }
    y = h.y
}
