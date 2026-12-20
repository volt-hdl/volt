//~ E0017
// The AsyncFifo `fifo` constrains its write pointer crossing as
// -to [get_cells {fifo_wgray_s0_reg*}] and marks fifo_wgray_s0_reg* ASYNC_REG
// (ADR-0065); synthesis names the cells of the register `fifo_wgray_s0_regq`
// fifo_wgray_s0_regq_reg*, which that pattern also selects. The path from
// `fifo_wgray_regx` into it would lose its normal timing, so the design is
// rejected (ADR-0189): rename the register.

domain W { clock = posedge, reset = none, frequency = 100.mhz }
domain R { clock = posedge, reset = none, frequency = 75.mhz }

module T {
    in  wclk : clock @W
    in  rclk : clock @R
    in  d    : u8 @W
    in  we   : bool @W
    in  re   : bool @R
    out rq   : u8 @R
    out x    : u8 @W

    let fifo = AsyncFifo<u8, 16> { wr_clk: wclk, rd_clk: rclk, wr_en: we, wr_data: d, rd_en: re }
    rq = fifo.rd_data

    reg fifo_wgray_regx    : u8 = 0
    reg fifo_wgray_s0_regq : u8 = 0
    on wclk {
        fifo_wgray_regx    <= d
        fifo_wgray_s0_regq <= fifo_wgray_regx
    }
    x = fifo_wgray_s0_regq
}
