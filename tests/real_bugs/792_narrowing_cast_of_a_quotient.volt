//~ W2010
// #792: under an `as` narrower than the sum, `((a + b) / 3) as u7` was
// written `7'(((a + b) / 8'd3))`: the sum lost its carry before the
// division. For a = 200, b = 100 it was 44 / 3 = 14, not 100. A division
// reads every bit of its operands, and the sum of two u8 has 9
// (type-inference.md 3.3, ADR-0025). W2010 is about the narrowing of the
// quotient, which `as` asks for.
module M {
    in  a : u8
    in  b : u8
    out p : u7
    out q : u4
    out r : u4
    p = ((a + b) / 3) as u7
    q = ((a + b) / 16) as u4
    r = (a + (300 | 1) / 256) as u4
}

test "the sum keeps its carry" {
    let dut = M { };
    dut.a = 200;
    dut.b = 100;
    step(1);
    // 300 / 3 = 100; 300 / 16 = 18, 18 - 16 = 2.
    assert_eq(dut.p, 100);
    assert_eq(dut.q, 2);
    // 301 / 256 = 1; 201 = 12 * 16 + 9.
    assert_eq(dut.r, 9);
    dut.a = 3;
    dut.b = 6;
    step(1);
    // 9 / 3, 9 / 16, 3 + 1.
    assert_eq(dut.p, 3);
    assert_eq(dut.q, 0);
    assert_eq(dut.r, 4);
}
