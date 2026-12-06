//~ E2010
// #214, ADR-0167 Decision 1: a const is computed exactly at compile time
// (const-eval.md §4) and its value must fit its declared type: uN from 0
// to 2^N - 1, iN from -2^(N-1) to 2^(N-1) - 1, bits<N> from 0 to 2^N - 1,
// an array element and a struct field their own type. A value that does
// not fit is E2010, on the expression that computes it. Every value below
// is computed by hand.

struct P {
    a : u8,
    b : u8,
}

const A : u8 = 255
const B : u8 = A + 1
//~^ ERROR the value 256 of 'B' does not fit in u8 (maximum 255)
const P7 : i8 = 127
const S : i8 = P7 + 1
//~^ ERROR the value 128 of 'S' does not fit in i8 (maximum 127)
const M : i8 = -128
const N : i8 = M - 1
//~^ ERROR the value -129 of 'N' does not fit in i8 (minimum -128)
const Z : u8 = 0
const C : u8 = Z - 1
//~^ ERROR the value -1 of 'C' does not fit in u8 (minimum 0)
const H : u64 = 0xFFFF_FFFF_FFFF_FFFF
const H1 : u64 = H + 1
//~^ ERROR the value 18446744073709551616 of 'H1' does not fit in u64 (maximum 18446744073709551615)
const X15 : u4 = 15
const N4 : u4 = X15 + 1
//~^ ERROR the value 16 of 'N4' does not fit in u4 (maximum 15)
const X16 : u8 = 16
const MUL : u8 = X16 * X16
//~^ ERROR the value 256 of 'MUL' does not fit in u8 (maximum 255)
const X81 : u8 = 0x81
const SHL : u8 = X81 << 1
//~^ ERROR the value 258 of 'SHL' does not fit in u8 (maximum 255)
const DIV : i8 = M / -1
//~^ ERROR the value 128 of 'DIV' does not fit in i8 (maximum 127)
const W : uint<12> = 4095
const U : uint<12> = W + 1
//~^ ERROR the value 4096 of 'U' does not fit in u12 (maximum 4095)
const Y : bits<4> = X15 as bits<4>
const KB : bits<4> = Y << 1
//~^ ERROR the value 30 of 'KB' does not fit in bits<4> (maximum 15)
const T : [u8; 3] = [1, A + 1, 3]
//~^ ERROR the value 256 of 'T[1]' does not fit in u8 (maximum 255)
const Q : P = P { a: A + 1, b: 0 }
//~^ ERROR the value 256 of 'Q.a' does not fit in u8 (maximum 255)

module ConstDoesNotFitItsType {
    in  x : u8
    out y : u8

    y = x
}
