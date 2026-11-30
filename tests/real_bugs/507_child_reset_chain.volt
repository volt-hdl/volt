//~ PASS
// #507: a child's automatic reset port was bound to the release chain of a
// clock that drives none of its reset flip-flops. Child's leading clock ca
// is used by an extern binding and nothing else; its register runs on cb.
// 0.1.8 generated `.rst(rst_sync_a_clk_stage1)`: the register on b_clk
// left reset asynchronously to its own clock, with no diagnostic (OpenSTA
// reports the recovery path as MET). ADR-0065 sec. 5.2: an extern binding
// carries no reset, so a clock used by extern bindings alone samples no
// reset; the child's port takes the chain of the clock its registers run
// on, b_clk. The generator checks the chain it connects against the clocks
// of the registers that read the port (ADR-0152); a wrong chain is E3003,
// so this file stays PASS while the chain is right. Fixed by the pull
// request that closes #507.
domain A { clock = posedge, reset = async active_high, frequency = 100.mhz }
domain B { clock = posedge, reset = async active_high, frequency = 50.mhz }

extern module Ext {
    in  clk : clock @A
    in  x   : bool @A
    out y   : bool @A
}

module Child {
    in  ca : clock @A
    in  cb : clock @B
    in  xa : bool @A
    in  d  : bool @B
    out ya : bool @A
    out q  : bool @B
    let e = Ext { clk: ca, x: xa }
    ya = e.y
    reg r : bool = false
    on cb { r <= d }
    q = r
}

module Top {
    in  ext_rst : reset(async, active_high)
    in  a_clk : clock @A
    in  b_clk : clock @B
    in  xa    : bool @A
    in  d     : bool @B
    out ya    : bool @A
    out q     : bool @B
    let c = Child { ca: a_clk, cb: b_clk, xa: xa, d: d }
    ya = c.ya
    q = c.q
}
