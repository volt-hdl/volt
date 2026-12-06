//~ E2024
//~ E2003
// #542: a shift by 128 or more in a const got E2024 with the reason "the
// result exceeds the i128 range", where the result of `5 >> 200` is 0; a
// typed value shifted the same way (`A >> 200`) got W2013 next to it; and
// a negative signed constant as a shift amount in a const (`1 << K`,
// `const K : i8 = -2`) got E2024 next to E2003: two diagnostics for one
// mistake. On 0.1.13 this design gave E2024 three times, W2013 and E2003.
// Right answer (the maintainer's decision for #542; ADR-0149 Decisions 2
// and 6; ADR-0125): constant evaluation computes with 128-bit integers and
// takes a shift amount from 0 to 127, so a const keeps E2024 for 128 or
// more, with that reason and the result to write (0); the rejected amount
// gets no W2013; a signed amount gets E2003 alone. The expected codes are
// exactly E2024 (C, D) and E2003 (S). Fixed by the pull request that
// closes #542 (wrong diagnostics, not a silent wrong result).

const A : u8 = 5
const C : u8 = 5 >> 200
const D : u8 = A >> 200
const K : i8 = -2
const S : u8 = 1 << K

module ConstShiftDiagnostics {
    in  x : u8
    out y : u8

    y = x
}
