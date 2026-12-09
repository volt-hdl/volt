//~ PASS
// #634: a widening `as` of an enum-valued `match` or `if` with three or
// more arms stopped `volt test`. The emitter wrote
// `8'(((s == 2'd0) ? E_A : (s == 2'd1) ? E_B : E_C))`; Verilator widened
// the outer `?:` to the cast width and reported WIDTHEXPAND for the enum
// constants of the inner one (a fatal warning, exit 3). The value was
// right, the failure loud: the issue is not a silent wrong result. Right
// answer: the enum code is zero-extended (ADR-0074 Karar 3, rule 5),
// codes in declaration order from 0 (ADR-0074 Karar 2). Fixed by the pull
// request that closes #634.

enum E { A, B, C }

module EnumCastThreeArms {
    in  s : u2
    in  c : bool
    in  d : bool
    out m : u8
    out i : u8

    m = (match s { 0 => E::A, 1 => E::B, _ => E::C }) as u8
    i = (if c { E::A } else if d { E::B } else { E::C }) as u8
}

// E: A = 0, B = 1, C = 2. s = 0 → A = 0; c → A = 0.
test "first arm" {
    let dut = EnumCastThreeArms { };
    dut.s = 0;
    dut.c = true;
    dut.d = false;
    step(1);
    assert_eq(dut.m, 0);
    assert_eq(dut.i, 0);
}

// s = 1 → B = 1; !c, d → B = 1.
test "middle arm" {
    let dut = EnumCastThreeArms { };
    dut.s = 1;
    dut.c = false;
    dut.d = true;
    step(1);
    assert_eq(dut.m, 1);
    assert_eq(dut.i, 1);
}

// s = 3 → `_` → C = 2; !c, !d → C = 2, zero-extended to eight bits.
test "last arm" {
    let dut = EnumCastThreeArms { };
    dut.s = 3;
    dut.c = false;
    dut.d = false;
    step(1);
    assert_eq(dut.m, 2);
    assert_eq(dut.i, 2);
}
