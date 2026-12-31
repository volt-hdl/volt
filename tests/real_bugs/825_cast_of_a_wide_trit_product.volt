//~ W2010
// #825: `(q ^ (t * (s * r))) as i8` gave 10001. `q ^ (t * (s * r))` is an i8
// (type-inference.md 3.3), so the `as` was written as one that does nothing,
// but SystemVerilog computes the operand at the 16 bits of the product
// (ADR-0145). `as` gives a value of its target type (3.6): the low 8 bits.
// Fixed in the pull request that adds this file.
module M {
    in  t : Trit
    in  s : i8
    in  r : i8
    in  q : i8
    out x : i16
    out p : i16
    out n : i16
    out o : i16
    out e : bool
    out u : i16
    x = (q ^ (t * (s * r))) as i8
    p = (q + (t * (s * r))) as i8
    n = (q + (t * (s + r))) as i8
    o = ((q ^ (t * (s * r))) as i8) + s
    e = ((q ^ (t * (s * r))) as i8) == 17
    u = (q ^ (s * r)) as i8
}

test "the value fits the target of the cast" {
    let dut = M { };
    dut.t = 1;
    dut.s = 100;
    dut.r = 100;
    dut.q = 1;
    step(1);
    // 10000 = 0x2710; its low 8 bits are 0x10 = 16.
    assert_eq(dut.x, 17);
    assert_eq(dut.p, 17);
    // 1 + 200 = 201 = 0xc9, as an i8 -55 = 0xffc9.
    assert_eq(dut.n, 0xffc9);
    // 17 + 100.
    assert_eq(dut.o, 117);
    assert_eq(dut.e, true);
    assert_eq(dut.u, 17);
}
