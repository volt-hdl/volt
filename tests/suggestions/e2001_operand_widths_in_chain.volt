// suggestion: E2001
// Operands of different widths inside a sum that goes to a target as
// wide as the wider operand: the fix widens the narrow one, and the
// target takes the result (#170). With a target narrower than the wider
// operand there is no fix to apply: the help names both ways.
module Chain {
    in  p : u16
    in  d : u8
    out o : u16

    o = (p + d) + 1
}
