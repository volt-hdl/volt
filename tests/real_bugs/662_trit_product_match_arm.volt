//~ W2017
// #662: an arm of a match expression written into a wider target computed
// a Trit product at the target width, while the same product as an arm of
// an if expression wraps in its own iN. `match sel { true => t * w, _ => 0 }`
// into i12 with t = -1, w = -128 gave +128; the if form gives -128 (3968).
// The root form of a match expression is a `case` (ADR-0083), whose arms
// the SV emitter wrote as root assignments and so pushed the product to
// the target (ADR-0041); the if form isolates it (ADR-0106 sec. 6).
// Right answer: ADR-0145 Decision 8, a Trit product as a selected arm
// wraps in its own iN; ADR-0177: the arm of a match expression follows the
// rule of the arm of an if expression (type-inference.md sec. 3.9, "its
// width behaviour does not diverge"), and ordinary arithmetic in an arm is
// still pushed to the target (sec. 4, sec. 5). Fixed in the pull request
// that closes #662.

enum E { A, B }

module Scale<const S : Trit> {
    in  w   : i8
    in  sel : bool
    out y   : i12
    y = match sel { true => S * w, _ => 0 }
}

module TritProductMatchArm {
    in  clk : clock
    in  tp  : bool
    in  tn  : bool
    in  vp  : bool
    in  w   : i8
    in  z   : i2
    in  sel : bool
    in  k   : u2
    in  ea  : bool
    in  a   : u8
    in  b   : u8
    out if_w   : i12
    out m_w    : i12
    out m_z    : i12
    out m_gen  : i12
    out m_enum : i12
    out m_int  : i12
    out m_comb : i12
    out m_cl   : i12
    out m_let  : i12
    out m_on   : i12
    out m_negw : i12
    out m_sub  : u12

    let t : Trit = if tp { 1 } else if tn { -1 } else { 0 }
    let v : Trit = if vp { 1 } else { 0 }
    let e : E = if ea { E::A } else { E::B }

    if_w = if sel { t * w } else { 0 }
    m_w = match sel { true => t * w, _ => 0 }
    m_z = match sel { true => t * z, _ => 0 }
    let g = Scale<-1> { w: w, sel: sel }
    m_gen = g.y
    m_enum = match e { E::A => t * w, E::B => 0 }
    m_int = match k { 0 => t * w, 1 => w as i12, _ => 0 }
    comb {
        m_comb = match sel { true => t * w, _ => 0 }
    }
    comb {
        let q : i12 = match sel { true => t * w, _ => 0 }
        m_cl = q
    }
    let mq : i12 = match sel { true => t * w, _ => 0 }
    m_let = mq
    reg r : i12 = 0
    on clk {
        r <= match sel { true => t * w, _ => 0 }
    }
    m_on = r
    m_negw = match sel { true => -v * w, _ => 0 }
    m_sub = match sel { true => a - b, _ => 0 }
}

// Values by hand. `Trit * iN` is iN, the ternary MAC: +1 gives x, -1 gives
// -x, 0 gives 0 (type-inference.md sec. 3.3); as a selected arm it wraps in
// iN (ADR-0145 Decision 8) and widens by its sign. A port reads back its
// bit pattern: in i8, -128 is 128; in i2, -2 is 2; in i12, -128 is 0xf80 =
// 3968 and -2 is 0xffe = 4094.
test "a Trit product wraps in its own width as a match arm" {
    let dut = TritProductMatchArm { };
    dut.tp = false;
    dut.tn = true;
    dut.vp = true;
    dut.w = 128;
    dut.z = 2;
    dut.sel = true;
    dut.k = 0;
    dut.ea = true;
    dut.a = 0;
    dut.b = 1;
    step(2);
    // t = -1, w = -128: -1 * -128 = +128 wraps in i8 to -128: 3968, in
    // the if form and in every root form of the match form (assignment,
    // generic Trit constant, enum and integer scrutinee, comb, typed let in
    // comb and at module level, register). On main the match forms gave
    // +128.
    assert_eq(dut.if_w, 3968);
    assert_eq(dut.m_w, 3968);
    assert_eq(dut.m_gen, 3968);
    assert_eq(dut.m_enum, 3968);
    assert_eq(dut.m_int, 3968);
    assert_eq(dut.m_comb, 3968);
    assert_eq(dut.m_cl, 3968);
    assert_eq(dut.m_let, 3968);
    assert_eq(dut.m_on, 3968);
    // t = -1, z = -2: -1 * -2 = +2 does not fit i2 and wraps to -2: 4094.
    assert_eq(dut.m_z, 4094);
    // v = +1, -v = -1 (a Trit, sec. 3.4): -1 * -128 wraps to -128: 3968.
    assert_eq(dut.m_negw, 3968);
    // a - b is ordinary arithmetic: pushed to u12 (sec. 4, sec. 5,
    // ADR-0041), 0 - 1 = 4095. Computed in u9 it would be 511.
    assert_eq(dut.m_sub, 4095);
}

test "a product that fits is the same in every width" {
    let dut = TritProductMatchArm { };
    dut.tp = false;
    dut.tn = true;
    dut.vp = false;
    dut.w = 5;
    dut.z = 1;
    dut.sel = true;
    dut.k = 1;
    dut.ea = false;
    dut.a = 7;
    dut.b = 2;
    step(2);
    // t = -1, w = 5: -5 fits i8; in i12 0xffb = 4091.
    assert_eq(dut.if_w, 4091);
    assert_eq(dut.m_w, 4091);
    assert_eq(dut.m_comb, 4091);
    assert_eq(dut.m_on, 4091);
    // The generic constant is -1 whatever t is: -5, 4091.
    assert_eq(dut.m_gen, 4091);
    // t = -1, z = 1: -1 fits i2; in i12 0xfff = 4095.
    assert_eq(dut.m_z, 4095);
    // E::B selects 0; k = 1 selects w as i12 = 5.
    assert_eq(dut.m_enum, 0);
    assert_eq(dut.m_int, 5);
    // v = 0: -v * w = 0.
    assert_eq(dut.m_negw, 0);
    // 7 - 2 = 5.
    assert_eq(dut.m_sub, 5);
}

test "the zero arm" {
    let dut = TritProductMatchArm { };
    dut.tp = true;
    dut.tn = false;
    dut.vp = true;
    dut.w = 128;
    dut.z = 2;
    dut.sel = false;
    dut.k = 2;
    dut.ea = true;
    dut.a = 0;
    dut.b = 1;
    step(2);
    // sel = false and k = 2 select the arm 0.
    assert_eq(dut.if_w, 0);
    assert_eq(dut.m_w, 0);
    assert_eq(dut.m_z, 0);
    assert_eq(dut.m_gen, 0);
    assert_eq(dut.m_int, 0);
    assert_eq(dut.m_cl, 0);
    assert_eq(dut.m_let, 0);
    assert_eq(dut.m_on, 0);
    assert_eq(dut.m_negw, 0);
    assert_eq(dut.m_sub, 0);
    // E::A with t = +1: +1 * -128 = -128: 3968.
    assert_eq(dut.m_enum, 3968);
}
