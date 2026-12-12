//~ E3009
// #210: a secret bound to an unclassified input port of a child module
// reaches the child's public output. domain-inference.md K11: an
// unclassified signal takes the highest level written to it (fixed
// point), and the binding `x: key` writes a secret into `x`; `o = x` is
// then a secret-to-public assignment. Binding `key` to a `@Pub` input is
// E3009 at the binding; the unclassified port must not be a way around it.
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module Mid {
    in  x : u8
    out o : u8 @Pub
    o = x
//~^ ERROR secret data flows to a public output
}

module Top {
    in  key : u8 @Sec
    out sec : u8 @Sec
    let m = Mid { x: key }
    sec = m.o
}
