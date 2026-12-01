//~ E3003
// #539: a Volt child clocked a register on a clock inside it (the output
// c0 of a PLL it instantiates), and the parent released the same automatic
// reset to a register on another domain. The generated SV drove both
// domains from one reset port with no synchronizer; 0.1.10 reported W3009
// only. The same design in one module gets E3003: the clocks that sample
// an automatic reset are the clock ports that can drive a flip-flop and
// the clock outputs of instances bound to a child's clock port (ADR-0065
// R5, ADR-0150 rule 2, domain-inference.md K8c). ADR-0158: a child whose
// reset samplers include a clock inside it brings its samplers to its
// parent, so `rst` of Top is sampled by `osc` (instance `o`) and by
// `w.p.c0`: two async domains, E3003. Fixed by the pull request that
// closes #539. The raw-reset form of the issue (E4011) is
// tests/ui/fail/392_child_instance_clock_raw_reset.volt: the generator,
// which reports it, does not run after the E3003 of this file.
domain Osc  { clock = posedge, reset = async active_high, frequency = 50.mhz }
domain Core { clock = posedge, reset = async active_high, frequency = 100.mhz }

extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}

module CoreCnt {
    in  clk : clock @Core
    out q   : u8 @Core
    reg r : u8 = 0
    on clk { r <= r + 1 }
    q = r
}

module OscChild {
    in  clk : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Osc
    reg r : u8 = 0
    on clk { r <= d }
    q = r
}

module PllCnt {
    in  refclk : clock @Osc
    out q      : u8 @Core
    let p = Pll { refclk: refclk }
    let c = CoreCnt { clk: p.c0 }
    q = c.q
}

pub module Top {
    in  osc : clock @Osc
    in  d   : u8 @Osc
    out q   : u8 @Core
    out z   : u8 @Osc
    let w = PllCnt { refclk: osc }
    let o = OscChild { clk: osc, d: d }
    q = w.q
    z = o.q
}
