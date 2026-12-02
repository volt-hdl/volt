//~ PASS
// #495: a Volt module with a clock output port could not be instantiated.
// The generator read every clock port as an input: the module's header said
// `input logic co` while its body assigned `co = ci` (an assignment to an
// input), the instance asked for a value for `co` (E4011 "input port 'co' of
// instance 'cp' is not bound"), and the module's own constraint file wrote
// `create_clock` on the output `co`. An extern clock buffer with the same
// ports was instantiated without a diagnostic. ADR-0150 rule 2 gives the
// clock output of an instance, extern or Volt module, the domain of what
// its annotation names; ADR-0159: the port is an SV output, the instance
// binds it to the wire `cp_co`, and the testbench drives the input clocks
// only. Fixed by the pull request that closes #495.
domain A { clock = posedge, reset = sync active_high, frequency = 100.mhz }

module ClkPass {
    in  ci : clock @A
    in  d  : u8 @A
    out co : clock @ci
    out q  : u8 @A
    co = ci
    reg r : u8 = 0
    on co { r <= d }
    q = r
}

module Ticker {
    in  clk : clock @A
    out q   : u8 @A
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}

module Top {
    in  a_clk : clock @A
    in  d     : u8 @A
    out q     : u8 @A
    out n     : u8 @A
    let cp = ClkPass { ci: a_clk, d: d }
    let c  = Ticker { clk: cp.co }
    q = cp.q
    n = c.q
}

test "a counter on the clock output of a Volt module counts" {
    let dut = Top { };
    dut.d = 7;
    step(5);
    // co = ci: every rising edge of a_clk is a rising edge of cp.co. The
    // reset is applied before the test body, so the counter starts at 0
    // and adds one on each of the five edges: 5. ClkPass loads d on co: 7.
    assert_eq(dut.n, 5);
    assert_eq(dut.q, 7);
}
