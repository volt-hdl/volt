//~ E2006
// #631 (ADR-0172): an indexed part select whose start is built from the
// loop variable is checked in each iteration. At i = 5, `x[i +: 4]` reads
// bits 5..8 of an 8-bit `x`: bit 8 does not exist (E2006, ADR-0035). 0.1.15
// wrote `a = x[5 +: 4];`.

module PartSelectOutOfBounds {
    in  x : u8
    out a : bits<4>

    comb {
        for i in 5..6 { a = x[i +: 4] }
        //~^ ERROR index 8 out of bounds (width 8)
    }
}
