// (0x0F ^ 0x5A) + 3 = 0x55 + 3 = 0x58.
test "the headers give the mask and the offset" {
    let dut = Top { };
    dut.a = 0x0F;
    step(1);
    assert_eq(dut.y, 0x58);
}
