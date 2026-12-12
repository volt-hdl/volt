//~ E3009
// #210: a secret passed through an unclassified input port of a child
// module to the child's public output without E3009. domain-inference.md
// K11 (ADR-0052): an unclassified signal takes the highest level written
// to it (fixed point), so an unannotated signal cannot launder a secret;
// the binding `x: key` writes the secret into Mid's input `x`, and
// `o = x` is a secret-to-public assignment, E3009. Binding `key` to a
// `@Pub` input was already E3009. Fixed in the pull request for #210.
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module Mid {
    in  x : u8
    out o : u8 @Pub
    o = x
}

module Top {
    in  key : u8 @Sec
    out dbg : u8 @Pub
    let m = Mid { x: key }
    dbg = m.o
}
