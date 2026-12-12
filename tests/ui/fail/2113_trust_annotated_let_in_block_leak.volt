//~ E3009
// #211: the trust annotation of a let in a block is its trust level
// (domain-inference.md K1, ADR-0088: `let` in a module and in a block;
// K11, ADR-0052 §2). `p` is declared public and bound to the secret
// `key`: a secret-to-public flow. Before the fix no E3009 was reported.
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module BlockLetLeak {
    in  key : u8 @Sec
    out o   : u8 @Sec
    comb {
        let p : u8 @Pub = key ^ 0x5a
        //~^ ERROR secret data flows to a public signal
        o = p
    }
}
