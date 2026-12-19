//~ E2025
// AsyncDualPortRam DEPTH must be a power of two (ADR-0049): the address
// is DEPTH's bit count wide and covers exactly 2^k entries.

domain Fast { clock = posedge, reset = sync active_high }
domain Slow { clock = posedge, reset = sync active_high }

module BadDepth {
    in  fast_clk : clock @Fast
    in  slow_clk : clock @Slow
    in  wa       : bits<4> @Fast
    in  wd       : u8 @Fast
    in  we       : bool @Fast
    in  ra       : bits<4> @Slow
    out rd       : u8 @Slow

    let mem = AsyncDualPortRam<u8, 12> {
    //~^ ERROR AsyncDualPortRam DEPTH must be a power of two
        wr_clk: fast_clk,
        wr_addr: wa,
        wr_data: wd,
        wr_en: we,
        rd_clk: slow_clk,
        rd_addr: ra,
    }

    rd = mem.rd_data
}
