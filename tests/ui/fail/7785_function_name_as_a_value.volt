//~ E2003
// #778: a function has a value where it is called.
fn twice(x : u8) -> u8 {
    x << 1
}

fn inside(x : u8) -> u8 {
    x ^ twice
    //~^ ERROR 'twice' is a function, not a value
}

module M {
    in  a : u8
    out y : u8
    out z : u8
    y = inside(a)
    z = twice
    //~^ ERROR 'twice' is a function, not a value
}
