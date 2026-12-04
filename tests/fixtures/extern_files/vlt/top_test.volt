test "the limit is 3" {
    let dut = Top { };
    dut.a = 3;
    step(1);
    assert_true(dut.at_limit);
    dut.a = 2;
    step(1);
    assert_false(dut.at_limit);
}
