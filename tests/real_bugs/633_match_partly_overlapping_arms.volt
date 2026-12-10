//~ PASS
// #633: a later `match` arm that repeats part of an earlier arm's values
// stopped `volt test`. The emitter wrote `2'd0: y = 1; 2'd0, 2'd1: y = 2;`
// (and `E_A: ..; E_A, E_B: ..` for an enum); Verilator -Wall reported
// CASEOVERLAP (a fatal warning, exit 3). The value was right, the failure
// loud: the issue is not a silent wrong result. Right answer: the earliest
// arm that matches wins, an arm with a value no earlier arm named is live
// and gets no warning (ADR-0075 §5, sv-mapping.md §19.1). Fixed by the
// pull request that closes #633.

enum E { A, B, C }

module MatchOverlap {
    in  s : u2
    in  e : E
    out y : u8
    out z : u8

    y = match s { 0 => 1, 0 | 1 => 2, _ => 3 }
    z = match e { E::A => 1, E::A | E::B => 2, E::C => 3 }
}

// E: A = 0, B = 1, C = 2. s = 0 → the arm `0` is written earlier → 1;
// e = A → the arm `E::A` is written earlier → 1.
test "the earlier arm takes the shared value" {
    let dut = MatchOverlap { };
    dut.s = 0;
    dut.e = E::A;
    step(1);
    assert_eq(dut.y, 1);
    assert_eq(dut.z, 1);
}

// s = 1 → `0 | 1` names 1 alone → 2; e = B → `E::A | E::B` names B alone → 2.
test "the later arm keeps its own value" {
    let dut = MatchOverlap { };
    dut.s = 1;
    dut.e = E::B;
    step(1);
    assert_eq(dut.y, 2);
    assert_eq(dut.z, 2);
}

// s = 2 → `_` → 3; e = C → `E::C` → 3.
test "the last arms" {
    let dut = MatchOverlap { };
    dut.s = 2;
    dut.e = E::C;
    step(1);
    assert_eq(dut.y, 3);
    assert_eq(dut.z, 3);
}
