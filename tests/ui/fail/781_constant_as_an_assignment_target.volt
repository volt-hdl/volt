//~ E2003
// #781: a constant has the value of its declaration; no assignment drives it.
const K : u8 = 3

module M {
    in  a : u8
    in  b : bool
    out z : u8
    z = a
    K = a
    //~^ ERROR 'K' is a constant, not a signal
    comb {
        K[0] = b
        //~^ ERROR 'K' is a constant, not a signal
    }
}
