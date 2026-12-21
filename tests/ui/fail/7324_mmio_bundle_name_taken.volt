//~ E1003
// The AXI4-Lite bundle names of an @mmio module are the types of its bus
// ports (#244, ADR-0191): an item of that name that is not the bundle
// itself is one E1003 at the item, not errors in the generated code.

enum AxiWriteAddr { Idle, Busy }
//~^ ERROR 'AxiWriteAddr' is already defined, but it is not the AXI4-Lite bundle

@mmio(base = 0x4000_0000, bus = AXI4Lite)
module NameTaken {
    in  clk : clock
    out en  : bool
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    en = regs.control.enable
}
