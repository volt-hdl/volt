//~ E3003
//~ W3010
// #531: a sync() whose source is a port of another domain first captures
// the source on the first clock port of the source's domain (the capture
// register `sync_<x>_src`, ADR-0054, ADR-0153); the synchronizer stages run
// on the destination clock. The capture clock drives a flip-flop, so it
// samples the module's automatic reset (domain-inference.md K8c: the clocks
// that sample an automatic reset port are the clock ports that can drive a
// flip-flop). With two domains on one automatic reset port, the async form
// is E3003 and the sync form W3010 (ADR-0065 R5, R5'). Up to 0.1.9 the
// capture clock was not counted: the capture register and the stages were
// released by one reset port with no diagnostic (AsyncTop: W3009 only,
// SyncTop: none). Fixed by the pull request that closes #531 (ADR-0156).
// The capture clocks are named `_a_clk` and `_c_clk`: they clock nothing
// else, and without the underscore they get the false W1001 of #478.
domain A { clock = posedge, reset = async active_high, frequency = 100.mhz }
domain B { clock = posedge, reset = async active_high, frequency = 50.mhz }
domain C { clock = posedge, reset = sync active_high, frequency = 100.mhz }
domain D { clock = posedge, reset = sync active_high, frequency = 50.mhz }

pub module AsyncTop {
    in  _a_clk : clock @A
    in  b_clk  : clock @B
    in  d      : bool @A
    out q      : bool @B
    q = sync(d, b_clk)
}

pub module SyncTop {
    in  _c_clk : clock @C
    in  d_clk  : clock @D
    in  e      : bool @C
    out r      : bool @D
    r = sync(e, d_clk)
}
