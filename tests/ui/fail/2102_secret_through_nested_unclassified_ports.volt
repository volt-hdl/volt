//~ E3009
// #210, two instances down: `key` (secret) is bound to the unclassified
// input `x` of Mid, which binds `x` to the unclassified input `d` of Sink,
// whose output `q` is public. domain-inference.md K11: each unclassified
// input takes the highest level written to it, so `d` is secret and
// `q = d` is E3009 inside Sink.
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module Sink {
    in  d : u8
    out q : u8 @Pub
    q = d
//~^ ERROR secret data flows to a public output
}

module Mid {
    in  x : u8
    out o : u8
    let s = Sink { d: x }
    o = s.q
}

module Top {
    in  key : u8 @Sec
    out sec : u8 @Sec
    let m = Mid { x: key }
    sec = m.o
}
