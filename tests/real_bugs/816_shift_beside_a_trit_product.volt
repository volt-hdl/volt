//~ PASS
// #816: `(t * (s * r)) & (r << 2)` read the bits that the shift moves out
// of its i8: SystemVerilog computed `r << 2` at the 16 bits of the product
// (ADR-0145), 400 for r = 100. A shift has the type of its left operand
// (type-inference.md 3.4; ADR-0036): r << 2 is the i8 400 - 512 = -112 and
// is extended after that.
// Fixed in #811.
module M {
    in  t : Trit
    in  s : i8
    in  r : i8
    out y : i16
    y = (t * (s * r)) & (r << 2)
}

test "the shifted out bits are gone" {
    let dut = M { };
    dut.t = 1;
    dut.s = 100;
    dut.r = 100;
    step(1);
    // 100 * 100 = 10000 = 0x2710; -112 = 0xff90; 0x2710 & 0xff90 = 0x2710.
    assert_eq(dut.y, 10000);
    // r = 3: 300 & 12 = 0b1_0010_1100 & 0b1100 = 12.
    dut.r = 3;
    step(1);
    assert_eq(dut.y, 12);
}
