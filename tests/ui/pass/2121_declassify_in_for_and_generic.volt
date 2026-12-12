// #212: declassify() stays in the copies of a module-level for loop
// (ADR-0056), of a nested one and of a generic module (ADR-0041). Each copy
// is a sanctioned secret-to-public downgrade (ADR-0052 §4) with its W3008
// audit record, not E3009. Before the fix the expansion dropped the
// declassify record: every copy got E3009 and a W3008 that named the
// level as "unclassified".
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module Presence<const N: u32> {
    in  key : [u8; N] @Sec
    out dbg : [bool; N] @Pub
    for i in 0..N {
        dbg[i] = declassify(key[i] != 0, "key presence only")
    }
}

module Top {
    in  key  : [u8; 4] @Sec
    out each : [bool; 4] @Pub
    out grid : [bool; 4] @Pub
    out gen  : [bool; 4] @Pub

    for i in 0..4 {
        each[i] = declassify(key[i] != 0, "key presence only")
    }
    for i in 0..2 {
        for j in 0..2 {
            grid[i * 2 + j] = declassify(key[i * 2 + j][0], "parity bit only")
        }
    }
    let p = Presence<4> { key: key }
    gen = p.dbg
}
