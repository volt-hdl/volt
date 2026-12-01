//~ E3003
// A sync() port source is captured on the first clock port of its domain
// (`sync_d_src` on a_clk, ADR-0054, ADR-0153) and synchronized on b_clk:
// the capture clock drives a flip-flop, so it samples the automatic reset
// (domain-inference.md K8c, ADR-0156). Two async domains on one automatic
// `rst`: E3003 (ADR-0065 R5). Up to 0.1.9 the capture clock was not
// counted and this design compiled with W3009 only (#531). `_a_clk` clocks
// nothing else (the underscore keeps the false W1001 of #478 out).

domain A { clock = posedge, reset = async active_high }
domain B { clock = posedge, reset = async active_high }

module CaptureShared {
    in  _a_clk : clock @A
    //~^ ERROR asynchronous reset 'rst' is shared by 2 clock domains without synchronization
    in  b_clk  : clock @B
    in  d      : bool @A
    out q      : bool @B

    q = sync(d, b_clk)
}
