// Motor PWM: two 16-bit PWM phases behind an AXI4-Lite register block
// (PwmCore<16, 2>, see pwm_core.volt).
//
//   0x00 ctrl     enable (bit 0)
//   0x04 period   cycles - 1 of one PWM period (bits 15:0)
//   0x08 duty_a   high cycles of phase A
//   0x0C duty_b   high cycles of phase B
//   0x10 status   completed periods since reset (ReadOnly, bits 15:0)
//
//   volt build --emit=c,rust,regmap examples/pwm/motor_pwm.volt
//
// writes build/sw/motor_pwm.h, motor_pwm.rs and motor_pwm.json.

package pwm::motor_pwm;

use pwm::pwm_core::{PwmCore, Sys};

/// Two-phase motor PWM with a 16-bit counter.
@mmio(base = 0x4001_0000, bus = AXI4Lite)
pub module MotorPwm {
    in  clk   : clock @Sys
    out pwm_a : bool
    out pwm_b : bool

    /// Bit 0 starts the counter; clearing it stops both phases low.
    @reg(offset = 0x00, access = ReadWrite)
    ctrl : { enable : bool, @reserved : bits<31> }

    /// Last counter value of a period: a period is cycles + 1 clocks.
    @reg(offset = 0x04, access = ReadWrite)
    period : { cycles : u16, @reserved : bits<16> }

    /// Phase A is high while the counter is below this value.
    @reg(offset = 0x08, access = ReadWrite)
    duty_a : { cycles : u16, @reserved : bits<16> }

    /// Phase B is high while the counter is below this value.
    @reg(offset = 0x0C, access = ReadWrite)
    duty_b : { cycles : u16, @reserved : bits<16> }

    /// Number of completed periods, wrapping at 65535.
    @reg(offset = 0x10, access = ReadOnly, volatile)
    status : { periods : u16, @reserved : bits<16> }

    wire duty : [u16; 2]
    duty[0] = regs.duty_a.cycles
    duty[1] = regs.duty_b.cycles

    let core = PwmCore<16, 2> {
        clk: clk,
        enable: regs.ctrl.enable,
        period: regs.period.cycles,
        duty: duty,
    }

    on clk {
        if core.wrap {
            regs.status.periods <= regs.status.periods + 1
        }
    }

    pwm_a = core.pwm[0]
    pwm_b = core.pwm[1]
}
