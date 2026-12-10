// #631 (ADR-0172): the shift register of the issue, written as the issue's
// workaround says: the loop starts at 1, so no iteration reads r[-1]
// (tests/ui/fail/6311 is the form that starts at 0). On each rising edge
// r[0] takes d and r[i] takes the old r[i - 1] for i = 1, 2, 3
// (non-blocking, ADR-0041); q is r[3]. A value of d appears at q on the
// fourth edge after it was applied.

module BlockForShiftRegister {
    in  clk : clock
    in  d   : bool
    out q   : bool

    reg r : bits<4> = 0 as bits<4>

    on clk {
        r[0] <= d
        for i in 1..4 { r[i] <= r[i - 1] }
    }

    q = r[3]
}

// d = true for one edge, then false. After edge 1 r = 0001, edge 2 0010,
// edge 3 0100, edge 4 1000: q is false after edges 1..3 and true after
// edge 4; after edge 5 r = 0000 and q is false again.
test "a one-edge pulse reaches q on the fourth edge" {
    let dut = BlockForShiftRegister { };
    dut.d = true;
    step(1);
    dut.d = false;
    assert_eq(dut.q, false);
    step(1);
    assert_eq(dut.q, false);
    step(1);
    assert_eq(dut.q, false);
    step(1);
    assert_eq(dut.q, true);
    step(1);
    assert_eq(dut.q, false);
}
