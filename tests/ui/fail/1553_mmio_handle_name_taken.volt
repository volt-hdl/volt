//~ E1003
// #155: `regs` is the register handle of an @mmio module (ADR-0044), a name
// of the module scope. A signal `regs` there is a second declaration, E1003
// (name-resolution.md sec. 6). Before the fix it compiled: `regs.control.x`
// read the register and a plain `regs` the wire.
@mmio(base = 0x4000_0000, bus = AXI4Lite)
module Handle {
    in  clk : clock
    out en  : bool
    out y   : u8
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    wire regs : u8
//~^ ERROR 'regs' is already defined in this scope
    regs = 3
    en = regs.control.enable
    y = regs
}
