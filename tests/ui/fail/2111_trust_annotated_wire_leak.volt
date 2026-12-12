//~ E3009
// #211: the trust annotation of a wire is its trust level
// (domain-inference.md K1, ADR-0088; K11, ADR-0052 §2). `w` is declared
// public, so writing the secret `key` into it is a secret-to-public flow,
// also in a module without a clock, where the annotation opens no clock
// domain (K11). Before the fix the annotation was not read: `w` took the
// secret level of its value and no E3009 was reported.
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module WireLeak {
    in  key : u8 @Sec
    out o   : u8 @Sec
    wire w : u8 @Pub
    w = key
    //~^ ERROR secret data flows to a public wire
    o = w
}
