//~ PASS
// #600: a field of a struct const computed from another const was written
// into the generated SystemVerilog as its expression, at the width of each
// place that used it, not as its value. With `A = 255`, `Q.a` is
// `(A + 1) / 2`: `y = Q.a` on a u8 output became
// `assign y = (8'd255 + 8'd1) / 8'd2;`, which is 0, and so did the reset
// value and the struct port; a u16 output, an index and a comparison got
// 128. One constant had two values in the hardware, with no diagnostic.
// Right answer: constant evaluation keeps intermediate values exact
// (const-eval.md section 4, ADR-0167 decision 1), so `Q.a` is 128, which
// fits u8; a field of a const is written with that value at its declared
// type, as a scalar const is, in every place that uses it. Fixed by the
// pull request that closes #600.

struct P {
    a : u8
}

const A : u8 = 255
const Q : P = P { a: (A + 1) / 2 }

module Child {
    in  p : P
    out y : u8

    y = p.a
}

module StructConstField {
    in  clk  : clock
    in  x    : u64
    out y8   : u8
    out y16  : u16
    out yr   : u8
    out yp   : u8
    out hit  : bool
    out same : bool

    reg g : u8 = Q.a
    on clk { g <= g }

    let c = Child { p: Q }
    let w : uint<200> = (x as uint<200>) << 100

    y8 = Q.a
    y16 = Q.a
    yr = g
    yp = c.y
    hit = w[Q.a]
    same = Q.a == 128
}

// Q.a = (255 + 1) / 2 = 128, computed exactly; every use reads 128. x = 2^28
// puts the one set bit of w at 28 + 100 = 128, so w[Q.a] is true. The
// register never changes, so it keeps its reset value.
test "every use of a computed field reads its value" {
    let dut = StructConstField { };
    dut.x = 268435456; // 2^28
    reset();
    step(1);
    assert_eq(dut.y8, 128);
    assert_eq(dut.y16, 128);
    assert_eq(dut.yr, 128);
    assert_eq(dut.yp, 128);
    assert_eq(dut.hit, true);
    assert_eq(dut.same, true);
}
