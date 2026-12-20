//~ E0017
// The raw reset `rst_n` gets a release synchronizer on `clk`,
// rst_sync_clk_stage0/1, marked ASYNC_REG as rst_sync_clk_stage1_reg*
// (ADR-0065); that pattern also selects the cells of the register
// `rst_sync_clk_stage1_regx`. The design is rejected (ADR-0189): rename the
// register.

domain R { clock = posedge, reset = async active_low, frequency = 100.mhz }

module T {
    in  clk   : clock @R
    in  rst_n : reset(async, active_low)
    in  d     : u8 @R
    out q     : u8 @R

    reg rst_sync_clk_stage1_regx : u8 = 0
    on clk { rst_sync_clk_stage1_regx <= d }
    q = rst_sync_clk_stage1_regx
}
