//~ E2006
// #631 (ADR-0172): a read of an output array with an index built from the
// loop variable is checked in each iteration. At i = 0, `y[i - 1]` is
// `y[-1]`: E2006 (ADR-0147). 0.1.15 wrote `y[8 * (-1) +: 8]`.

module OutputArrayRead {
    in  x : u8
    out y : [u8; 4]

    comb {
        y[0] = x
        for i in 0..1 { y[i + 1] = y[i - 1] }
        //~^ ERROR index -1 out of bounds (width 4)
        y[2] = x
        y[3] = x
    }
}
