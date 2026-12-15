//~ PASS
// #135: an array literal written to a packed array was emitted as an
// assignment pattern. An array port, an array `wire` and an array field of
// a struct are packed vectors with element 0 in the low bits (ADR-0056,
// `xs[W*i +: W]`), but SystemVerilog fills a pattern on a packed vector
// from its top bit, one bit for each item: with `led : [bool; 4]`,
// `led = [true, false, false, false]` set led[3] instead of led[0], with no
// diagnostic. With elements wider than one bit Verilator refused the
// pattern ("Assignment pattern missed initializing elements"). Fixed by the
// pull request that closes #135: the literal is written as a concatenation
// with element 0 in the low bits, the repeat form as a replication
// (ADR-0179).
struct Bytes {
    tag : u4
    v   : [u8; 2]
}

module Pick {
    in  v  : [u8; 3]
    in  f  : [bool; 3]
    in  s  : Bytes
    out v0 : u8
    out v2 : u8
    out f0 : bool
    out f2 : bool
    out sv : [u8; 2]
    v0 = v[0]
    v2 = v[2]
    f0 = f[0]
    f2 = f[2]
    sv = s.v
}

module M {
    in  a    : u8
    in  b    : u8
    in  x    : bool
    in  c    : bool
    out led  : [bool; 4]
    out led0 : bool
    out led3 : bool
    out all  : [bool; 4]
    out w0   : u8
    out w1   : u8
    out w2   : u8
    out r0   : u8
    out r2   : u8
    out m0   : u8
    out m1   : u8
    out v0   : u8
    out v2   : u8
    out f0   : bool
    out f2   : bool
    out sv   : [u8; 2]

    wire w : [u8; 3]
    wire r : [u8; 3]
    wire m : [u8; 2]
    let p = Pick {
        v: [a, b, b],
        f: [x, c, c],
        s: Bytes { tag: 9, v: if c { [a, b] } else { [b, a] } },
    }

    led = [true, false, false, false]
    all = [x; 4]
    w   = [a, b, a << 1]
    r   = [a; 3]
    comb {
        m = match c { true => [a, b], _ => [b, a] }
    }

    led0 = led[0]
    led3 = led[3]
    w0 = w[0]
    w1 = w[1]
    w2 = w[2]
    r0 = r[0]
    r2 = r[2]
    m0 = m[0]
    m1 = m[1]
    v0 = p.v0
    v2 = p.v2
    f0 = p.f0
    f2 = p.f2
    sv = p.sv
}

// a = 0xA5 = 165, b = 0x3C = 60, x = 1, c = 0. Element i of a literal is
// its item i: `led` has element 0 set (the vector reads 0001 = 1), the
// repeat form sets every element (1111 = 15). `a << 1` is a u8: 0x4A = 74.
// With c low the conditional literals take the other arm, `[b, a]`; `sv`
// is read whole, so b = 0x3C is its low byte: 0xA53C.
test "element order, c low" {
    let dut = M { };
    dut.a = 0xA5;
    dut.b = 0x3C;
    dut.x = true;
    dut.c = false;
    step(1);
    assert_eq(dut.led, 1);
    assert_eq(dut.led0, 1);
    assert_eq(dut.led3, 0);
    assert_eq(dut.all, 15);
    assert_eq(dut.w0, 165);
    assert_eq(dut.w1, 60);
    assert_eq(dut.w2, 74);
    assert_eq(dut.r0, 165);
    assert_eq(dut.r2, 165);
    assert_eq(dut.m0, 60);
    assert_eq(dut.m1, 165);
    assert_eq(dut.v0, 165);
    assert_eq(dut.v2, 60);
    assert_eq(dut.f0, 1);
    assert_eq(dut.f2, 0);
    assert_eq(dut.sv, 0xA53C);
}

// x = 0, c = 1: the arms `[a, b]`; `[x, c, c]` has element 0 clear and
// element 2 set; `[x; 4]` is 0.
test "element order, c high" {
    let dut = M { };
    dut.a = 0xA5;
    dut.b = 0x3C;
    dut.x = false;
    dut.c = true;
    step(1);
    assert_eq(dut.all, 0);
    assert_eq(dut.m0, 165);
    assert_eq(dut.m1, 60);
    assert_eq(dut.f0, 0);
    assert_eq(dut.f2, 1);
    assert_eq(dut.sv, 0x3CA5);
}
