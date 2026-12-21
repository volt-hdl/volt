//~ E1003
// A register has one @reg attribute (#220, ADR-0191): the second one was
// ignored without a word, and with it its offset and access.

@mmio(base = 0x4000_0000, bus = AXI4Lite)
module RegTwice {
    in  clk : clock
    out en  : bool
    @reg(offset = 0x00, access = ReadWrite)
    @reg(offset = 0x04, access = ReadOnly)
    //~^ ERROR '@reg' is written twice on register 'control'
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    en = regs.control.enable
}
