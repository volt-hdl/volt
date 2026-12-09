//~ E2006
// #631 (ADR-0172): the index of an assignment target is checked in each
// iteration. At i = 3, `m[i + 1]` is `m[4]` of a 4-element register array:
// E2006 (ADR-0147). 0.1.15 wrote `m[4] <= m[3];`, a write to no element.

module ArrayRegisterWrite {
    in  clk : clock
    in  d   : u8
    out q   : u8

    reg m : [u8; 4] = [0; 4]

    on clk {
        m[0] <= d
        for i in 0..4 { m[i + 1] <= m[i] }
        //~^ ERROR index 4 out of bounds (width 4)
    }

    q = m[3]
}
