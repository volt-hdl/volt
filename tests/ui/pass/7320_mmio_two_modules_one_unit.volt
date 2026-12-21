// Two @mmio modules in one unit (#220, ADR-0191): the AXI4-Lite bundles
// are generated once, with the module that comes earlier in the unit,
// and the other module uses them.

@mmio(base = 0x4000_0000, bus = AXI4Lite)
pub module LedRegs {
    in  clk : clock
    out led : bits<8>
    @reg(offset = 0x00, access = ReadWrite)
    leds : {
        value : bits<8>,
        @reserved : bits<24>,
    }
    led = regs.leds.value
}

@mmio(base = 0x4000_1000, bus = AXI4Lite)
pub module TimerRegs {
    in  clk  : clock
    out run  : bool
    out load : u16
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        run : bool,
        @reserved : bits<31>,
    }
    @reg(offset = 0x04, access = ReadWrite)
    reload : {
        value : u16,
        @reserved : bits<16>,
    }
    run  = regs.control.run
    load = regs.reload.value
}
