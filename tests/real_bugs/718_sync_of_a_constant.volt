//~ W3003
// #718: a constant as the source of `sync()` was written into the
// generated SystemVerilog by its name (`sync_K_stage0 <= K;`), a name that
// is declared nowhere: exit code 0, and Verilator rejected the file. The
// `let s = sync3(K3, clk)` form was refused with a wrong E2005. A scalar
// constant is not declared in SystemVerilog; where it is used it is
// written as its value at the width of its declared type (sv-mapping.md
// 10, "Skaler const"). A constant belongs to no clock domain and agrees
// with every one (domain-inference.md), so the source is accepted and has
// no capture register. Fixed by the pull request that closes #718.
enum Mode : bits<2> { Off = 0, Slow = 1, Fast = 2 }

const K : bool = true
const K3 : bool = true
const LEVEL : Mode = Mode::Fast

module M {
    in  clk   : clock
    in  rst   : reset
    out now   : bool
    out two   : bool
    out three : bool
    out level : Mode
    let s = sync3(K3, clk)
    now = K
    two = sync(K, clk)
    three = s
    level = sync(LEVEL, clk)
}

// The stages of a synchronizer are registers with the reset value 0: the
// output is 0 until the constant has passed through them, it is not the
// constant from the start. The release of `rst` passes the module's reset
// synchronizer, two edges; from the third edge on the
// stages see no reset. `sync` has two stages, so its output is the
// constant after edge 4, `sync3` after edge 5. `now` has no register.
test "the constant arrives after the stages" {
    let dut = M { };
    dut.rst = true;
    step(4);
    assert_eq(dut.now, 1);
    assert_eq(dut.two, 0);
    assert_eq(dut.three, 0);
    assert_eq(dut.level, Mode::Off);
    dut.rst = false;
    step(3);
    assert_eq(dut.two, 0);
    assert_eq(dut.level, Mode::Off);
    step(1);
    assert_eq(dut.two, 1);
    assert_eq(dut.level, Mode::Fast);
    assert_eq(dut.three, 0);
    step(1);
    assert_eq(dut.three, 1);
    step(5);
    assert_eq(dut.two, 1);
    assert_eq(dut.three, 1);
    assert_eq(dut.level, Mode::Fast);
}
