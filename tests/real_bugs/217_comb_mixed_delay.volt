//~ E5010
// #217: values of different cycles written to one wire in a comb block
// were never compared with each other, so the choice between a 1-cycle
// and a 2-cycle value compiled with no error under @strict_timing, whose
// promise is that this mix is rejected (ADR-0037). The same choice written
// as `let w = if x[0] { a } else { b }` got E5010. A comb wire is the join
// of what drives it (type-inference.md §12): the comb form gets E5010 too.
@strict_timing
module M {
    in  clk : clock
    in  x   : u32
    out y   : u32
    reg a : Delayed<u32, 1> = 0
    reg b : Delayed<u32, 2> = 0
    on clk {
        a <= x
        b <= a
    }
    wire w : u32
    comb { if x[0] { w = a } else { w = b } }
    y = w + a
}
