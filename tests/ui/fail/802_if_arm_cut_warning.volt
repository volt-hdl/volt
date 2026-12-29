//~ W2018
// #802: an if or match expression that is not written to a target is as
// wide as what its arms have in common (type-inference.md sec. 3.7, 3.9),
// and a wider arm is cut to that width: with a = 255, b = 200, c = false
// the value is 455 cut to 8 bits, 199. From v0.2.0 the expression is as
// wide as its widest arm and gives 455. The compiler warns at the arm;
// the output is generated as before.

module IfArmCutWarning {
    in  a : u8
    in  b : u8
    in  c : bool
    out y : u16

    let v = if c { b } else { a + b }
//~^ ERROR this arm is cut to 8 bits, the width that the arms share
    y = v as u16
}
