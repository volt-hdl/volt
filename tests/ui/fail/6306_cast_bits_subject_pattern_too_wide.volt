//~ E2010
// #630 (ADR-0173): a subject cast to bits<N> has the range 0..2^N - 1,
// like a port of that type. `(x as bits<3>)` with 9 was written 3'h1;
// 2^70 on `(w as bits<70>)` was written 70'h0. `(x as u3)` with 9 was
// already E2010.

module CastBitsSubjectPatternTooWide {
    in  x : u3
    in  w : u70
    out a : u2
    out b : u2

    a = match (x as bits<3>) { 9 => 1, _ => 3 }
    //~^ ERROR literal 9 does not fit in type bits<3> (maximum 7)
    b = match (w as bits<70>) { 0x40_0000_0000_0000_0000 => 1, _ => 3 }
    //~^ ERROR literal 1180591620717411303424 does not fit in type bits<70> (maximum 1180591620717411303423)
}
