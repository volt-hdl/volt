//~ E1003
// #720: a function and a generic module with one name. Modules, functions,
// constants and types share the item scope (name-resolution.md 2, 6), so
// the second definition is E1003, as it is next to a module without
// parameters. 0.1.21 accepted this file with no diagnostic: `M<8>` became
// `M_8`, the template left the item list, and the name `M` kept the
// function.

module M<const A : u32> {
    in  x : u8
    out y : u8
    y = x & A
}

fn M(x : u8) -> u8 {
//~^ ERROR 'M' is already defined in this scope
    x ^ 1
}

module Top {
    in  x : u8
    out a : u8
    let p = M<8> { x: x }
    a = p.y
}
