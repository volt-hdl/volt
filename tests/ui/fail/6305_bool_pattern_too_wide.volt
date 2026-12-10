//~ E2010
// #630 (ADR-0173): an integer pattern on a bool subject must fit in 0..=1.
// 2 was written 1'h0, so b = false took the arm written for 2; -1 was
// written -1'd1. The patterns true, false, 0 and 1 stay accepted.

const TWO : u8 = 2

module BoolPatternTooWide {
    in  b : bool
    out a : u2
    out c : u2
    out d : u2
    out e : u2

    a = match b { 2 => 1, _ => 3 }
    //~^ ERROR literal 2 does not fit in type bool (maximum 1)
    c = match b { 2 | 0 => 1, _ => 3 }
    //~^ ERROR literal 2 does not fit in type bool (maximum 1)
    d = match b { -1 => 1, _ => 3 }
    //~^ ERROR literal expression evaluates to -1, which does not fit in type bool (0..=1)
    e = match b { TWO => 1, _ => 3 }
    //~^ ERROR constant 'TWO' = 2 does not fit in type bool of the matched value
}
