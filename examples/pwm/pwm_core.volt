// A PWM core, generic in its counter width W and its number of
// channels CH. Two peripherals instantiate it with different arguments:
//
//   motor_pwm.volt   MotorPwm    PwmCore<16, 2>  two 16-bit motor phases
//   led_dimmer.volt  LedDimmer   PwmCore<8, 4>   four 8-bit LED channels
//   this file        Buzzer      PwmCore<12, 2>  a buzzer tone, two volumes
//
// Each peripheral is an @mmio register block; `volt build --emit=c,rust`
// writes its C and Rust driver (build/sw/<file>.h and .rs).
//
// The counter runs 0, 1, ..., period, 0, ... while `enable` is high, so
// one PWM period is period + 1 clock cycles. Channel i is high while
// the counter is below duty[i]: duty 0 is always low, duty above period
// is always high. `wrap` is high in the last cycle of each period.
//
// Why the register blocks are two files and the core is generic, not the
// peripheral: a generic @mmio module compiles to its AXI4-Lite slave,
// but `--emit=c,rust,regmap` writes no driver for it and says that the
// unit has no @mmio module (no issue number yet: the pull request that
// added this example describes it);
// and two @mmio modules in one unit do not compile (issue #220). One
// non-generic @mmio module per file avoids both. Buzzer is in this file
// because a generic module that is never instantiated in its file and
// uses its parameter in a type does not compile on its own (issue #172).

package pwm::pwm_core;

/// The system clock of the three peripherals.
pub domain Sys {
    clock = posedge,
    reset = sync active_high,
    frequency = 100.mhz,
}

pub module PwmCore<const W: u32, const CH: u32> {
    in  clk    : clock @Sys
    in  enable : bool
    in  period : uint<W>
    in  duty   : [uint<W>; CH]
    out pwm    : [bool; CH]
    out wrap   : bool

    reg cnt_r : uint<W> = 0
    let at_end = cnt_r >= period

    on clk {
        if !enable || at_end {
            cnt_r <= 0
        } else {
            cnt_r <= cnt_r + 1
        }
    }

    // The counter never passes the period it was last compared with.
    cover: wrap

    for i in 0..CH {
        pwm[i] = enable && cnt_r < duty[i]
    }
    wrap = enable && at_end
}

// A piezo buzzer: `half` is the length of a half wave in cycles, so
// the tone is 100 MHz / (2 * half): half = 2500 gives 20 kHz. Loud is a
// 50 % square wave (channel 0, duty half), soft about 1/8 (channel 1,
// duty half / 4). half = 0 and a low `enable` are silent.
//
// Two channels, also for the loud tone alone: with PwmCore<12, 1> the
// one-element array port `pwm : [bool; 1]` is written as a plain
// `logic` in the SystemVerilog and `pwm[0 +: 1]` does not compile in
// Verilator (no issue number yet: the pull request that added this
// example describes it).
pub module Buzzer {
    in  clk    : clock @Sys
    in  enable : bool
    in  half   : u11
    in  loud   : bool
    out tone   : bool

    // 2 * half cycles per period: the counter runs 0 .. 2 * half - 1.
    let period : u12 = ((half as u12) << 1) - 1
    wire duty : [u12; 2]
    duty[0] = half as u12
    duty[1] = (half >> 2) as u12

    let core = PwmCore<12, 2> {
        clk: clk,
        enable: enable,
        period: period,
        duty: duty,
    }

    tone = if loud { core.pwm[0] } else { core.pwm[1] }
}
