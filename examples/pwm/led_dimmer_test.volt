// Simulation tests for LedDimmer (volt test examples/pwm/led_dimmer_test.volt),
// driven through its AXI4-Lite ports (base 0x4002_0000; bus timing as in
// motor_pwm_test.volt).
//
// Hand-computed expectations: the period is fixed at 254, so after the
// enabling edge E the counter is k mod 255 after edge E + k, and LED i is
// high while the counter is below its level. The level word packs led0
// in bits 7:0 up to led3 in bits 31:24 (the leading field of a register is
// its low bits): 0x00FF_8001 is led0 = 1, led1 = 128, led2 = 255, led3 = 0.
//
// `led` is read as one number, LED i in bit i: a test cannot index a
// DUT output yet (`dut.led[2]` is refused with a wrong argument count,
// no issue number yet: the pull request that added this example
// describes it).

use pwm::led_dimmer::LedDimmer;

test "levels 1, 128, 255 and 0 over one period" {
    let dut = LedDimmer { };
    dut.b_ready = true;
    dut.w_strb = 0xF;
    dut.aw_addr = 0x4002_0004;
    dut.w_data = 0x00FF_8001;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(1);
    assert_eq(dut.led, 0);           // levels set, still disabled
    dut.aw_addr = 0x4002_0000;
    dut.w_data = 1;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);                         // E: counter 0
    dut.aw_valid = false;
    dut.w_valid = false;
    assert_eq(dut.led, 0b0111);      // led0, led1, led2 high
    step(1);                         // counter 1: led0 (level 1) falls
    assert_eq(dut.led, 0b0110);
    step(126);                       // counter 127
    assert_eq(dut.led, 0b0110);
    step(1);                         // counter 128: led1 (level 128) falls
    assert_eq(dut.led, 0b0100);
    step(126);                       // counter 254, the last of the period
    assert_eq(dut.led, 0b0100);      // level 255 is above every counter value
    step(1);                         // E + 255: counter 0 again
    assert_eq(dut.led, 0b0111);
}

test "a byte write changes one level" {
    let dut = LedDimmer { };
    dut.b_ready = true;
    dut.aw_addr = 0x4002_0000;
    dut.w_strb = 0xF;
    dut.w_data = 1;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    step(1);                         // counter 1
    assert_eq(dut.led, 0);           // every level is 0
    dut.aw_addr = 0x4002_0004;
    dut.w_strb = 0x8;                // byte 3: led3
    dut.w_data = 0xC800_0000;        // led3 = 200
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);                         // counter 2
    dut.aw_valid = false;
    dut.w_valid = false;
    assert_eq(dut.led, 0b1000);      // led3 high; bytes 0-2 untouched, level 0
}
