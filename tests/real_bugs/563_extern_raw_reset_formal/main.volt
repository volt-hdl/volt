//~ PASS
// #563: `volt verify` started an extern bound to a raw reset port in a state
// not reached from reset. The formal harness assumed the output of the reset
// synchronizer that Volt generates for the raw port asserted at the start
// (`initial assume (rst_sync_clk_stage1)`, F4b), but the extern gets the raw
// port as it is (ADR-0071, ADR-0103) and the synchronizer's flops start free,
// so the solver could begin with `rst` never asserted and `q` at 3:
// `volt verify --mode cover` reported the cover below verified (0.1.12: exit
// 0), and `invariant: q != 3` failed on this correct counter. By hand: reset
// sets `q` to 0 and `q` only increments while `q < 2`, so after reset `q` is
// 0, 1 or 2 and `q == 3` is unreachable at any depth; a user cover that is not
// reached is E5001, exit 6 (ADR-0086). ADR-0163 (extends ADR-0086, F4b): the
// harness holds a raw reset port that goes to an instance asserted until the
// first edge of each clock it feeds. Fixed by the pull request that closes
// #563; `crates/volt-driver/tests/verify_extern_reset_tests.rs` runs it with
// sby.
@source("cnt.sv")
extern module Cnt {
    in  clk : clock
    in  rst : reset(sync, active_high)
    out q   : u2
}

module Top {
    in  clk : clock
    in  rst : reset(sync, active_high)
    out q   : u2

    let c = Cnt { clk: clk, rst: rst }
    q = c.q

    cover: q == 3
}
