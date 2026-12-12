//~ E3009
// #211: the trust annotation of a module-level let is its trust level
// (domain-inference.md K1, ADR-0088; K11, ADR-0052 §2). `p` is declared
// public and bound to the secret register `r`: a secret-to-public flow,
// reported at the annotation like the let's E3001. Before the fix the
// trust check did not classify a let: `p` took the secret level of its
// value and no E3009 was reported.
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module LetLeak {
    in  clk : clock @Sec
    in  key : u8 @Sec
    out o   : u8 @Sec
    reg r : u8 = 0
    on clk {
        r <= key
    }
    let p : u8 @Pub = r
    //~^ ERROR secret data flows to a public signal
    o = p
}
