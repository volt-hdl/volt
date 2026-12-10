//~ E2010
// #630 (ADR-0173): a bits<N> subject holds 0..2^N - 1, so a negative
// pattern never fits (type-inference.md 4: a negative literal does not
// fit in uN or bits<N>). -1 was written -3'd1, which SystemVerilog reads
// as 7 at the subject's width, and the arm was taken for bt == 7.

module BitsPatternNegative {
    in  bt : bits<3>
    in  w  : bits<128>
    out a  : u2
    out b  : u2

    a = match bt { -1 => 1, _ => 3 }
    //~^ ERROR literal expression evaluates to -1, which does not fit in type bits<3> (0..=7)
    b = match w { -2 => 1, _ => 3 }
    //~^ ERROR literal expression evaluates to -2, which does not fit in type bits<128> (0..=340282366920938463463374607431768211455)
}
