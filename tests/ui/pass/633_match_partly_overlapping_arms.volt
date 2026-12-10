// #633: a later `match` arm may repeat part of an earlier arm's values.
// The arm is live and gets no warning (ADR-0075 §5: the earlier arm
// wins; W2014 is for an arm whose every value was taken). The emitter
// wrote the repeated value as a second `case` label (`2'd0: y = 1;
// 2'd0, 2'd1: y = 2;`), Verilator -Wall reported CASEOVERLAP and
// `volt test` stopped. The value was right. A live arm's `case` labels
// are now the values no earlier arm named; the `?:` chain of an inner
// match is unchanged.
//
// The forms below are the issue's two, an overlap before `_`, a generic
// constant and a constant name as the pattern, a fn body, the statement
// form in `on` and `comb`, a nested match, the inner position, a bool and
// a signed scrutinee. Their values and a clean
// `verilator --lint-only -Wall` are checked in
// crates/volt-driver/tests/match_overlap_labels_tests.rs.

enum E { A, B, C }
const Z : u2 = 0

fn f(s: u2) -> u8 {
    match s { 0 => 1, 0 | 1 => 2, _ => 3 }
}

module OverlapGen<const K: u8> {
    in  s : u2
    out y : u8
    y = match s { K => 1, K | 2 => 2, _ => 3 }
}

module MatchOverlap {
    in  clk : clock
    in  s   : u2
    in  t   : u2
    in  e   : E
    in  b   : bool
    in  n   : i3
    out num : u8
    out en  : u8
    out bw  : u8
    out gk  : u8
    out cn  : u8
    out fv  : u8
    out sq  : u8
    out cs  : u8
    out ne  : u8
    out inn : u8
    out bo  : u8
    out sg  : u8

    reg r : u8 = 0

    num = match s { 0 => 1, 0 | 1 => 2, _ => 3 }
    en  = match e { E::A => 1, E::A | E::B => 2, E::C => 3 }
    bw  = match s { 1 => 1, 1 | 2 => 2, _ => 3 }
    let g = OverlapGen<1> { s }
    gk  = g.y
    cn  = match s { 0 => 1, Z | 1 => 2, _ => 3 }
    fv  = f(s)

    on clk {
        match s {
            0 => { r <= 1 }
            0 | 1 => { r <= 2 }
            3 => { }
            _ => { r <= 3 }
        }
    }
    sq = r

    comb {
        match e {
            E::A => { cs = 1 }
            E::B => { cs = 2 }
            E::A | E::C => { cs = 3 }
        }
    }

    ne  = match s { 0 => match t { 0 => 1, 0 | 1 => 2, _ => 3 }, 0 | 1 => 4, _ => 5 }
    inn = ~(match s { 0 => 1, 0 | 1 => 2, _ => 3 })
    bo  = match b { true => 1, true | false => 2, _ => 3 }
    sg  = match n { -1 => 1, -1 | 3 => 2, _ => 3 }
}
