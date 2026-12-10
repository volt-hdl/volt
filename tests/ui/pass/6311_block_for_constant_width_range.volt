// #631 (ADR-0172): a constant part select whose bounds are built from the
// loop variable of a `for` in a block compiles when its width is the same
// in every iteration, as in a module-level `for`. 0.1.15 gave every such
// range E2008 ("range bounds must be compile-time constants"). The emitter
// substitutes the value of each iteration (sv-mapping §16):
// `x[i * 4 + 3 : i * 4]` is x[3:0], x[7:4], x[11:8], x[15:12];
// `x[i + 1 : i]` at i = 2 is x[3:2]; `x[i : i - 1]` at i = 5 is x[5:4].

module BlockForConstantWidthRange {
    in  x  : bits<16>
    out n0 : bits<4>
    out n1 : bits<4>
    out n2 : bits<4>
    out n3 : bits<4>
    out p  : bits<2>
    out q  : bits<2>

    wire ns : [bits<4>; 4]
    n0 = ns[0]
    n1 = ns[1]
    n2 = ns[2]
    n3 = ns[3]

    comb {
        for i in 0..4 { ns[i] = x[i * 4 + 3 : i * 4] }
        for i in 2..3 { p = x[i + 1 : i] }
        for i in 5..6 { q = x[i : i - 1] }
    }
}

// x = 0xA5C3 = 1010_0101_1100_0011: the nibbles from bit 0 up are 0x3,
// 0xC, 0x5, 0xA; bits 3..2 are 00; bits 5..4 are 00.
test "nibbles and two-bit slices of 0xA5C3" {
    let dut = BlockForConstantWidthRange { };
    dut.x = 0xA5C3;
    step(1);
    assert_eq(dut.n0, 0x3);
    assert_eq(dut.n1, 0xC);
    assert_eq(dut.n2, 0x5);
    assert_eq(dut.n3, 0xA);
    assert_eq(dut.p, 0);
    assert_eq(dut.q, 0);
}

// x = 0x3C3C = 0011_1100_0011_1100: nibbles 0xC, 0x3, 0xC, 0x3; bits 3..2
// are 11 = 3; bits 5..4 are 11 = 3.
test "nibbles and two-bit slices of 0x3C3C" {
    let dut = BlockForConstantWidthRange { };
    dut.x = 0x3C3C;
    step(1);
    assert_eq(dut.n0, 0xC);
    assert_eq(dut.n1, 0x3);
    assert_eq(dut.n2, 0xC);
    assert_eq(dut.n3, 0x3);
    assert_eq(dut.p, 3);
    assert_eq(dut.q, 3);
}
