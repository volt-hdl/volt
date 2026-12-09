//~ E2010
// #630 (ADR-0173): the range check reads the literal's value, whatever
// its base: 0x9, 0b1001 and 0b1_001 are 9 and do not fit in bits<3>
// (0..=7). Each was written 3'h1 and taken for bt == 1.

module BitsPatternHexBinaryTooWide {
    in  bt : bits<3>
    out a  : u2
    out b  : u2
    out c  : u2

    a = match bt { 0x9 => 1, _ => 3 }
    //~^ ERROR literal 9 does not fit in type bits<3> (maximum 7)
    b = match bt { 0b1001 => 1, _ => 3 }
    //~^ ERROR literal 9 does not fit in type bits<3> (maximum 7)
    c = match bt { 0b1_001 => 1, _ => 3 }
    //~^ ERROR literal 9 does not fit in type bits<3> (maximum 7)
}
