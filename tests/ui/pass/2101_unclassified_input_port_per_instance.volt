// #210 (domain-inference.md K11 and K8): an unclassified input port takes
// the highest level bound to it. Guard's input is bound to a public value
// only, so its public output is free. Mid is instantiated twice: the
// reading of an instance's unclassified output carries the highest input
// of that instance (K8), so m2.o stays public although m1 binds a secret.
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module Guard {
    in  x : u8
    out o : u8 @Pub
    o = x
}

module Mid {
    in  x : u8
    out o : u8
    o = x + 1
}

module Top {
    in  key : u8 @Sec
    in  ctl : u8 @Pub
    out sec : u8 @Sec
    out dbg : u8 @Pub
    out chk : u8 @Pub
    let m1 = Mid { x: key }
    let m2 = Mid { x: ctl }
    let g  = Guard { x: ctl }
    sec = m1.o
    dbg = m2.o
    chk = g.o
}
