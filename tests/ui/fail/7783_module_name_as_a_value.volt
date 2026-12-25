//~ E2003
// #778: a module has no value; an instance of it has output ports.
module Child {
    in  a : u8
    out b : u8
    b = a
}

module M {
    in  a : u8
    out y : u8
    out z : u8
    let u = Child { a: Child }
    //~^ ERROR 'Child' is a module, not a value
    y = u.b
    z = Child.b + a
    //~^ ERROR 'Child' is a module, not a value
}
