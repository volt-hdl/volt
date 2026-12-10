//~ E2010
// #630: on a match whose subject is bits<N> or bool, an integer pattern
// that does not fit the subject was accepted with no diagnostic and
// emitted cut to the subject's width: `9 =>` on bits<3> was written
// `3'h1:` (the arm was taken for bt == 1), `2 =>` on bool `1'h0:`. The
// value pattern is typed like `x == P` and must fit the subject's range,
// 0..2^N - 1 for bits<N> and 0..=1 for bool (name-resolution.md 5.1,
// ADR-0085, ADR-0173): E2010. Fixed by the pull request that closes #630.

module Bp {
    in  bt : bits<3>
    in  b  : bool
    out y  : u2
    out z  : u2

    y = match bt { 9 => 1, _ => 3 }
    z = match b { 2 => 1, _ => 3 }
}
