//~ E2003
// #778: the name a `type` item gives is a type.
type Byte = u8

module M {
    in  _a : u8
    out z : u8
    let k = Byte
    //~^ ERROR 'Byte' is a type, not a value
    z = k & Byte
    //~^ ERROR 'Byte' is a type, not a value
}
