//~ E2025
// #780: a type name of the family uN / iN wider than the limit (65535).
module M {
    in  a : u65536
    //~^ ERROR invalid width: 65536
    out z : u8
    z = a as i99999999 as u8
    //~^ ERROR invalid width: 99999999
}
