// #818: the two ways around W2019 (a wide operand of `&`, `|` or `^` that is
// cut to the width of the other one), and forms that lose nothing. With
// a = b = 16, c = 3: y1 is 259, the v0.2.0 value, and y2 is 3, today's
// value. A literal takes the width of the other operand, a u8 target does
// not read the bits that are cut, and two operands of the same natural
// width cut nothing. None of these gets W2019.

module BitwiseOperandExplicitWidth {
    in  a : u8
    in  b : u8
    in  c : u8
    out y1 : u16
    out y2 : u16
    out y3 : u16
    out y4 : u8
    out y5 : u16
    out y6 : u8

    let wide : u16 = a * b
    y1 = wide | (c as u16)
    let narrow : u8 = a * b
    y2 = narrow | c
    y3 = (a * b) & 0xFF
    y4 = (a * b) | c
    y5 = (a * b) ^ (b * c)
    y6 = (((a * b) | c) & 15) / 3
}
