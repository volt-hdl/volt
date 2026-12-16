//~ E1003
// #251: two generic modules with one name. The second definition is E1003,
// as for two modules without parameters; the name is not expanded. 0.1.20
// expanded the second template and reported just that `M` is never instantiated.

module M<const A : u32> {
    in  x : u8
    out y : u8
    y = x ^ A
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
