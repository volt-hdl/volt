//~ PASS
// #794: the check of #786 took the width of `t * w`, w the 9 bits of
// `x + x`, from the 8 bits of the i8 target and refused `200 / (4 ^ 1)`
// beside it, a division that 0.1.25 computed right at 9 bits. The product
// of a Trit keeps the width of its other operand (ADR-0145), and the check
// takes that width from the rule of the emitter (ADR-0197).
// Until #803 Verilator stopped at WIDTHTRUNC here; the values are read since.
module M {
    in  t : Trit
    in  x : i8
    out y : i8
    y = (t * (x + x)) + 200 / (4 ^ 1)
}

test "the quotient stands beside the product" {
    let dut = M { };
    dut.t = 1;
    dut.x = 10;
    step(1);
    // 20 + 200 / 5 = 60.
    assert_eq(dut.y, 60);
    // -1 has the Trit code 3: -20 + 40 = 20.
    dut.t = 3;
    step(1);
    assert_eq(dut.y, 20);
}
