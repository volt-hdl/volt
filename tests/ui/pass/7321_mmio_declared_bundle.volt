// A unit that declares an AXI4-Lite bundle itself (#244, ADR-0191): the
// declaration is the bundle (a struct port with the same fields,
// directions and types), so the @mmio module uses it.

pub struct port AxiReadData {
    in  data  : u32
    in  resp  : u2
    in  valid : bool
    out ready : bool
}

@mmio(base = 0x4000_0000, bus = AXI4Lite)
pub module StatusRegs {
    in  clk : clock
    out en  : bool
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    en = regs.control.enable
}
