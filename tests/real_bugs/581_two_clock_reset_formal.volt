//~ W3010
// #581: `volt verify` started the registers of a module with two clock ports
// outside reset. The task runs with `multiclock on`, where the clocks are free
// inputs; the harness assumed the reset of the clock at the top of the port
// list at time step 0 alone (`initial assume (rst)`, F4b). A synchronous reset
// acts on a clock edge, so the solver could release `rst` before `clk_b` had
// an edge and start `c` at 3: `volt verify --mode cover` reported the cover
// below verified (0.1.12: exit 0), and `invariant: q != 3` failed on this
// correct counter at cycle 2. By hand: reset sets `c` to 0 and `c`
// increments while `c != 2` and holds at 2, so from reset `q` is 0, 1 or 2 and `q == 3` is
// unreachable at any depth; a user cover that is not reached is E5001, exit 6
// (ADR-0086). W3010: `rst` is shared by the two clocks (ADR-0065). ADR-0166
// (extends ADR-0086 and ADR-0163, F4b): in a module with two or more clock
// ports the harness holds every reset asserted until each clock has had an
// edge. Fixed by the pull request that closes #581;
// `crates/volt-driver/tests/verify_multiclock_reset_tests.rs` runs it with sby.
domain A { clock = posedge, reset = sync active_high }
domain B { clock = posedge, reset = sync active_high }

module Top {
    in  clk_a : clock @A
    in  clk_b : clock @B
    in  d     : u2 @A
    out qa    : u2 @A
    out q     : u2 @B

    reg(clk_a) ra : u2 = 0
    reg(clk_b) c  : u2 = 0
    on clk_a {
        ra <= d
    }
    on clk_b {
        if c != 2 {
            c <= c + 1
        }
    }
    qa = ra
    q = c

    cover: q == 3
}
