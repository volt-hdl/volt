//~ PASS
// #697: in the body of a module-level `for` of a generic module, a `const
// S : Trit` was typed as an integer literal. The parser records the
// declared type of the parameter's literal when it clones the template
// (ADR-0148); the `for` expansion clones the body again for each iteration,
// and that second clone did not carry the record. So inside the loop `S *
// x` followed the rule of an integer product: in `Taps<2, 1>` with z : i2 =
// -2, `(-S * z) as i12` gave +2 inside the loop and -2 outside it.
// Right answer (type-inference.md sec. 3.2: a parameter declared `Trit` is
// a Trit wherever it is read; sec. 3.3, ADR-0145 Decision 8: `Trit * iN` is
// iN and wraps in iN as the operand of `as`). A module-level `for` is
// expanded into its iterations (ADR-0056); each iteration is the body
// with the loop variable's value, so S in the body is the S of the module.
// Fixed in the pull request that closes #697 (ADR-0176).

module Taps<const N : u32, const S : Trit> {
    in  z   : i2
    out o   : i12
    out ms  : [i12; 2]
    out ns  : [i12; 2]
    out ps  : [i4; 2]

    o = (-S * z) as i12
    for i in 0..N {
        ms[i] = (-S * z) as i12
    }
    for a in 0..N {
        for b in 0..1 {
            ns[a + b] = (-S * z) as i12
        }
    }
    // `S + 1` is the Trit sum i3 (sec. 3.3), not the integer literal 2 the
    // loop expansion folded it to; `S + 1 + z` (z : i2) is i4.
    for k in 0..N {
        ps[k] = S + 1 + z
    }
}

module Top {
    in  z  : i2
    out o  : i12
    out m0 : i12
    out m1 : i12
    out n0 : i12
    out n1 : i12
    out p0 : i4
    out q0 : i12

    let t = Taps<2, 1> { z: z }
    let u = Taps<2, -1> { z: z }
    o  = t.o
    m0 = t.ms[0]
    m1 = t.ms[1]
    n0 = t.ns[0]
    n1 = t.ns[1]
    p0 = t.ps[0]
    q0 = u.ms[0]
}

// Values by hand. An `in` port takes and an `out` port reads back the bit
// pattern: z = -2 is 2; -2 in i12 is 4094, +1 in i12 is 1.
test "inside the loop S is the Trit it is outside the loop" {
    let dut = Top { };
    dut.z = 2;
    step(1);
    // S = +1, -S = -1: -z = +2 does not fit in i2 and wraps to -2, the
    // operand of `as`. The integer rule gave +2 inside the loops.
    assert_eq(dut.o, 4094);
    assert_eq(dut.m0, 4094);
    assert_eq(dut.m1, 4094);
    assert_eq(dut.n0, 4094);
    assert_eq(dut.n1, 4094);
    // S + 1 = 2, 2 + z = 2 + (-2) = 0.
    assert_eq(dut.p0, 0);
    // S = -1, -S = +1: z = -2.
    assert_eq(dut.q0, 4094);
}

test "away from the corner the sign follows S" {
    let dut = Top { };
    dut.z = 1;
    step(1);
    // S = +1: -S * z = -1 (4095 in i12). S + 1 + z = 3.
    assert_eq(dut.o, 4095);
    assert_eq(dut.m0, 4095);
    assert_eq(dut.m1, 4095);
    assert_eq(dut.n0, 4095);
    assert_eq(dut.n1, 4095);
    assert_eq(dut.p0, 3);
    // S = -1: -S * z = 1.
    assert_eq(dut.q0, 1);
}
