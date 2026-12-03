// Values by hand from rom.hex (11 22 33 44) and rom.mem (1 2 4 8, binary).
test "the tables hold the files" {
    let dut = Top { };
    dut.addr = 0;
    step(1);
    assert_eq(dut.hex_data, 0x11);
    assert_eq(dut.bin_data, 1);
    dut.addr = 3;
    step(1);
    assert_eq(dut.hex_data, 0x44);
    assert_eq(dut.bin_data, 8);
}
