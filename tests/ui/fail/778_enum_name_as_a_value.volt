//~ E2003
// #778: the name of an enum is a type, not a value; a value is one of its
// variants (grammar-full.ebnf, `EnumVariant`; type-inference.md 3.2). Every
// value position reports it once, at the name.
enum E : bits<2> { A = 0, B = 1 }

module M {
    in  a : u8
    in  e : E
    out whole  : E
    out branch : u8
    out sum    : u8
    out same   : bool
    out dotted : u8
    out picked : u8
    whole = E
    //~^ ERROR 'E' is an enum, not a value
    branch = if a == 1 { E } else { 3 }
    //~^ ERROR 'E' is an enum, not a value
    sum = a + E
    //~^ ERROR 'E' is an enum, not a value
    same = e == E
    //~^ ERROR 'E' is an enum, not a value
    dotted = E.A
    //~^ ERROR 'E' is an enum, not a value
    picked = match a { 0 => E, _ => 1 }
    //~^ ERROR 'E' is an enum, not a value
}
