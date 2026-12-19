//~ E1002
// An instance's outputs are read after its `let`: names are visible from
// their declaration onwards.

module Add {
    in  a : u8
    in  b : u8
    out y : u9
    y = a + b
}

module Top {
    in  x : u8
    out y : u9
    y = f.y
    //~^ ERROR 'f' is not yet defined at this point
    let f = Add { a: x, b: x }
}
