//~ E2006
// #500: an index or a part-select start written as a bit or range select
// of a constant was not bounds-checked. The type checker's constant
// evaluator took a select of a constant (K[2:0], K[7:4]) for "not a
// constant", so the index had no value and the check was skipped. With
// K = 0xA5 = 1010_0101, b[K[2:0]] reads bit 5 of a u4 and c[K[7:4] +: 2]
// starts at bit 10 of a u8; on 0.1.13 both compiled without a diagnostic
// and read 0 in `volt test`, where b[5] was E2006.
// Right answer (ADR-0167 Decision 6; type-inference §3.5: a constant
// index is bounds-checked, E2006): a select of a constant is evaluated
// for the bounds check of an index and of a part-select start, its value
// (K >> low) & (2^width - 1): K[2:0] = 5 and K[7:4] = 10, both out of
// bounds, so E2006 (the two forms give the same code). Fixed by the pull
// request for #500.
const K : u8 = 0xA5

module ConstSelectIndex {
    in  b : u4
    in  c : u8
    out x : bool
    out z : u2

    x = b[K[2:0]]
    z = c[K[7:4] +: 2] as u2
}
