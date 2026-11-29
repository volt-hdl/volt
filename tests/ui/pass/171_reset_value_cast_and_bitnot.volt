// #209 (ADR-0151): a reset value written with `as` or `~` is a
// compile-time constant: the type checker's constant evaluator evaluates
// both (#422 is about the SystemVerilog emitter's evaluator, which these
// forms do not need here). `9 as u3` keeps its low three bits (W2010) and
// `~K` is the bitwise complement of the constant.
const K : u8 = 0x0F

module ResetValueCastAndBitnot {
    in  clk : clock
    out y   : u3
    out z   : u8

    reg r_cut : u3 = 9 as u3
    reg r_not : u8 = ~K
    on clk {
        r_cut <= r_cut + 1
        r_not <= r_not + 1
    }
    y = r_cut
    z = r_not
}
