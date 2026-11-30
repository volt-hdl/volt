// Simulation tests for Buzzer (PwmCore<12, 2>), volt test
// examples/pwm/pwm_core_test.volt.
//
// Hand-computed expectations: with half = 4 the period is 2 * 4 - 1 = 7,
// so the counter runs 0 .. 7 (eight cycles). The loud channel's duty is
// half = 4: the tone is high while the counter is 0, 1, 2, 3; the soft
// channel's duty is 4 >> 2 = 1, high while the counter is 0. After step(k) the
// counter is k mod 8. A read sees the values of the last edge (inputs
// written after it take effect at the next step), so every check below
// follows a step.

use pwm::pwm_core::Buzzer;

test "loud: four cycles high out of eight" {
    let dut = Buzzer { };
    dut.enable = true;
    dut.loud = true;
    dut.half = 4;
    step(3);                         // counter 3
    assert_true(dut.tone);
    step(1);                         // counter 4
    assert_false(dut.tone);
    step(3);                         // counter 7
    assert_false(dut.tone);
    step(1);                         // counter 0: next period
    assert_true(dut.tone);
}

test "soft: one cycle high out of eight" {
    let dut = Buzzer { };
    dut.enable = true;
    dut.half = 4;
    step(1);                         // counter 1
    assert_false(dut.tone);
    step(6);                         // counter 7
    assert_false(dut.tone);
    step(1);                         // counter 0
    assert_true(dut.tone);
    step(1);                         // counter 1
    assert_false(dut.tone);
}

test "silent while disabled" {
    let dut = Buzzer { };
    dut.loud = true;
    dut.half = 4;
    for i in 0..10 {
        assert_false(dut.tone);
        step(1);
    }
}
