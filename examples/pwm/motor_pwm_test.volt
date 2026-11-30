// Simulation tests for MotorPwm (volt test examples/pwm/motor_pwm_test.volt),
// driven through its AXI4-Lite ports the way a CPU would (base 0x4001_0000).
//
// Bus timing (as in templates/mmio): a write with aw_valid and w_valid
// high is taken at the next edge, and the register holds the new value
// after it; the slave takes the response (b_valid, b_ready high) at the
// edge after that, so a write costs two steps here. A read with
// ar_valid high returns r_data and r_valid after one edge.
//
// Hand-computed expectations: while ctrl.enable is low the counter is
// held at 0. Enabling it at edge E gives counter = k mod (period + 1)
// after edge E + k. Phase A is high while the counter is below duty_a,
// phase B while it is below duty_b. status.periods counts the edges at
// which the counter leaves `period`: E + (period + 1), E + 2 (period + 1), ...

use pwm::motor_pwm::MotorPwm;

test "both phases are low after reset" {
    let dut = MotorPwm { };
    step(5);
    assert_false(dut.pwm_a);
    assert_false(dut.pwm_b);
}

test "period 10, duty 3 and 7" {
    let dut = MotorPwm { };
    dut.b_ready = true;
    dut.r_ready = true;
    dut.w_strb = 0xF;
    // period = 9: one PWM period is 10 cycles
    dut.aw_addr = 0x4001_0004;
    dut.w_data = 9;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(1);
    // duty_a = 3
    dut.aw_addr = 0x4001_0008;
    dut.w_data = 3;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(1);
    // duty_b = 7
    dut.aw_addr = 0x4001_000C;
    dut.w_data = 7;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(1);
    assert_false(dut.pwm_a);         // still disabled
    // ctrl.enable = 1 at edge E
    dut.aw_addr = 0x4001_0000;
    dut.w_data = 1;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);                         // E: counter 0
    dut.aw_valid = false;
    dut.w_valid = false;
    assert_true(dut.pwm_a);
    assert_true(dut.pwm_b);
    step(2);                         // counter 2
    assert_true(dut.pwm_a);
    step(1);                         // counter 3: A falls
    assert_false(dut.pwm_a);
    assert_true(dut.pwm_b);
    step(3);                         // counter 6
    assert_true(dut.pwm_b);
    step(1);                         // counter 7: B falls
    assert_false(dut.pwm_b);
    step(2);                         // counter 9, the last of the period
    assert_false(dut.pwm_a);
    step(1);                         // E + 10: counter 0, both rise
    assert_true(dut.pwm_a);
    assert_true(dut.pwm_b);
    // E + 25: the counter has left 9 at E + 10 and E + 20
    step(15);
    dut.ar_addr = 0x4001_0010;
    dut.ar_valid = true;
    step(1);
    dut.ar_valid = false;
    assert_true(dut.r_valid);
    assert_eq(dut.r_resp, 0);
    assert_eq(dut.r_data, 2);
}

test "duty 0 is always low, duty above the period always high" {
    let dut = MotorPwm { };
    dut.b_ready = true;
    dut.w_strb = 0xF;
    dut.aw_addr = 0x4001_0004;       // period = 4
    dut.w_data = 4;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(1);
    dut.aw_addr = 0x4001_000C;       // duty_b = 5 > period
    dut.w_data = 5;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(1);
    dut.aw_addr = 0x4001_0000;       // enable; duty_a stays 0
    dut.w_data = 1;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    for i in 0..12 {
        assert_false(dut.pwm_a);
        assert_true(dut.pwm_b);
        step(1);
    }
}

test "disabling stops both phases at once" {
    let dut = MotorPwm { };
    dut.b_ready = true;
    dut.w_strb = 0xF;
    dut.aw_addr = 0x4001_0004;       // period = 99
    dut.w_data = 99;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(1);
    dut.aw_addr = 0x4001_0008;       // duty_a = 50
    dut.w_data = 50;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(1);
    dut.aw_addr = 0x4001_0000;
    dut.w_data = 1;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(10);                        // counter 10
    assert_true(dut.pwm_a);
    dut.w_data = 0;                  // disable
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    assert_false(dut.pwm_a);
    assert_false(dut.pwm_b);
}
