//~ E2021
// #209: a register's reset value could be a signal, and that read skipped
// the clock-domain and trust checks. `reg r : u8 = a` with `a` in @Fast
// and `r` written on slow_clk was loaded at reset with no synchronizer and
// no E3001 (the same read in the on block is E3001); `reg k : u8 @Pub =
// key` put a secret into a public register with no E3009. With an
// asynchronous reset a signal reset value is not a standard flip-flop.
// ADR-0151 extends ADR-0077 Decision 4 to every register: the reset value
// is a compile-time constant, otherwise E2021 (both registers below).
// Fixed by the pull request that closes #209.
domain Fast { clock = posedge, reset = sync active_high }
domain Slow { clock = posedge, reset = sync active_high }
domain Sec  { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub  { clock = posedge, reset = sync active_high, trust_level = public }

module Crossing {
    in  fast_clk : clock @Fast
    in  slow_clk : clock @Slow
    in  rst      : reset(sync, active_high)
    out y        : u8 @Slow

    reg f : u8 = 0
    on fast_clk { f <= f + 1 }
    reg r : u8 = f
    on slow_clk { r <= r + 1 }
    y = r
}

module Leak {
    in  clk : clock
    in  key : u8 @Sec
    out dbg : u8 @Pub

    reg k : u8 @Pub = key
    on clk { k <= k }
    dbg = k
}
