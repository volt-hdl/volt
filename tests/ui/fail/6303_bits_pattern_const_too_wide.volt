//~ E2010
// #630 (ADR-0173): a const name in a pattern is compared by value
// (ADR-0085); on a bits<N> subject the value must fit in 0..2^N - 1.
// NINE was written 3'h1 and NEG -3'd1. A generic parameter is checked
// with the value of the instance: in G<9> the pattern N is the literal 9
// (as on a uN subject).

const NINE : u8 = 9
const NEG  : i8 = -1

module G<const N: u8> {
    in  x   : bits<3>
    out hit : bool

    hit = match x { N => true, _ => false }
    //~^ ERROR literal 9 does not fit in type bits<3> (maximum 7)
}

module BitsPatternConstTooWide {
    in  bt : bits<3>
    out a  : u2
    out b  : u2
    out c  : bool

    a = match bt { NINE => 1, _ => 3 }
    //~^ ERROR constant 'NINE' = 9 does not fit in type bits<3> of the matched value
    b = match bt { NEG => 1, _ => 3 }
    //~^ ERROR constant 'NEG' = -1 does not fit in type bits<3> of the matched value

    let g = G<9> { x: bt }
    c = g.hit
}
