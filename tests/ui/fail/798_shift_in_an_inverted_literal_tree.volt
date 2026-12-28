//~ E2005
// #798: `~` in a tree of unsuffixed literals gives the tree a value at the
// width of the other operand (ADR-0197 decision 4), but a shift of an
// unsuffixed literal has no width of its own: the definition of the tree
// does not make it legal (decision 1).
module M {
    in  a : u8
    in  b : u8
    out y : [u16; 3]
    out z : u16
    y[0] = a | ~(1 << 8)
    //~^ ERROR cannot determine the width of the literal '1'
    y[1] = a | (~0 << 9)
    //~^ ERROR cannot determine the width of the literal '0'
    y[2] = (a + b) | (~1 >> 3)
    //~^ ERROR cannot determine the width of the literal '1'
    comb {
        z = 0
        for i in 0..2 {
            z = a | ~(1 << i)
            //~^ ERROR cannot determine the width of the literal '1'
        }
    }
}
