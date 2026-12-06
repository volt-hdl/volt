//~ E2010
// #214: a const that does not fit its type was accepted. With A = 255,
// compile time computed B = A + 1 exactly as 256 (const BIG : bool = B >
// 255 was true), and the emitter wrote B at the width of each place that
// used it: the 8-bit output r and the reset value of g got 0, the 16-bit
// output w got 256, and `if B > 255` chose 2 (measured on 0.1.13 with
// volt test in Verilator 5.054). One constant had several values in the
// hardware. Right answer (const-eval.md §4; ADR-0167 Decision 1): constant
// arithmetic is exact and the result must fit the declared type, so B is
// E2010 ("the value 256 of 'B' does not fit in u8 (maximum 255)"). Fixed by
// the pull request that closes #214. The design is rejected, so it carries
// no test block.

const A : u8 = 255
const B : u8 = A + 1
const BIG : bool = B > 255

module ConstDoesNotFitItsType {
    in  clk : clock
    in  rst : reset
    in  a : u8
    out y : bool
    out q : u8
    out r : u8
    out w : u16
    out k : bool
    out rr : u8

    reg g : u8 = B

    on clk {
        g <= g
    }

    y = a == B
    q = if B > 255 { 1 } else { 2 }
    r = B
    w = B
    k = BIG
    rr = g
}
