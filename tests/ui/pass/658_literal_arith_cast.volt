// #658: the source of a cast may be literal arithmetic (type-inference.md
// §3.6): its value is computed exactly, as one unsuffixed literal, and the
// cast takes that value at the target width, as `7 as u8` does. Volt 0.1.17
// gave `(3 + 4) as u8` two E2005 ("cannot determine the width of the cast
// source" and "... of the literal '7'"). A literal tree built with a
// generic constant (`N + 1`) is literal arithmetic too once `N` is bound.
//
// The values below are computed by hand from that rule:
//   a = (3 + 4) as u8          7
//   b = (1 + 2) as u8          3
//   c = ((2 * 3) - 1) as u4    5
//   d = (3 + 4) as u16         7
//   e = (0 - 3) as i8          -3 = 0xFD = 253
//   f = (2 - 5) as i4          -3 = 0xD = 13
//   g = (7 / 2) as u4          3 (division toward zero)
//   h = (100 * 2) as u8        200
//   n = (N + 1) as u8, N = 5   6
//   s = (3 + 4) as u8 + x      7 + 10 = 17 (x = 10)
//   q = (8 - 1) as u4 in comb  7
//   r = (2 + 3) as u8 on clk   5

module LiteralCast<const N : u8> {
    out n : u8
    n = (N + 1) as u8
}

module LiteralArithCast {
    in  clk : clock
    in  x   : u8
    out a   : u8
    out b   : u8
    out c   : u4
    out d   : u16
    out e   : u8
    out f   : u4
    out g   : u4
    out h   : u8
    out n   : u8
    out s   : u8
    out q   : u4
    out rl  : u8
    reg r   : u8 = 0

    a = (3 + 4) as u8
    b = (1 + 2) as u8
    c = ((2 * 3) - 1) as u4
    d = (3 + 4) as u16
    e = (0 - 3) as i8 as u8
    f = (2 - 5) as i4 as u4
    g = (7 / 2) as u4
    h = (100 * 2) as u8
    let lc = LiteralCast<5> { }
    n = lc.n
    s = (3 + 4) as u8 + x
    comb {
        q = (8 - 1) as u4
    }
    on clk {
        r <= (2 + 3) as u8
    }
    rl = r
}

test "a cast of literal arithmetic takes its value at the target width" {
    let dut = LiteralArithCast { };
    dut.x = 10;
    step(2);
    assert_eq(dut.a, 7);
    assert_eq(dut.b, 3);
    assert_eq(dut.c, 5);
    assert_eq(dut.d, 7);
    assert_eq(dut.e, 253);
    assert_eq(dut.f, 13);
    assert_eq(dut.g, 3);
    assert_eq(dut.h, 200);
    assert_eq(dut.n, 6);
    assert_eq(dut.s, 17);
    assert_eq(dut.q, 7);
    assert_eq(dut.rl, 5);
}
