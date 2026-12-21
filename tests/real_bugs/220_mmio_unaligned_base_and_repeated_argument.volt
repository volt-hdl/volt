//~ E0015
//~ E1003
// #220: an @mmio module accepted a base that is not a multiple of 4 and a
// repeated argument without a diagnostic. With
// `@mmio(base = 0x4000_0002, bus = AXI4Lite, base = 0x5000_0003)` the last
// 'base' was taken and the C header defined `R_BASE 0x50000003U`: the
// registers are 32-bit words at base + offset (ADR-0044 sec. 1), so no
// aligned 32-bit access reached them. ADR-0191: an unaligned base is
// E0015 (the rule of an unaligned offset), and an argument of '@mmio' or
// '@reg' is written once, a second one is E1003 (ADR-0140's rule). Fixed
// in the pull request that closes #220. The design is rejected, so it
// carries no test block.
@mmio(base = 0x4000_0002, bus = AXI4Lite, base = 0x5000_0003)
pub module R {
    in  clk : clock
    out en  : bool
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    en = regs.control.enable
}
