// #214, ADR-0167 Decision 1: a const is computed exactly, and its result
// (not each intermediate value) must fit its declared type (const-eval.md
// §4). An intermediate value outside the type is no error: (255 + 1) / 2
// is 128 and fits u8.
// Every value below fits its type; computed by hand in the comments.

struct P {
    a : u8,
    b : u8,
}

const A : u8 = 255
// (255 + 1) / 2 = 128: the intermediate 256 does not fit u8, the result does.
const C : u8 = (A + 1) / 2
// 254 + 1 = 255: the maximum of u8.
const A1 : u8 = 254
const B : u8 = A1 + 1
// (127 + 1) - 1 = 127 and (-128 - 1) + 1 = -128: the bounds of i8.
const P7 : i8 = 127
const S : i8 = (P7 + 1) - 1
const M : i8 = -128
const N : i8 = (M - 1) + 1
// (2^64 - 1 + 1) / 2 = 2^63.
const H : u64 = 0xFFFF_FFFF_FFFF_FFFF
const H2 : u64 = (H + 1) / 2
// (15 + 1) / 2 = 8.
const X15 : u4 = 15
const N4 : u4 = (X15 + 1) / 2
// 16 * 16 / 2 = 128.
const X16 : u8 = 16
const MUL : u8 = X16 * X16 / 2
// Array elements 128 and 255; struct fields 128 and 255. The field Q.a is
// checked here and not used in the design: its use is the emitter's issue.
const T : [u8; 2] = [(A + 1) / 2, A]
const Q : P = P { a: (A + 1) / 2, b: A }

module ComputedConstFitsItsType {
    out c : u8
    out b : u8
    out s : i8
    out n : i8
    out h : u64
    out n4 : u4
    out mul : u8
    out t0 : u8
    out t1 : u8
    out qb : u8

    c = C
    b = B
    s = S
    n = N
    h = H2
    n4 = N4
    mul = MUL
    t0 = T[0]
    t1 = T[1]
    qb = Q.b
}
