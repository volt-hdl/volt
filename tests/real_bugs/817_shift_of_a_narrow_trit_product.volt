//~ W2016
// #817: `(t * (s + r)) | ((t * s) << 1)` read the bit that the shift moves
// out of its i8: SystemVerilog computed `(t * s) << 1` at the 9 bits of the
// product beside it (ADR-0145), 200 for s = 100. `t * s` is an i8
// (type-inference.md 3.3) and a shift has the type of its left operand
// (3.4; ADR-0036): the shift is the i8 200 - 256 = -56 and is extended
// after that. #816 is the same shift without a Trit product in its left
// operand.
// Fixed in #822. The W2016 is the sum of `a` (#824): it is 9 bits wide, and
// 10 from v0.2.0; the values below are the same under both rules.
module M {
    in  t : Trit
    in  s : i8
    in  r : i8
    out y : i16
    out x : i16
    out a : i16
    y = (t * (s + r)) | ((t * s) << 1)
    x = (t * (s + r)) ^ ((t * s) << 1)
    a = ((t * (s + r)) + ((t * s) << 1)) as i16
}

test "the shifted out bit is gone" {
    let dut = M { };
    dut.t = 1;
    dut.s = 100;
    dut.r = 20;
    step(1);
    // 120 = 0x0078, -56 = 0xffc8. OR: 0xfff8 = -8; XOR: 0xffb0 = -80.
    assert_eq(dut.y, 0xfff8);
    assert_eq(dut.x, 0xffb0);
    // 120 - 56 = 64.
    assert_eq(dut.a, 64);
    // t = 0: both products are 0.
    dut.t = 0;
    step(1);
    assert_eq(dut.y, 0);
    assert_eq(dut.x, 0);
    assert_eq(dut.a, 0);
}
