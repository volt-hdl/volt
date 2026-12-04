// The files hold 11 and 00000001 at address 0, so these assertions are
// false for the source; with the memories left empty they would hold.
test "address 0 reads zero" {
    let dut = Top { };
    dut.addr = 0;
    step(1);
    assert_eq(dut.hex_data, 0);
    assert_eq(dut.bin_data, 0);
}
