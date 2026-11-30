//~ E2021
// #209 (ADR-0151): a register of the Fast domain as the reset value of a
// register written on slow_clk. 0.1.7 loaded it at reset with no E3001:
// a crossing without a synchronizer. Written in the on block instead, the
// same read is E3001.
domain Fast { clock = posedge, reset = sync active_high }
domain Slow { clock = posedge, reset = sync active_high }

module M {
    in  fast_clk : clock @Fast
    in  slow_clk : clock @Slow
    out y        : u8 @Slow

    reg f : u8 = 0
    on fast_clk { f <= f + 1 }
    reg r : u8 = f
//~^ ERROR not a compile-time constant
    on slow_clk { r <= r + 1 }
    y = r
}
