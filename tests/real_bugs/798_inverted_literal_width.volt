//~ PASS
// #798: `y : u16 = a | ~1` was `16'(a) | ~16'd1`, 65534 for a = 0; the same
// expression through a `let` gave 254. In `&`, `|`, `^` and in an operation
// that is not computed at the width of a written target, a literal has the
// type of the other operand, so `~1` beside a u8 is 254 (ADR-0197 decisions
// 2 and 4). `(a + ~1) as u16` and `(a + ~1) >> 1` took it at 9 bits, 510.
// Where the addition is computed at the width of the target, `~1` has that
// width: `y : u16 = a + ~1` is a + 65534.
module M {
    in  a : u8
    out p : u16
    out q : u16
    out r : u16
    out s : u8
    out t : u16
    out u : u16
    out v : u16
    let n = a + ~1
    p = a | ~1
    q = a ^ ~1
    r = (a + ~1) as u16
    s = (a + ~1) >> 1
    t = n
    u = a + ~1
    v = a | (300 | 1)
}

test "~1 beside a u8 is 254" {
    let dut = M { };
    dut.a = 0;
    step(1);
    assert_eq(dut.p, 254);
    assert_eq(dut.q, 254);
    assert_eq(dut.r, 254);
    // 254 / 2.
    assert_eq(dut.s, 127);
    assert_eq(dut.t, 254);
    // 65535 - 1.
    assert_eq(dut.u, 65534);
    assert_eq(dut.v, 301);
    dut.a = 3;
    step(1);
    // 3 | 254; 3 ^ 254 = 253; 3 + 254 = 257; 257 / 2 = 128.
    assert_eq(dut.p, 255);
    assert_eq(dut.q, 253);
    assert_eq(dut.r, 257);
    assert_eq(dut.s, 128);
    assert_eq(dut.t, 257);
    // 65537 - 65536; 301 = 0b1_0010_1101, 3 | 301 = 303.
    assert_eq(dut.u, 1);
    assert_eq(dut.v, 303);
}
