//~ E0015
// The base of an @mmio module is a multiple of 4 (#220, ADR-0191): the
// registers are 32-bit words at base + offset, and with base 0x4000_0002
// no aligned 32-bit access reached them.

@mmio(base = 0x4000_0002, bus = AXI4Lite)
//~^ ERROR base 0x40000002 of the @mmio module 'Unaligned' is not 4-byte aligned
module Unaligned {
    in  clk : clock
    out en  : bool
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    en = regs.control.enable
}
