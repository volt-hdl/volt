// #631 (ADR-0172): a `for` in a block may start below zero; the loop
// variable is an unsuffixed literal in each iteration (const-eval.md §8)
// and the checks apply to each value. For i in -2..1, `a[i + 2]` is a[0],
// a[1], a[2] and `x >> (i + 2)` shifts by 0, 1, 2.

module BlockForNegativeBound {
    in  x  : u8
    out a0 : u8
    out a1 : u8
    out a2 : u8

    wire a : [u8; 3]
    a0 = a[0]
    a1 = a[1]
    a2 = a[2]

    comb {
        for i in (0 - 2)..1 { a[i + 2] = x >> (i + 2) }
    }
}

// x = 0xB4 = 180: 180 >> 0 = 180, 180 >> 1 = 90, 180 >> 2 = 45.
test "shift by 0, 1 and 2" {
    let dut = BlockForNegativeBound { };
    dut.x = 0xB4;
    step(1);
    assert_eq(dut.a0, 180);
    assert_eq(dut.a1, 90);
    assert_eq(dut.a2, 45);
}
