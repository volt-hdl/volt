// Sample scaler: a gain stage for a tagged ADC stream, with timing
// constraints written next to the registers they describe.
//
//   in_s (Sample) ─► accept ─► 2-cycle multiply ─► saturate ─► out_s (Scaled)
//                                                         └──► peak (Scaled)
//
// A sample is accepted while `ready` is high and then takes three edges:
// the operand waits one edge, the product is captured on the next one
// (a two-cycle path, hence the multicycle constraint), and the result is
// shifted right by 4 and saturated to 12 bits. gain_r is a Q4.4 factor:
// 16 is 1.0, 32 is 2.0. One sample per three cycles; `ready` says when
// the next one can come, `idle` says that no sample is in flight.
//
// Timing constraints (volt build --emit=sdc,xdc):
//   @timing(clk >= 80.mhz)       the clock must be at least 80 MHz
//   @multicycle(from = a_value_r, to = prod_r, cycles = 2)
//                                 the operand is held two cycles before
//                                 the product register captures it
//   @timing(max_delay(prod_r, o_value_r) <= 6.ns)
//                                 the saturation logic gets 6 ns of the
//                                 10 ns period
//   @false_path on gain_r         a configuration register: it is written
//                                 while no sample is in flight
//
// Workaround for issue #511: a timing attribute on a struct register
// targets a cell the SystemVerilog does not have (`a_reg*` instead of
// `a_ch_reg*`, `a_value_reg*`), so the constraint is lost without a
// diagnostic. The accepted sample is therefore held in two registers,
// a_ch_r and a_value_r, where `reg a_r : Sample` would be the natural
// form; the output stage is split the same way (o_*). When #511 is
// fixed, fold them back into `reg a_r : Sample` and `reg o_r : Scaled`
// and name a_r and o_r in the two constraints. peak_r has no timing
// attribute and stays a struct register.

package sample_link::scaler;

pub domain Dsp {
    clock = posedge,
    reset = sync active_low,
    frequency = 100.mhz,
}

/// One ADC sample: channel number and 12-bit value.
pub struct Sample {
    ch    : u2,
    value : u12,
}

/// A scaled sample; clip is set when the result saturated at 4095.
pub struct Scaled {
    ch    : u2,
    value : u12,
    clip  : bool,
}

@timing(clk >= 80.mhz)
@multicycle(from = a_value_r, to = prod_r, cycles = 2)
@timing(max_delay(prod_r, o_value_r) <= 6.ns)
pub module Scaler {
    in  clk      : clock @Dsp
    in  cfg_we   : bool  @Dsp
    in  cfg_gain : u8    @Dsp
    in  in_s     : Sample @Dsp
    in  in_v     : bool  @Dsp
    out ready    : bool  @Dsp
    out idle     : bool  @Dsp
    out out_s    : Scaled @Dsp
    out out_v    : bool  @Dsp
    out peak     : Scaled @Dsp

    @false_path
    reg gain_r    : u8 = 16

    // 0: idle, 1: operand settling, 2: capture the product
    reg cnt_r     : u2 = 0
    reg a_ch_r    : u2 = 0
    reg a_value_r : u12 = 0

    reg prod_r    : u20 = 0
    reg p_ch_r    : u2 = 0
    reg p_v_r     : bool = false

    reg o_value_r : u12 = 0
    reg o_ch_r    : u2 = 0
    reg o_clip_r  : bool = false
    reg o_v_r     : bool = false

    reg peak_r    : Scaled = Scaled { ch: 0, value: 0, clip: false }

    on clk {
        if cfg_we {
            gain_r <= cfg_gain
        }
        p_v_r <= false
        if cnt_r == 0 {
            if in_v {
                a_ch_r    <= in_s.ch
                a_value_r <= in_s.value
                cnt_r     <= 1
            }
        } else if cnt_r == 1 {
            cnt_r <= 2
        } else {
            prod_r <= a_value_r * gain_r
            p_ch_r <= a_ch_r
            p_v_r  <= true
            cnt_r  <= 0
        }

        o_v_r <= p_v_r
        if p_v_r {
            o_ch_r <= p_ch_r
            if prod_r > 65535 {
                o_value_r <= 4095
                o_clip_r  <= true
            } else {
                o_value_r <= prod_r[15:4] as u12
                o_clip_r  <= false
            }
        }

        if o_v_r && o_value_r > peak_r.value {
            peak_r <= Scaled { ch: o_ch_r, value: o_value_r, clip: o_clip_r }
        }
    }

    // The counter never reaches 3; the output is never above 4095.
    invariant: cnt_r != 3
    invariant: o_clip_r -> o_value_r == 4095
    cover: o_clip_r

    ready = cnt_r == 0
    idle  = cnt_r == 0 && !p_v_r && !o_v_r
    out_s = Scaled { ch: o_ch_r, value: o_value_r, clip: o_clip_r }
    out_v = o_v_r
    peak  = peak_r
}
