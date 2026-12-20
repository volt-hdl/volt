//~ E0017
// #527: the constraint files name flip-flops by cell patterns,
// get_cells {<name>_reg*} (docs/spec/cli-contract.md). ADR-0154 checked the
// patterns of timing attributes and sync() stages against the module's
// flip-flops, but not the patterns written for a built-in primitive's
// crossings and a raw reset's release chain, and not instance cells: here
// -to [get_cells {fifo_wgray_s0_reg*}] and its ASYNC_REG also selected the
// register `fifo_wgray_s0_regq`, so the path from `fifo_wgray_regx` into it
// lost its normal timing, and `@multicycle(2)` on `slow`, written as
// get_cells {slow_reg*}, also selected the instance `slow_reg_u`, with no
// diagnostic (measured with volt build --emit=sdc,xdc, Volt 0.1.22).
// ADR-0189: those patterns and the instance names join the ADR-0154 table;
// a pattern that also selects another flip-flop or an instance is E0017.
// Fixed by the pull request that closes #527.

domain W { clock = posedge, reset = none, frequency = 100.mhz }
domain R { clock = posedge, reset = none, frequency = 75.mhz }

module Sub {
    in  clk : clock @W
    in  a   : u8 @W
    out y   : u8 @W
    reg r : u8 = 0
    on clk { r <= a }
    y = r
}

module T {
    in  wclk : clock @W
    in  rclk : clock @R
    in  d    : u8 @W
    in  we   : bool @W
    in  re   : bool @R
    out rq   : u8 @R
    out x    : u8 @W
    out q    : u8 @W
    out z    : u8 @W

    let fifo = AsyncFifo<u8, 16> { wr_clk: wclk, rd_clk: rclk, wr_en: we, wr_data: d, rd_en: re }
    rq = fifo.rd_data

    reg fifo_wgray_regx    : u8 = 0
    reg fifo_wgray_s0_regq : u8 = 0
    on wclk {
        fifo_wgray_regx    <= d
        fifo_wgray_s0_regq <= fifo_wgray_regx
    }
    x = fifo_wgray_s0_regq

    @multicycle(2)
    reg slow : u8 = 0
    on wclk { slow <= d }
    q = slow

    let slow_reg_u = Sub { clk: wclk, a: slow }
    z = slow_reg_u.y
}
