//~ W2016
// #824: the result of `+` grows from the width that its operands have in
// common (type-inference.md sec. 3.3), so `a + b + c` stays at 9 bits and
// 765 becomes 253: the output is 508 for 255, 255, 255, 255. From v0.2.0
// the result grows from the wider operand, and the output is 1020. The
// compiler warns at the sum that loses the carry; the output is generated
// as before.

module GrowingSumWarning {
    in  a : u8
    in  b : u8
    in  c : u8
    in  d : u8
    out y : u16

    y = a + b + c + d
//~^ ERROR the result of this '+' is 9 bits wide
}
