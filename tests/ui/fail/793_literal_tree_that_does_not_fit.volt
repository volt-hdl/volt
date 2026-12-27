//~ E2010
//~ E2011
// #793: a tree of unsuffixed literals has one exact value, whatever its
// operators; where the bits that do not fit are read, it is an error.
module M {
    in  a : u8
    in  b : u8
    in  s : i8
    in  c : bool
    in  t : Trit
    out q : [u8; 9]
    out e : [bool; 5]
    out i : i8
    out p : Trit
    out w : [u16; 4]
    out j : i16
    q[0] = 300 | 1
    //~^ ERROR literal expression evaluates to 301
    q[1] = if c { 256 ^ 1 } else { a }
    //~^ ERROR literal expression evaluates to 257
    q[2] = ~300
    //~^ ERROR literal expression evaluates to
    q[3] = ~0 + 1
    //~^ ERROR literal expression evaluates to 256
    q[4] = (a | (300 | 1)) >> 1
    //~^ ERROR literal expression evaluates to 301
    q[5] = b >> (a | (300 | 1))
    //~^ ERROR literal expression evaluates to 301
    q[6] = (a | (300 | 1)) / 3
    //~^ ERROR literal expression evaluates to 301
    q[7] = -(~1)
    //~^ ERROR literal expression evaluates to -254
    q[8] = ~(1 - 2)
    //~^ ERROR literal expression evaluates to 256
    e[0] = a == (300 | 1)
    //~^ ERROR literal expression evaluates to 301
    e[1] = (a + (300 | 1)) < b + b
    //~^ ERROR literal expression evaluates to 301
    e[2] = a * b == (1 | 2) - 5
    //~^ ERROR literal expression evaluates to -2
    e[3] = (a ^ (300 | 1)) == b
    //~^ ERROR literal expression evaluates to 301
    e[4] = s < ~200
    //~^ ERROR literal expression evaluates to -201
    i = 200 | 1
    //~^ ERROR literal expression evaluates to 201
    w[0] = a | ~300
    //~^ ERROR literal expression evaluates to -45
    w[1] = (a + b) | ~600
    //~^ ERROR literal expression evaluates to -89
    w[2] = a | ~(if c { 300 } else { 1 })
    //~^ ERROR literal expression evaluates to -45
    w[3] = a | -(~300)
    //~^ ERROR literal expression evaluates to -45
    j = s | ~200
    //~^ ERROR literal expression evaluates to -201
    p = t * (1 | 2)
    //~^ ERROR literal expression evaluates to 3
}
