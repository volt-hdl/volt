//~ E1003
// An @mmio argument is written once (#220, ADR-0191): with two 'base'
// arguments the last one was taken without a word, and the register map
// moved to an address the source names second.

@mmio(base = 0x4000_0000, bus = AXI4Lite,
      base = 0x5000_0000)
//~^ ERROR argument 'base' is written twice in '@mmio'
module BaseTwice {
    in  clk : clock
    out en  : bool
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    en = regs.control.enable
}
