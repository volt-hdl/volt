//~ W2019
// #626: a generic `const S : Trit` in integer arithmetic was computed at
// another width than a Trit signal. The SystemVerilog emitter folded
// `S + (-1)` to an unsized literal (`4'sd0`), so the `|` beside it took the
// width of the target (4 bits) instead of i3, and `p + 0b1` no longer
// wrapped: `0b11 - (S + (-1) | p + 0b1)` gave -1 for p = 3, S = 1, the same
// expression with a Trit port gave 7. From the same root, `t * (S + 1)`
// (t : Trit) was taken for a Trit value, so `(t * (S + 1)) * p` was written
// as a Trit selector of p and gave 0 for t = 1, S = 1.
// Right answer (ADR-0148: S takes the type and the value a Trit signal
// would have in the same place; type-inference.md sec. 3.3: Trit + literal
// is i3, an arithmetic result is flexible from the operand width up to its
// natural width, ADR-0025, and a bitwise operation is done at the common
// width of its operands). Fixed in the pull request that closes #626.

module T<const S : Trit> {
    in  p : i3
    in  t : Trit
    out o : i4
    out w : i4
    out m : i6
    o = 0b11 - (S + (-1) | p + 0b1)
    w = (S + 1 + 1 + 1) | p
    m = (t * (S + 1)) * p
}

module Top {
    in  p  : i3
    in  t  : Trit
    out o1 : i4
    out o0 : i4
    out om : i4
    out w1 : i4
    out w0 : i4
    out wn : i4
    out m1 : i6
    out m0 : i6
    out mn : i6

    let a = T<1> { p: p, t: t }
    let b = T<0> { p: p, t: t }
    let c = T<0 - 1> { p: p, t: t }
    o1 = a.o
    o0 = b.o
    om = c.o
    w1 = a.w
    w0 = b.w
    wn = c.w
    m1 = a.m
    m0 = b.m
    mn = c.m
}

// Values by hand. `S + (-1)` is i3 (S - 1); `p + 0b1` is i3..i4, so the
// `|` is done at i3 and `p + 1` wraps there: p = 3 gives 4, which is -4
// (0b100) in i3. `0b11 - X` is then done at the target width, i4. An `out`
// port reads back the bit pattern (-1 in i4 is 15).
test "S minus one beside a wrapping sum is done at i3" {
    let dut = Top { };
    dut.p = 3;
    step(1);
    // S = 1: 0 | -4 = -4, 3 - (-4) = 7.
    assert_eq(dut.o1, 7);
    // S = 0: -1 (0b111) | -4 (0b100) = -1, 3 - (-1) = 4.
    assert_eq(dut.o0, 4);
    // S = -1: -2 (0b110) | -4 (0b100) = -2, 3 - (-2) = 5.
    assert_eq(dut.om, 5);
}

test "S minus one beside a sum that does not wrap" {
    let dut = Top { };
    dut.p = 0;
    step(1);
    // p + 1 = 1. S = 1: 0 | 1 = 1, 3 - 1 = 2.
    assert_eq(dut.o1, 2);
    // S = 0: -1 | 1 = -1, 3 - (-1) = 4.
    assert_eq(dut.o0, 4);
    // S = -1: -2 (0b110) | 1 (0b001) = -1, 3 - (-1) = 4.
    assert_eq(dut.om, 4);
}

// `S + 1 + 1 + 1` is i3..i5 (each `+ 1` widens the natural width by one);
// beside p : i3 the `|` is done at i3, where S = 1 gives 4, that is -4.
test "a sum of S and literals is done at the width of the bitwise operation" {
    let dut = Top { };
    dut.p = 3;
    step(1);
    // S = 1: -4 (0b100) | 3 (0b011) = -1, 15 in i4.
    assert_eq(dut.w1, 15);
    // S = 0: 3 | 3 = 3.
    assert_eq(dut.w0, 3);
    // S = -1: 2 (0b010) | 3 (0b011) = 3.
    assert_eq(dut.wn, 3);
}

// `t * (S + 1)` is Trit times i3, so i3 (sec. 3.3, the ternary MAC), not a
// Trit; `* p` is then i3 times i3, i6 at its natural width.
test "a Trit times a sum of S is an integer" {
    let dut = Top { };
    dut.p = 3;
    dut.t = 1;
    step(1);
    // S = 1: 1 * 2 = 2, 2 * 3 = 6.
    assert_eq(dut.m1, 6);
    // S = 0: 1 * 1 = 1, 1 * 3 = 3.
    assert_eq(dut.m0, 3);
    // S = -1: 1 * 0 = 0.
    assert_eq(dut.mn, 0);
}
