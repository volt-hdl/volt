//~ PASS
// #794: the check of #786 took the width of `t * w`, w the 9 bits of
// `x + x`, from the 8 bits of the i8 target and refused `200 / (4 ^ 1)`
// beside it, a division that 0.1.25 computed right at 9 bits. The product
// of a Trit keeps the width of its other operand (ADR-0145), and the check
// takes that width from the rule of the emitter (ADR-0197).
// For t = 1 and x = 10 it is 20 + 200 / 5 = 60. There is no test block:
// Verilator stops at WIDTHTRUNC for every sum with such a product in an i8
// target, also without a literal (`(t * (x + x)) + x`).
module M {
    in  t : Trit
    in  x : i8
    out y : i8
    y = (t * (x + x)) + 200 / (4 ^ 1)
}
