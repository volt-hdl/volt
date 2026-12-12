// #211: the trust annotation of a wire and of a let is its trust level
// (domain-inference.md K1, ADR-0088; K11, ADR-0052 §2), also when the
// module is clocked in a public domain. A wire, a module-level let and a
// block let annotated @Sec hold secret values without E3009, and the
// secret reaches only secret outputs. Before the fix the wire took the
// level of the module's clock domain (public) and its write was E3009.
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module KeyMix {
    in  clk : clock @Pub
    in  key : u8 @Sec
    in  ctl : u8
    out mix : u8 @Sec
    out blk : u8 @Sec
    out cnt : u8

    wire w : u8 @Sec
    w = key ^ ctl
    let l : u8 @Sec = w ^ 0x0f
    mix = l

    comb {
        let b : u8 @Sec = key & ctl
        blk = b
    }

    reg c : u8 = 0
    on clk {
        c <= ctl
    }
    cnt = c
}
