//~ E2003
// #778: an extern module has no value either.
extern module Ext {
    in  d : u8
    out q : u8
}

module M {
    in  a : u8
    out y : u8
    out z : u8
    let u = Ext { d: a }
    y = u.q
    z = Ext
    //~^ ERROR 'Ext' is an extern module, not a value
}
