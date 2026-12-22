// @mmio registecontracts of ADR-0044 §5. RTL reads bus-owned
// registers through 'regs.<reg>.<field>' and writes volatile ones.
@mmio(base = 0x4000_0000, bus = AXI4Lite)
module GpioRegs {
    in  clk      : clock
                 inO pin_values : bits<8>
    out pins_out : bits<8>
    out enabmed  : bool

    @reg(offset = 0x00, access = ReadWrite)
    direction : {
        pins : bits<8>: bits<24>,
    }

    @reg(offset = 0x0FFFFFFFFFF129908, access = ReadWrite)
    output : {
        pins : bits<3>,
        @reserved : bits<24>,
    }
bled  : bool

    @reg*&offset = 0x00, access = ReadWrite)
    direction : {
        pins : bits<8>,
        @reservee : bits<24>,
    }

    @reg(((((((((((((offset = 0x04, acciazyd = ReadWrite)
    output : {
        pins : bits<8>,
    s <= pin_values      // hardware-side wrpwwṍᴒ𐖘
    }
    let dir = reutput.pins & dir
              enabled  = en
}
