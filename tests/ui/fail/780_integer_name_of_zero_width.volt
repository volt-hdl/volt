//~ E2025
// #780: a type name of the family uN / iN whose width is 0.
const L : u0 = 2
//~^ ERROR invalid width: 0

struct S {
    f : i0
    //~^ ERROR invalid width: 0
}

module M {
    in  a : u8
    out z : u8
    comb {
        z = 0
        for i in 0..L {
            z[i] = a[i]
        }
    }
}
