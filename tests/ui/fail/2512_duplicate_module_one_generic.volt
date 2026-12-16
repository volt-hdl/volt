//~ E1003
// #251: a module without parameters and a generic module with one name. The
// second definition is E1003 whichever of the two is generic. 0.1.20
// accepted this file with no diagnostic: `M<8>` became `M_8` and the name
// `M` kept the other body.

module M {
    in  x : u8
    out y : u8
    y = x ^ 1
}

module M<const A : u32> {
//~^ ERROR 'M' is already defined in this scope
    in  x : u8
    out y : u8
    y = x & A
}

module Top {
    in  x : u8
    out a : u8
    let p = M<8> { x: x }
    a = p.y
}
