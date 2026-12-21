//~ E1003
// A @reg argument is written once (#220, ADR-0191): with two 'offset'
// arguments the register was placed at the last one without a word.

@mmio(base = 0x4000_0000, bus = AXI4Lite)
module OffsetTwice {
    in  clk : clock
    out en  : bool
    @reg(offset = 0x00, access = ReadWrite,
         offset = 0x04)
    //~^ ERROR argument 'offset' is written twice in '@reg'
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    en = regs.control.enable
}
