//~ E0015
// Two @mmio modules in one unit (#759): 0x4000_1000 + 0xFFFF_FFFF_FFFF_F000
// wrapped around to 0x4000_0000, so the register of TimerRegs was decoded
// at the address of the register of LedRegs, without a diagnostic. The sum
// is not a 32-bit address (ADR-0044 sec. 1): E0015.

@mmio(base = 0x4000_0000, bus = AXI4Lite)
pub module LedRegs {
    in  clk : clock
    out led : bool
    @reg(offset = 0x00, access = ReadWrite)
    leds : {
        value : bool,
        @reserved : bits<31>,
    }
    led = regs.leds.value
}

@mmio(base = 0x4000_1000, bus = AXI4Lite)
pub module TimerRegs {
    in  clk : clock
    out run : bool
    @reg(offset = 0xFFFF_FFFF_FFFF_F000, access = ReadWrite)
    //~^ ERROR offset 0xfffffffffffff000 of register 'control' is not a 4-byte aligned 32-bit address
    control : {
        run : bool,
        @reserved : bits<31>,
    }
    run = regs.control.run
}
