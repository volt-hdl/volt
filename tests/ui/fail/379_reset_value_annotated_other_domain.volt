//~ E2021
// #209 (ADR-0151): a register annotated @Slow (ADR-0088) whose reset value
// is a @Fast input. 0.1.7 checked the annotation against the on block alone.
domain Fast { clock = posedge, reset = sync active_high }
domain Slow { clock = posedge, reset = sync active_high }

module M {
    in  fast_clk : clock @Fast
    in  slow_clk : clock @Slow
    in  a        : u8 @Fast
    out y        : u8 @Slow
    out z        : u8 @Fast

    reg g : u8 @Fast = 0
    on fast_clk { g <= a }
    z = g
    reg r : u8 @Slow = a
//~^ ERROR not a compile-time constant
    on slow_clk { r <= r + 1 }
    y = r
}
