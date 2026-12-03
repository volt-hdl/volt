// a/rom.hex: 11 22 33 44; b/rom.hex: a1 b2 c3 d4.
test "each table holds its own file" {
    let dut = Top { };
    dut.addr = 2;
    step(1);
    assert_eq(dut.a_data, 0x33);
    assert_eq(dut.b_data, 0xC3);
}
