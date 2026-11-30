//~ E2021
// #209 (ADR-0151): with an asynchronous reset a signal reset value is not a
// standard flip-flop: Yosys synth_xilinx built it from latches (LDCE) and
// set/reset flip-flops (FDCE, FDPE).
domain D { clock = posedge, reset = async active_low }

module M {
    in  clk : clock @D
    in  a   : u8 @D
    out y   : u8 @D

    reg r : u8 = a
//~^ ERROR not a compile-time constant
    on clk { r <= r + 1 }
    y = r
}
