// #667, ADR-0177 Decision 1: in an arm of an if or match expression written
// into a wider target, ordinary arithmetic is pushed to the target
// (type-inference.md sec. 4 and 5, ADR-0041); a Trit product wraps in its
// own iN (Decision 2, ADR-0145 Decision 8). An if expression that is an
// operand, a cast source or an untyped let is not written into a target:
// it keeps its natural width.

module Pass {
    in  p : u12
    out q : u12
    q = p
}

module IfArmPushForms {
    in  a   : u8
    in  b   : u8
    in  e4  : u4
    in  h   : u8
    in  k   : u3
    in  n   : u8
    in  w   : i8
    in  tn  : bool
    in  sel : bool
    in  s2  : bool
    in  m   : u2
    out nest   : u12
    out elif   : u12
    out late   : u12
    out m_if   : u12
    out if_m   : u12
    out port   : u12
    out mixed  : u12
    out narrow : u8
    out trit   : i12
    out shl    : u12
    out opnd   : u12
    out cast   : u12
    out ulet   : u12
    out keep_c : u12
    out keep_l : u12

    let t : Trit = if tn { -1 } else { 0 }

    nest = if sel { if s2 { a - b } else { 0 } } else { 0 }
    elif = if !sel { 0 } else if s2 { a - b } else { 1 }
    late = if !sel { 0 } else { a - b }
    m_if = match m { 0 => if sel { a - b } else { 0 }, _ => 0 }
    if_m = if sel { match m { 0 => a - b, _ => 0 } } else { 0 }
    let child = Pass { p: if sel { a - b } else { 0 } }
    port = child.q
    mixed = if sel { a - b } else { e4 }
    narrow = if sel { a - b } else { 0 }
    trit = if sel { t * w } else { 0 }
    shl = if sel { h << k } else { 0 }
    opnd = (if sel { a - b } else { 0 }) + n
    cast = (if sel { a - b } else { 0 }) as u12
    let free = if sel { a - b } else { 0 }
    ulet = free
    keep_c = if sel { (a - b) as u9 } else { 0 }
    let d : u9 = a - b
    keep_l = if sel { d } else { 0 }
}

// a = 0, b = 1: an arm `a - b` pushed to u12 is -1 modulo 2^12 = 4095 in
// a nested if, an else-if chain, the else arm, an if arm of a match, a
// match arm of an if, a port binding and next to a narrower arm (e4 : u4
// widens to u12). Into u8 (narrower than the natural u9) it is pushed to
// u8: 255. A Trit product arm wraps in i8: t = -1, w = -128 gives
// -1 * -128 = +128, which wraps to -128, 0xf80 = 3968 in i12 (a port
// reads back its bit pattern; -128 in i8 is written 128). A shift is not
// arithmetic: `h << k` is u8, 255 << 4 = 0xf0 = 240. An if expression as
// an operand of `+`, as the source of `as` or as an untyped let is
// synthesized at its natural width u9: 0 - 1 = 511, and 511 + 0 = 511.
// The value at the natural width is written explicitly as the arm
// `(a - b) as u9` or through a typed let `d : u9`: 511, widened to u12.
test "if arms are pushed to the target" {
    let dut = IfArmPushForms { };
    dut.a = 0;
    dut.b = 1;
    dut.e4 = 3;
    dut.h = 255;
    dut.k = 4;
    dut.n = 0;
    dut.w = 128;
    dut.tn = true;
    dut.sel = true;
    dut.s2 = true;
    dut.m = 0;
    step(1);
    assert_eq(dut.nest, 4095);
    assert_eq(dut.elif, 4095);
    assert_eq(dut.late, 4095);
    assert_eq(dut.m_if, 4095);
    assert_eq(dut.if_m, 4095);
    assert_eq(dut.port, 4095);
    assert_eq(dut.mixed, 4095);
    assert_eq(dut.narrow, 255);
    assert_eq(dut.trit, 3968);
    assert_eq(dut.shl, 240);
    assert_eq(dut.opnd, 511);
    assert_eq(dut.cast, 511);
    assert_eq(dut.ulet, 511);
    assert_eq(dut.keep_c, 511);
    assert_eq(dut.keep_l, 511);
}
