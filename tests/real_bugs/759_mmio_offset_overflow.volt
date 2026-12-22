//~ E0015
// #759: the address of a register, base + offset, was summed in 64 bits
// without an overflow check. With base 0x4000_0000 and offset
// 0xFFFF_FFFF_FFFF_FFFC the sum wrapped to 0x3FFF_FFFC, and the released
// compiler accepted the register and decoded it below the base (a debug
// build panicked). ADR-0044 sec. 1 and 6: a register sits at a 32-bit
// address, and an offset out of range is E0015. Fixed in the pull request
// that closes #759. The design is rejected, so it carries no test block.
@mmio(base = 0x4000_0000, bus = AXI4Lite)
pub module G {
    in  clk : clock
    out en  : bool
    @reg(offset = 0xFFFF_FFFF_FFFF_FFFC, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    en = regs.control.enable
}
