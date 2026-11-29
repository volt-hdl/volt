//~ PASS
// #79: two clock ports of one clock domain were counted as two clocks of
// the automatic reset. `c1 : clock @c0` puts c1 in c0's domain (K1), so
// the path c0 -> c1 is not a crossing and sync() between them is W3002,
// but reset sharing (ADR-0065 R5') counted ports and reported a false
// W3010 "reset 'rst' is shared by 2 clocks ('c0', 'c1')"; with an async
// reset the same design was a hard E3003 and did not compile. ADR-0150
// (clock identity) rule 2: reset sharing counts clocks by domain, so one
// domain on two ports is one clock and the automatic reset is released in
// step with it: no code. Fixed by the pull request that closes #79.
domain Core { clock = posedge, reset = sync active_high, frequency = 100.mhz }

module SameAnnotation {
    in  c0 : clock
    in  c1 : clock @c0
    in  d  : u8 @c0
    out q  : u8 @c0
    reg(c0) r0 : u8 = 0
    reg(c1) r1 : u8 = 0
    on c0 { r0 <= d }
    on c1 { r1 <= r0 }
    q = r1
}

module SameDomain {
    in  c0 : clock @Core
    in  c1 : clock @Core
    in  d  : u8 @Core
    out q  : u8 @Core
    reg(c0) r0 : u8 = 0
    reg(c1) r1 : u8 = 0
    on c0 { r0 <= d }
    on c1 { r1 <= r0 }
    q = r1
}
