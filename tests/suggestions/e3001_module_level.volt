// suggestion: E3001
// A one-bit signal crosses into another clock domain at module level:
// the fix wraps the source in sync() with the destination clock.
// The reset is a raw input port: the capture register the fix adds and
// the synchronizer stages each get their own release chain (ADR-0156).
domain Fast {
    clock = posedge
    reset = sync active_high
}

domain Slow {
    clock = posedge
    reset = sync active_high
}

module Cross {
    in  _fclk : clock @Fast
    in  sclk  : clock @Slow
    in  ext_rst : reset(sync, active_high)
    in  a     : bool  @Fast
    out y     : bool  @Slow

    y = a
}
