//~ W2019
// #818: `&`, `|` and `^` work at the width that both operands have in
// common (type-inference.md sec. 3.3), and a wider operand is cut to it
// before the operation, whatever the target: with a = b = 16, c = 3 the
// product 256 is cut to 8 bits and the output is 3. From v0.2.0 the
// operand keeps its natural width and the output is 259. The compiler
// warns at the operand; the output is generated as before.

module BitwiseOperandCutWarning {
    in  a : u8
    in  b : u8
    in  c : u8
    out y : u16

    y = (a * b) | c
//~^ ERROR this operand of '|' is cut to 8 bits before the operation
}
