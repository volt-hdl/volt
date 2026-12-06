//~ E2024
//~ E2003
//~ E2021
// #542: constant evaluation computes with 128-bit integers and takes a
// shift amount from 0 to 127. A shift by 128 or more in a const is E2024;
// the text says that, and gives the result where it is known (0 for >>),
// not "the result exceeds the i128 range". The amount is rejected, so a
// typed value shifted by it gets no W2013 as well (ADR-0149 Decision 2).
// A signed amount gets E2003 alone, as in the design (ADR-0149 Decision 6:
// the signed type rule comes before the negative value rule).
// ADR-0167 Decision 3: the enum layout computes a variant's value before
// the types are checked; a '~' of an operand whose type it does not know
// gives no value, and E2021 says so.

const A : u8 = 5
const C : u8 = 5 >> 200
//~^ ERROR invalid shift amount: 200
const D : u8 = A >> 200
//~^ ERROR invalid shift amount: 200
const K : i8 = -2
const S : u8 = 1 << K
//~^ ERROR a shift amount must be unsigned, found 'i8'
enum E : u16 { P = ~(A + 1), Q = 9 }
//~^ ERROR the value of variant 'E::P' depends on the type of the operand of '~', which the enum layout does not know yet

module ConstShiftAmountDiagnostics {
    in  x : u8
    out y : u8

    y = x
}
