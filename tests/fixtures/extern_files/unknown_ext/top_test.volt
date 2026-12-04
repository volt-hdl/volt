test "the body inverts" {
    let dut = Top { };
    dut.a = 0x0F;
    step(1);
    assert_eq(dut.y, 0xF0);
}
