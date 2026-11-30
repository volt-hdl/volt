//~ E3003
// #507 (ADR-0152): Fb declares a register on sys_clk but never writes it,
// so no flip-flop runs on sys_clk; the one register that reads Fb's 'rst'
// is the RAM read register on pix_clk. The reset-sampler rule still counts
// sys_clk (W3010) and picks the chain of sys_clk; the generator checks the
// chain it connected against the clocks of the registers that read 'rst'
// and refuses it (E3003): released on sys_clk, the pix_clk register would
// leave reset asynchronously. Before, `.rst(rst_sync_sys_clk_stage1)` was
// generated.
domain Sys { clock = posedge }
domain Pix { clock = posedge }

module Fb {
    in  sys_clk : clock   @Sys
    in  pix_clk : clock   @Pix
    in  wa      : bits<4> @Sys
    in  wd      : bool    @Sys
    in  ra      : bits<4> @Pix
    out rd      : bool    @Pix

    reg(sys_clk) idle : bool = false
    let m = AsyncDualPortRam<bool, 16> {
        wr_clk:  sys_clk,
        wr_addr: wa,
        wr_data: wd,
        wr_en:   true,
        rd_clk:  pix_clk,
        rd_addr: ra,
    }
    rd = m.rd_data
}

module Top {
    in  sys_clk : clock   @Sys
    in  pix_clk : clock   @Pix
    in  rst     : reset(sync, active_high)
    in  wa      : bits<4> @Sys
    in  ra      : bits<4> @Pix
    out rd      : bool    @Pix

    let fb = Fb { sys_clk: sys_clk, pix_clk: pix_clk, wa: wa, wd: true, ra: ra }
    //~^ ERROR released on clock 'sys_clk'
    rd = fb.rd
}
