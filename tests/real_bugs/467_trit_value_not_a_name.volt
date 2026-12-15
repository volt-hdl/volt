//~ PASS
// #467: the SystemVerilog generator recognized a Trit value from the shape
// of the expression. A value it did not recognize (an output of an
// instance, an output of a built-in primitive, the result of `as Trit`, a
// field of a struct constant) was taken for a two-bit integer: `-(E * x)`
// with `x : i8` was written 8 bits wide, and for x = -128 the generated
// hardware gave -128 where the source says +128, with no diagnostic.
// `Trit * iN` is an `iN` (type-inference.md, section 3.3) and wraps
// (ADR-0145); the negation of an `iN` is an `i(N+1)` (section 3.4), so the
// untyped `let` is an i9. The type checker knows that `E` is a Trit; the
// generator now reads that answer from the checked-types table instead of
// guessing it from the syntax (ADR-0178).
// Fixed by the pull request that closes #467.
struct W {
    t  : Trit
    ok : bool
}

const KW : W = W { t: -1, ok: true }

module C {
    in  a : Trit
    out t : Trit
    t = a
}

module M {
    in  clk : clock
    in  tp  : bool
    in  tn  : bool
    in  x   : i8
    out m_inst   : i9
    out m_cast   : i9
    out m_kfield : i9
    out m_prim   : i9

    let t : Trit = if tp { 1 } else if tn { -1 } else { 0 }
    let c = C { a: t }
    let sr = ShiftRegister<Trit, 2> { clk: clk, shift_en: true, data_in: t }

    let q_inst = -(c.t * x)
    m_inst = q_inst
    let q_cast = -((t as Trit) * x)
    m_cast = q_cast
    let q_kfield = -(KW.t * x)
    m_kfield = q_kfield
    let q_prim = -(sr.data_out * x)
    m_prim = q_prim
}

// x = -128 (bit pattern 128). t = +1: `t * x` is an i8, -128; its negation
// is an i9, +128 (bit pattern 128; at 8 bits the negation wraps to -128,
// which reads 384 as an i9). KW.t = -1: -1 * -128 = +128 wraps to -128 in
// the i8; the negation is +128 again. The shift register holds t after two
// edges; four steps are enough.
test "plus one times the smallest i8" {
    let dut = M { };
    dut.tp = true;
    dut.tn = false;
    dut.x = 128;
    step(4);
    assert_eq(dut.m_inst, 128);
    assert_eq(dut.m_cast, 128);
    assert_eq(dut.m_kfield, 128);
    assert_eq(dut.m_prim, 128);
}

// t = -1: `t * x` = +128 wraps to -128 in the i8; the negation is +128.
test "minus one times the smallest i8" {
    let dut = M { };
    dut.tp = false;
    dut.tn = true;
    dut.x = 128;
    step(4);
    assert_eq(dut.m_inst, 128);
    assert_eq(dut.m_cast, 128);
    assert_eq(dut.m_kfield, 128);
    assert_eq(dut.m_prim, 128);
}

// t = -1, x = 5: `t * x` = -5, the negation is +5. KW.t = -1 gives the same.
// t = 0: the product is 0 and so is its negation; KW.t does not follow t.
test "ordinary values" {
    let dut = M { };
    dut.tp = false;
    dut.tn = true;
    dut.x = 5;
    step(4);
    assert_eq(dut.m_inst, 5);
    assert_eq(dut.m_cast, 5);
    assert_eq(dut.m_kfield, 5);
    assert_eq(dut.m_prim, 5);
    dut.tn = false;
    step(4);
    assert_eq(dut.m_inst, 0);
    assert_eq(dut.m_cast, 0);
    assert_eq(dut.m_kfield, 5);
    assert_eq(dut.m_prim, 0);
}
