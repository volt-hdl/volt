// Simulation tests for Scaler (volt test examples/sample_link/scaler_test.volt).
//
// Every expected value below is computed by hand from the source:
//   result = (value * gain) >> 4, saturated to 4095 when the product is
//   above 65535 (then clip is set).
// Timing after reset (the automatic reset is released before step 1):
// a sample presented with in_v before edge E is accepted at E,
// the product is captured at E+2 and the output is valid after E+3,
// for one cycle. `ready` is low from E to E+2.

use sample_link::scaler::{Sample, Scaler};

test "unity gain passes the value through in three edges" {
    let dut = Scaler { };
    assert_true(dut.ready);
    assert_true(dut.idle);
    dut.in_s = Sample { ch: 2, value: 1000 };
    dut.in_v = true;
    step(1);                         // E: accepted
    dut.in_v = false;
    assert_false(dut.ready);
    assert_false(dut.idle);
    step(2);                         // E+2: 1000 * 16 = 16000 captured
    assert_true(dut.ready);
    assert_false(dut.out_v);
    step(1);                         // E+3: 16000 >> 4 = 1000
    assert_true(dut.out_v);
    assert_eq(dut.out_s.value, 1000);
    assert_eq(dut.out_s.ch, 2);
    assert_false(dut.out_s.clip);
    step(1);
    assert_false(dut.out_v);         // valid for one cycle
    assert_true(dut.idle);
}

test "gain 2.0 doubles the value" {
    let dut = Scaler { };
    dut.cfg_gain = 32;               // Q4.4: 32 = 2.0
    dut.cfg_we = true;
    step(1);
    dut.cfg_we = false;
    dut.in_s = Sample { ch: 1, value: 1234 };
    dut.in_v = true;
    step(1);
    dut.in_v = false;
    step(3);                         // 1234 * 32 = 39488, >> 4 = 2468
    assert_true(dut.out_v);
    assert_eq(dut.out_s.value, 2468);
    assert_eq(dut.out_s.ch, 1);
    assert_false(dut.out_s.clip);
}

test "saturation starts above a product of 65535" {
    let dut = Scaler { };
    dut.cfg_gain = 255;
    dut.cfg_we = true;
    step(1);
    dut.cfg_we = false;
    // 257 * 255 = 65535: not above the limit, 65535 >> 4 = 4095, no clip
    dut.in_s = Sample { ch: 0, value: 257 };
    dut.in_v = true;
    step(1);
    dut.in_v = false;
    step(3);
    assert_true(dut.out_v);
    assert_eq(dut.out_s.value, 4095);
    assert_false(dut.out_s.clip);
    // 258 * 255 = 65790: above the limit, saturated to 4095 with clip
    dut.in_s = Sample { ch: 3, value: 258 };
    dut.in_v = true;
    step(1);
    dut.in_v = false;
    step(3);
    assert_true(dut.out_v);
    assert_eq(dut.out_s.value, 4095);
    assert_eq(dut.out_s.ch, 3);
    assert_true(dut.out_s.clip);
    // 256 * 255 = 65280, >> 4 = 4080
    dut.in_s = Sample { ch: 0, value: 256 };
    dut.in_v = true;
    step(1);
    dut.in_v = false;
    step(3);
    assert_eq(dut.out_s.value, 4080);
    assert_false(dut.out_s.clip);
}

test "back to back: one sample every three edges" {
    let dut = Scaler { };
    dut.in_v = true;
    dut.in_s = Sample { ch: 0, value: 10 };
    step(1);                         // accepted at edge 1
    dut.in_s = Sample { ch: 1, value: 20 };
    step(2);                         // edge 3: product of sample 1, ready again
    assert_true(dut.ready);
    step(1);                         // edge 4: sample 2 accepted, output 1 valid
    assert_true(dut.out_v);
    assert_eq(dut.out_s.value, 10);
    assert_eq(dut.out_s.ch, 0);
    dut.in_v = false;
    step(3);                         // edge 7: output 2 valid
    assert_true(dut.out_v);
    assert_eq(dut.out_s.value, 20);
    assert_eq(dut.out_s.ch, 1);
}

test "peak keeps the largest output" {
    let dut = Scaler { };
    dut.in_s = Sample { ch: 0, value: 1000 };
    dut.in_v = true;
    step(1);
    dut.in_v = false;
    step(4);                         // output 1000 valid after edge 4, peak after 5
    assert_eq(dut.peak.value, 1000);
    dut.in_s = Sample { ch: 2, value: 3000 };
    dut.in_v = true;
    step(1);
    dut.in_v = false;
    step(4);
    assert_eq(dut.peak.value, 3000);
    assert_eq(dut.peak.ch, 2);
    dut.in_s = Sample { ch: 1, value: 2000 };
    dut.in_v = true;
    step(1);
    dut.in_v = false;
    step(4);
    assert_eq(dut.peak.value, 3000);  // 2000 is smaller: unchanged
    assert_eq(dut.peak.ch, 2);
    assert_false(dut.peak.clip);
}
