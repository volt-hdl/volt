test "the table holds the file" {
    let dut = Top { };
    dut.addr = 0;
    step(1);
    assert_eq(dut.data, 0x11);
}
