// Correct CDC bridge -- crossing via sync()
// domain-inference.md K9
// The reset is a raw input port: each clock gets its own release chain
// (ADR-0065 sec. 2). The capture register of fast_flag runs on fast_clk and
// the stages on slow_clk; with the automatic reset port the two domains
// would share one reset (W3010, ADR-0156).
domain Fast {
    clock = posedge
    reset = sync active_high
}

domain Slow {
    clock = posedge
    reset = sync active_high
}

module CdcBridge {
    in  fast_clk  : clock @Fast
    in  slow_clk  : clock @Slow
    in  ext_rst   : reset(sync, active_high)
    in  fast_flag : bool  @Fast
    out slow_flag : bool  @Slow

    // Two-flop synchronization for a single-bit signal
    slow_flag = sync(fast_flag, slow_clk)
}
