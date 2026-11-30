// LED dimmer: four 8-bit PWM channels behind an AXI4-Lite register
// block (PwmCore<8, 4>, see pwm_core.volt). The period is fixed at
// 255 cycles (counter 0 .. 254), so a level of 0 is off and 255 is on.
//
//   0x00 ctrl    enable (bit 0)
//   0x04 level   led0 (bits 7:0), led1 (15:8), led2 (23:16), led3 (31:24)
//
//   volt build --emit=c,rust,regmap examples/pwm/led_dimmer.volt
//
// writes build/sw/led_dimmer.h, led_dimmer.rs and led_dimmer.json.

package pwm::led_dimmer;

use pwm::pwm_core::{PwmCore, Sys};

/// Four-channel LED dimmer with 8-bit levels.
@mmio(base = 0x4002_0000, bus = AXI4Lite)
pub module LedDimmer {
    in  clk : clock @Sys
    out led : [bool; 4]

    /// Bit 0 turns the dimmer on; cleared, every LED is off.
    @reg(offset = 0x00, access = ReadWrite)
    ctrl : { enable : bool, @reserved : bits<31> }

    /// Brightness of each LED: 0 off, 255 fully on.
    @reg(offset = 0x04, access = ReadWrite)
    level : { led0 : u8, led1 : u8, led2 : u8, led3 : u8 }

    wire duty : [u8; 4]
    duty[0] = regs.level.led0
    duty[1] = regs.level.led1
    duty[2] = regs.level.led2
    duty[3] = regs.level.led3

    let core = PwmCore<8, 4> {
        clk: clk,
        enable: regs.ctrl.enable,
        period: 254,
        duty: duty,
    }

    for i in 0..4 {
        led[i] = core.pwm[i]
    }
}
