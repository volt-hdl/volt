//~ E2003
// #778: the name of a struct is a type; a value is a struct literal.
struct P {
    lo : u8
    hi : u8
}

module M {
    in  a : u8
    out p : P
    out f : u8
    p = P
    //~^ ERROR 'P' is a struct, not a value
    f = P.lo + a
    //~^ ERROR 'P' is a struct, not a value
}
