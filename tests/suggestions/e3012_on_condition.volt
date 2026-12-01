// suggestion: E3012
// An 'on' block's condition reads a foreign domain: the fix synchronizes
// it at module level and reads the synchronized name.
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
    in  go    : bool  @Fast
    out y     : u8    @Slow

    reg n : u8 @Slow = 0
    on sclk {
        if go {
            n <= n + 1
        }
    }
    y = n
}
