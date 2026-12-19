//~ E2025
// AsyncFifo DEPTH must be a power of two (ADR-0029): the Gray-coded
// pointers wrap around 2^k entries.

domain Fast { clock = posedge, reset = sync active_high }
domain Slow { clock = posedge, reset = sync active_high }

module BadDepth {
    in  fast_clk : clock @Fast
    in  slow_clk : clock @Slow
    in  din      : u8 @Fast
    in  push     : bool @Fast
    in  pop      : bool @Slow
    out dout     : u8 @Slow

    let fifo = AsyncFifo<u8, 12> {
    //~^ ERROR AsyncFifo DEPTH must be a power of two
        wr_clk: fast_clk,
        wr_data: din,
        wr_en: push,
        rd_clk: slow_clk,
        rd_en: pop,
    }

    dout = fifo.rd_data
}
