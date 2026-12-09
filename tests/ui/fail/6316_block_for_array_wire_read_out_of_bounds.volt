//~ E2006
// #631 (ADR-0172): reads of an array wire, an array input port and an array
// register with an index built from the loop variable are checked in each
// iteration. At i = 3, `i + 1` is 4, one past the last of 4 elements: E2006
// on each read (ADR-0147). 0.1.15 wrote `w[32 +: 8]`, `xs[32 +: 8]` and
// `mem[4]`, which read no element.

module ArrayReads {
    in  clk : clock
    in  d   : u8
    in  xs  : [u8; 4]
    out ys  : [u8; 4]
    out zs  : [u8; 4]
    out us  : [u8; 4]

    wire w : [u8; 4]
    w = xs

    reg mem : [u8; 4] = [0; 4]
    on clk { mem[0] <= d }

    comb {
        for i in 0..4 { ys[i] = w[i + 1] }
        //~^ ERROR index 4 out of bounds (width 4)
        for i in 0..4 { zs[i] = xs[i + 1] }
        //~^ ERROR index 4 out of bounds (width 4)
        for i in 0..4 { us[i] = mem[i + 1] }
        //~^ ERROR index 4 out of bounds (width 4)
    }
}
