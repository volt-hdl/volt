//~ PASS
// #667: an arm of an if expression written into a wider target computed
// ordinary arithmetic at its own natural width, not at the target's.
// `if sel { a - b } else { 0 }` (a, b : u8) into u12 with a = 0, b = 1 gave
// 511; the match form and the root assignment `a - b` give 4095. The SV
// emitter isolated the whole if expression at its natural width u9
// (`12'($unsigned(sel ? (9'(a) - 9'(b)) : 9'd0))`), so the arm was not
// pushed. Right answer: type-inference.md sec. 4, check mode pushes the
// expected type into both branches of an if expression, and sec. 5
// (ADR-0041) computes a pushed `a - b` at the target's width; ADR-0177
// Decision 1 (maintainer decision 2026-12-12). Fixed in the pull request
// that closes #667.

module IfArmPush {
    in  clk : clock
    in  a   : u8
    in  b   : u8
    in  sel : bool
    out y      : u12
    out y_lit  : u12
    out y_let  : u12
    out y_comb : u12
    out y_clet : u12
    out y_reg  : u12
    out z      : u12

    y = if sel { a - b } else { 0 }
    y_lit = if sel { a - 1 } else { 0 }
    let q : u12 = if sel { a - b } else { 0 }
    y_let = q
    comb {
        y_comb = if sel { a - b } else { 0 }
    }
    comb {
        let p : u12 = if sel { a - b } else { 0 }
        y_clet = p
    }
    reg r : u12 = 0
    on clk {
        r <= if sel { a - b } else { 0 }
    }
    y_reg = r
    z = match sel { true => a - b, _ => 0 }
}

// a = 0, b = 1: pushed to u12, 0 - 1 is -1 modulo 2^12 = 4095 in every
// form (at the natural width u9 it was 511). `a - 1` is the same
// subtraction with a literal. The register takes the value at the first
// clock edge of `step(2)`.
test "an if arm is computed at the target width" {
    let dut = IfArmPush { };
    dut.a = 0;
    dut.b = 1;
    dut.sel = true;
    step(2);
    assert_eq(dut.y, 4095);
    assert_eq(dut.y_lit, 4095);
    assert_eq(dut.y_let, 4095);
    assert_eq(dut.y_comb, 4095);
    assert_eq(dut.y_clet, 4095);
    assert_eq(dut.y_reg, 4095);
    assert_eq(dut.z, 4095);
}

// a = 200, b = 55: 145 fits both widths; a = 0, b = 0 is the zero corner;
// sel = false selects the literal 0.
test "an if arm without a wrap keeps its value" {
    let dut = IfArmPush { };
    dut.a = 200;
    dut.b = 55;
    dut.sel = true;
    step(2);
    assert_eq(dut.y, 145);
    assert_eq(dut.y_lit, 199);
    assert_eq(dut.y_reg, 145);
    dut.a = 0;
    dut.b = 0;
    step(2);
    assert_eq(dut.y, 0);
    assert_eq(dut.y_lit, 4095);
    dut.sel = false;
    step(2);
    assert_eq(dut.y, 0);
    assert_eq(dut.y_lit, 0);
    assert_eq(dut.y_reg, 0);
}
