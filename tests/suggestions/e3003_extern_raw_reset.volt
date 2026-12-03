// suggestion: E3003
// #570 (ADR-0163): a raw reset port goes as it is to an extern whose
// SystemVerilog module expects an asynchronous, active-low reset, and the
// clock is in its implicit domain (synchronous, active-high reset). The fix
// keeps the port's kind and puts the clock in a domain with that reset.
extern module LegacyFifo {
    in  clk   : clock
    in  rst_n : reset(async, active_low)
    in  wr_en : bool
    out count : u3
}

/// Wraps the FIFO.
module FifoChk {
    in  clk   : clock
    in  rst_n : reset(async, active_low)
    in  wr_en : bool
    out count : u3

    let f = LegacyFifo { clk: clk, rst_n: rst_n, wr_en: wr_en }
    count = f.count
}
