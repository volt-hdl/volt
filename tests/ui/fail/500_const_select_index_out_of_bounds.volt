//~ E2006
//~ W2010
// #500 (ADR-0167 Decision 6): an index or a part-select start written as
// a bit, range or part select of a constant is evaluated for the bounds
// check, as the same index written as a literal is: out of bounds it is
// E2006 with the same text. On 0.1.13 every form below compiled without a
// diagnostic and read 0 in `volt test` (the array, `c[K[2:0] +: 4]` and
// the two assignments stopped Verilator instead).
//
// K = 0xA5 = 1010_0101 (bit 7 first). The value of each index, by hand:
// K[2:0] = 101 = 5; K[7:4] = 1010 = 10; K[7:4][3:1] = 101 = 5;
// (K[2:0] as u3) + 1 = 6; K[7:3] = 10100 = 20, as u3 keeps 100 = 4 (the
// W2010 of the cut); ~K[6:4] = ~010 = 101 = 5; K[0 +: 3] = K[2 -: 3] =
// K[2:0] = 5; K[1] = 0; (K as u8)[2:0] = ARR[0][2:0] = 5 (the base is a
// cast of a constant or an element of a constant array).
// A part select reports the end that is out of bounds: c[10 +: 2] is
// bits 10..11, c[10 -: 2] bits 9..10, c[5 +: 4] bits 5..8.
const K : u8 = 0xA5
const J : u8 = K
const S : i8 = -91
const ARR : [u8; 2] = [0xA5, 0x5A]

module ConstSelectIndexOutOfBounds {
    in  b : u4
    in  c : u8
    in  a : [u8; 4]
    out o_range  : bool
    out o_up     : u2
    out o_down   : u2
    out o_nested : bool
    out o_chain  : bool
    out o_arith  : bool
    out o_cut    : bool
    out o_array  : u8
    out o_wide   : u4
    out o_not    : bool
    out o_part   : bool
    out o_partdn : bool
    out o_bit    : bool
    out o_signed : bool
    out o_cast   : bool
    out o_elem   : bool
    out o_lvalue : u4
    out o_lvpart : u8

    o_range  = b[K[2:0]]
    //~^ ERROR index 5 out of bounds (width 4)
    o_up     = c[K[7:4] +: 2] as u2
    //~^ ERROR index 11 out of bounds (width 8)
    o_down   = c[K[7:4] -: 2] as u2
    //~^ ERROR index 10 out of bounds (width 8)
    o_nested = b[K[7:4][3:1]]
    //~^ ERROR index 5 out of bounds (width 4)
    o_chain  = b[J[2:0]]
    //~^ ERROR index 5 out of bounds (width 4)
    o_arith  = b[(K[2:0] as u3) + 1]
    //~^ ERROR index 6 out of bounds (width 4)
    o_cut    = b[K[7:3] as u5 as u3]
    //~^ ERROR index 4 out of bounds (width 4)
    o_array  = a[K[2:0]]
    //~^ ERROR index 5 out of bounds (width 4)
    o_wide   = c[K[2:0] +: 4] as u4
    //~^ ERROR index 8 out of bounds (width 8)
    o_not    = b[~K[6:4]]
    //~^ ERROR index 5 out of bounds (width 4)
    o_part   = b[K[0 +: 3]]
    //~^ ERROR index 5 out of bounds (width 4)
    o_partdn = b[K[2 -: 3]]
    //~^ ERROR index 5 out of bounds (width 4)
    o_bit    = b[if K[1] { 1 as u3 } else { 5 as u3 }]
    //~^ ERROR index 5 out of bounds (width 4)
    o_signed = b[S[2:0]]
    //~^ ERROR index 5 out of bounds (width 4)
    o_cast   = b[(K as u8)[2:0]]
    //~^ ERROR index 5 out of bounds (width 4)
    o_elem   = b[ARR[0][2:0]]
    //~^ ERROR index 5 out of bounds (width 4)
    comb {
        o_lvalue = 0
        o_lvalue[K[2:0]] = true
        //~^ ERROR index 5 out of bounds (width 4)
        o_lvpart = 0
        o_lvpart[K[7:4] +: 2] = 3 as bits<2>
        //~^ ERROR index 11 out of bounds (width 8)
    }
}
