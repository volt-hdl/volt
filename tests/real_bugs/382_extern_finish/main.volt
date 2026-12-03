//~ PASS
//~ FAILS trips_checker
// #382: a `$finish` in the SystemVerilog body of an extern module did not
// end a `volt test` test. Every test runs in its own Verilator context and
// the testbench did not look at `gotFinish()`: after the checker in `Chk`
// called `$finish`, the test went on, its assertions passed and it was
// reported `ok` (0.1.11: "3 passed; 0 failed", exit code 0, although the
// checker had found a value out of range). ADR-0162 (extends ADR-0130): a
// test the design ends with `$finish` fails, the rest of it does not run,
// and the next tests still run. Fixed by the pull request that closes
// #382. The values below are computed by hand: `q` is the register `r`,
// which takes `a` at each clock edge, so one `step(1)` after `dut.a = x`
// gives `q == x` (ADR-0033: a step is one full clock cycle).
@source("chk.sv")
extern module Chk {
    in  clk : clock
    in  v   : u8
}

module M {
    in  clk : clock
    in  a   : u8
    out q   : u8

    let c = Chk { clk: clk, v: a }
    reg r : u8 = 0
    on clk { r <= a }
    q = r
}

// 5 <= 100: the checker stays quiet; q takes 5 at the edge.
test "ok case" {
    let dut = M { };
    dut.a = 5;
    step(1);
    assert_eq(dut.q, 5);
}

// 200 > 100: the checker calls $finish at this edge. q is 200 (the value
// is right), but the simulation has ended: the test fails (ADR-0162).
test "trips checker" {
    let dut = M { };
    dut.a = 200;
    step(1);
    assert_eq(dut.q, 200);
}

// A new test has its own context: it runs and passes after the $finish.
test "after" {
    let dut = M { };
    dut.a = 7;
    step(1);
    assert_eq(dut.q, 7);
}
