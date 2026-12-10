//~ E2010
// #630 (ADR-0173): every alternative of an or-pattern is a value pattern
// and must fit. `9 | 1` was written `3'h1, 3'd1`; in `9 | 2 => 1, 1 => 2`
// the arm written for 9 took bt == 1 and the `1 =>` arm was never taken.

const NINE : u4 = 9

module BitsPatternAlternativeTooWide {
    in  bt : bits<3>
    out a  : u2
    out b  : u2
    out c  : u2

    a = match bt { 9 | 1 => 1, _ => 3 }
    //~^ ERROR literal 9 does not fit in type bits<3> (maximum 7)
    b = match bt { 2 | 9 => 1, 1 => 2, _ => 3 }
    //~^ ERROR literal 9 does not fit in type bits<3> (maximum 7)
    c = match bt { 0 | NINE => 1, _ => 3 }
    //~^ ERROR constant 'NINE' = 9 does not fit in type bits<3> of the matched value
}
