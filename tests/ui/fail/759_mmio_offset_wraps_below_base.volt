//~ E0015
// A register sits at base + offset, a 32-bit address (ADR-0044 sec. 1):
// an offset near 2^64 is out of range like any other that does not fit.
// The 64-bit sum wrapped around, and the register was decoded at
// 0x3FFF_FFFC, below the base, without a diagnostic (#759).

@mmio(base = 0x4000_0000, bus = AXI4Lite)
module OffsetWraps {
    in  clk : clock
    out en  : bool
    @reg(offset = 0xFFFF_FFFF_FFFF_FFFC, access = ReadWrite)
    //~^ ERROR offset 0xfffffffffffffffc of register 'control' is not a 4-byte aligned 32-bit address
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    en = regs.control.enable
}
