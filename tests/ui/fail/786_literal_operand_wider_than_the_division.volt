//~ E2010
//~ W2015
// #786: `/` and `%` read every bit of their operands, so an unsuffixed
// literal operand must fit the width at which the operation is done.
const K : u8 = 200

module M {
    in  a : u8
    in  b : u8
    in  c : u8
    in  x : i8
    in  z : i8
    in  s : bool
    out q : [u8; 8]
    out i : i8
    out l : u3
    out w : u16
    q[0] = (a + b) / 256
    //~^ ERROR literal 256 does not fit in the 8 bits
    q[1] = a * b % 1000
    //~^ ERROR literal 1000 does not fit in the 8 bits
    q[2] = 300 / (a + b)
    //~^ ERROR literal 300 does not fit in the 8 bits
    q[3] = (a + b) / (if s { 256 } else { 2 })
    //~^ ERROR literal 256 does not fit in the 8 bits
    q[4] = (a + b) / (256 | 1)
    //~^ ERROR literal 257 does not fit in the 8 bits
    q[5] = (K + 1) / 456
    //~^ ERROR literal 456 does not fit in the 8 bits
    // At 9 bits 256 fits; at the 8 bits of `& c` it does not.
    q[6] = ((a + b) / 256) as u8
    q[7] = (((a + b) / 256) & c) as u8
    //~^ ERROR literal 256 does not fit in the 8 bits
    i = (x + z) / 200
    //~^ ERROR literal 200 does not fit in the 8 bits
    l = ~1 / 10
    //~^ ERROR literal 10 does not fit in the 3 bits
    w = ((a + b) / 256) & c
    //~^ ERROR literal 256 does not fit in the 8 bits
}
