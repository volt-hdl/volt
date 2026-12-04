// rtl/data/rom.hex holds 11 22 33 44.
test "the table holds the file" {
    let dut = Top { };
    dut.addr = 1;
    step(1);
    assert_eq(dut.data, 0x22);
}
