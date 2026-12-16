// #155: a second declaration of a bundle port's name is E1003, but the AXI
// ports of an @mmio module are generated, not declared by the user: they
// reach SystemVerilog as `aw_addr`, `w_data`, ... (ADR-0044). `aw`, `w`,
// `b`, `ar` and `r` stay free for the signals of the module, which keep
// their values next to a working register bus.
@mmio(base = 0x4000_0000, bus = AXI4Lite)
module BusNames {
    in  clk : clock
    in  a   : u8
    in  s   : u8
    out y0  : u8
    out y1  : u8
    out y2  : u8
    out y3  : u8
    out y4  : u8
    out en  : bool
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    wire w : u8
    w = a
    reg r : u8 = 0
    on clk {
        r <= s
    }
    let aw : u8 = a ^ s
    let b : u8 = s - a
    let ar : u8 = a & s
    y0 = w
    y1 = r
    y2 = aw
    y3 = b
    y4 = ar
    en = regs.control.enable
}

// 5 ^ 201 = 204; 201 - 5 = 196; 5 & 201 = 0b101 & 0b1100_1001 = 1. A bus
// write of 1 to control sets enable.
test "the bus port names stay free" {
    let dut = BusNames { };
    dut.a = 5;
    dut.s = 201;
    step(2);
    assert_eq(dut.en, false);
    dut.aw_addr = 0x4000_0000;
    dut.aw_valid = true;
    dut.w_data = 1;
    dut.w_strb = 0xF;
    dut.w_valid = true;
    dut.b_ready = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(2);
    assert_eq(dut.y0, 5);
    assert_eq(dut.y1, 201);
    assert_eq(dut.y2, 204);
    assert_eq(dut.y3, 196);
    assert_eq(dut.y4, 1);
    assert_eq(dut.en, true);
}
