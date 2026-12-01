//~ E0017
// A timing attribute names a register by its cells, get_cells {cfg_reg*}
// (ADR-0054); synthesis names the cells of `cfg_reg_x` cfg_reg_x_reg*, which
// that pattern also selects. The 5 ns limit would apply to cfg_reg_x too, so
// the attribute is rejected (ADR-0154): rename one of the two registers.

domain A { clock = posedge, reset = none, frequency = 100.mhz, }

@timing(max_delay(cfg, acc) <= 5.ns)
module T {
    in  clk : clock @A
    in  d   : u8 @A
    out q   : u8 @A

    reg cfg       : u8 = 0
    reg cfg_reg_x : u8 = 0
    reg acc       : u8 = 0

    on clk {
        cfg       <= d
        cfg_reg_x <= d
        acc       <= cfg ^ cfg_reg_x
    }
    q = acc
}
