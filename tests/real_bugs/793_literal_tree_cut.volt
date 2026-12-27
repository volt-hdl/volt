//~ E2010
//~ E2011
// #793: the value of a tree of unsuffixed literals was checked for
// `+ - * / %` and unary `-` alone; with `&`, `|`, `^`, `~`, `if` or `match`
// in it each literal was cut to the width of its place without a
// diagnostic. A literal must fit the type its context gives it
// (type-inference.md sec. 4, E2010; E2011 for a Trit); the value of the
// tree is exact (ADR-0197). 0.1.26 gave no diagnostic; its values in
// Verilator 5.054 against the exact ones:
//   q  300 | 1                      45, not 301
//   e  a == (300 | 1), a = 45       true, not false
//   h  (a | (300 | 1)) >> 1, a = 0  22, not 150
//   t  1 | 2                        2'sb11 = -1, not 3
module M {
    in  a : u8
    out q : u8
    out e : bool
    out h : u8
    out t : Trit
    q = 300 | 1
    e = a == (300 | 1)
    h = (a | (300 | 1)) >> 1
    t = 1 | 2
}
