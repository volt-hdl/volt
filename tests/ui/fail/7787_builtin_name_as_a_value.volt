//~ E2003
// #778: the built-in functions of the prelude (name-resolution.md 7) are
// functions like the ones a design declares.
module M {
    in  a : u8
    out y : u8
    out z : u8
    y = clog2
    //~^ ERROR 'clog2' is a built-in function, not a value
    z = a + zext
    //~^ ERROR 'zext' is a built-in function, not a value
}
