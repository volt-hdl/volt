//~ E5010
// #217: the comb forms of a choice between stages, besides if/else: match
// arms, and a default write followed by an if without else. Each is the
// same hardware as a let over `match` or `if` and gets the same E5010
// (ADR-0037, type-inference.md §12).

@strict_timing
module CombMixedDelayForms {
    in  clk : clock
    in  x   : u32
    out y   : u32
    out z   : u32

    reg a : Delayed<u32, 1> = 0
    reg b : Delayed<u32, 2> = 0
    on clk {
        a <= x
        b <= a
    }

    wire m : u32
    comb {
        match x[1:0] {
            0 => { m = a }
            //~^ ERROR timing misalignment
            _ => { m = b }
        }
    }
    y = m

    wire d : u32
    comb {
        d = a
        //~^ ERROR timing misalignment
        if x[2] { d = b }
    }
    z = d
}
