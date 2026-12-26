//~ W2015
// #787: the result of a division by a literal takes the width of the place
// it goes to, 8 bits here (type-inference.md §3.3, §4), and the sum (u8..u9,
// ADR-0025) is cut to it before the division. The rule changes in v0.2.0;
// until then the compiler warns, as it does for a signal divisor (#150).

module SumDividedByALiteral {
    in  a : u8
    in  b : u8
    out y : u8

    y = (a + b) / 2
//~^ ERROR this operand of '/' is cut to 8 bits before the division
}
