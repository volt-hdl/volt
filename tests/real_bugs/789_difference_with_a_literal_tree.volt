//~ PASS
// #789: `a - (1 | 2)` and `a - if c { 1 } else { 3 }` were subtracted at 9
// bits and then extended into a u16 target, while `a - 3` was subtracted at
// 16 bits: for a = 0 it was 509, not 65533. An operand made of unsuffixed
// literals takes the width of the target with its operation (ADR-0041,
// ADR-0197 decision 1).
module M {
    in  a : u8
    in  c : bool
    out p : u16
    out q : u16
    out r : u16
    out s : u16
    p = a - 3
    q = a - (1 | 2)
    r = a - if c { 1 } else { 3 }
    s = (4 ^ 1) - a
}

test "below zero the difference wraps at the width of the target" {
    let dut = M { };
    dut.a = 0;
    dut.c = false;
    step(1);
    // 0 - 3 + 65536.
    assert_eq(dut.p, 65533);
    assert_eq(dut.q, 65533);
    assert_eq(dut.r, 65533);
    // 4 ^ 1 = 5.
    assert_eq(dut.s, 5);
    dut.a = 200;
    dut.c = true;
    step(1);
    // 200 - 3, 200 - 1, 5 - 200 + 65536.
    assert_eq(dut.p, 197);
    assert_eq(dut.q, 197);
    assert_eq(dut.r, 199);
    assert_eq(dut.s, 65341);
}
