// Simulation tests for ClockedTop (volt test examples/sample_link/clocked_top_test.volt).
//
// The test bench drives the one clock port, osc. The PLL model
// (rtl/clk_wiz_model.sv) makes core_clk = osc and io_clk = osc / 2, and
// raises locked after four osc edges. Edge numbers below count osc
// posedges from the start of the run: the bench holds rst_n low for
// edges 1 and 2 and, because rst_n is a raw reset, runs edges 3 and 4
// for the synchronizer release (ADR-0065) before the test body; a
// test's step(n) gives edges 5 .. n + 4.
//
// Hand-computed schedule (every number follows from the source):
//   - Reset release: Fabric's synchronizers (two stages) release the
//     board and core registers at edge 4, so they count from edge 5;
//     io_clk rises at the odd edges, its synchronizer releases at io
//     edge 5 and the Io registers run from edge 7.
//   - heartbeat: hb_r counts board edges from edge 5, so after step(n)
//     hb_r = n (mod 16) and led (bit 3) is high for 8 <= n <= 15.
//   - run and locked are captured at edge 5 and pass two core stages:
//     go is high after edge 7. Ramp sends at edges 8, 11, ..., 29 (one
//     sample per three edges, the scaler's rate): values 100, 600, ...,
//     3600 on channels 0, 1, 2, 3, 0, 1, 2, 3.
//   - Unity gain (cfg_gain 16): every value arrives unchanged. Sum of
//     the eight values = 8 * 100 + 500 * (0 + 1 + ... + 7) = 14800.
//   - The last frame is value 3600 = 0xE10 on channel 3: header byte
//     0x3E, then 0x10; after it tx_byte stays 0x10 (16).
//   - FrameTx needs three io edges (six osc edges) per frame, so the
//     eight frames end well before edge 100; `done` is high once the
//     ramp has sent all eight, the scaler is idle, the FIFO is empty and
//     FrameTx is idle.

use sample_link::clocked_top::ClockedTop;

test "heartbeat counts osc edges after the reset release" {
    let dut = ClockedTop { };
    step(7);                         // edge 11: hb_r = 7
    assert_false(dut.led);
    step(1);                         // edge 12: hb_r = 8
    assert_true(dut.led);
    step(7);                         // edge 19: hb_r = 15
    assert_true(dut.led);
    step(1);                         // edge 20: hb_r = 0 (wrapped)
    assert_false(dut.led);
}

test "nothing is sent while run is low" {
    let dut = ClockedTop { };
    dut.run = false;
    step(100);
    assert_eq(dut.frames, 0);
    assert_eq(dut.sum, 0);
    assert_false(dut.done);
    assert_false(dut.tx_valid);
}

test "a burst of eight samples crosses to the io clock intact" {
    let dut = ClockedTop { };
    dut.run = true;
    step(120);
    assert_eq(dut.frames, 8);
    assert_eq(dut.sum, 14800);
    assert_eq(dut.tx_byte, 16);      // value[7:0] of the last sample, 3600
    assert_false(dut.tx_valid);
    assert_true(dut.done);
}

test "frames are still in flight half way through the burst" {
    let dut = ClockedTop { };
    dut.run = true;
    step(20);                        // edge 24: six samples sent (8, 11, ..., 23)
    assert_false(dut.done);
    assert_true(dut.frames < 8);
    step(100);
    assert_eq(dut.frames, 8);
    assert_true(dut.done);
}

test "a late run still sends exactly one burst" {
    let dut = ClockedTop { };
    step(40);
    assert_eq(dut.frames, 0);
    dut.run = true;
    step(150);
    assert_eq(dut.frames, 8);
    assert_eq(dut.sum, 14800);
    dut.run = false;
    step(20);
    assert_eq(dut.frames, 8);        // the burst does not repeat
}
