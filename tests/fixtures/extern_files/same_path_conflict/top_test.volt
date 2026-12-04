test "both tables" {
    let dut = Top { };
    dut.addr = 0;
    step(1);
    assert_eq(dut.a, 0x11);
    assert_eq(dut.b, 0xA1);
}
