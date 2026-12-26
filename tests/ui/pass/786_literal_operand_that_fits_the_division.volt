// #786: a literal operand of `/` or `%` that fits the width of the
// division, and literals of `+ - * & | ^` whose cut upper bits do not
// change the lower bits of the result.

module LiteralOperandFits {
    in  a : u8
    in  b : u8
    out q : u9
    out r : u8
    out k : u16
    out d : u8
    out s : u8
    out m : u8
    out e : bool
    q = (a + b) / 256
    r = ((a as u16 + b as u16) % 256) as u8
    k = a * b / 1000
    d = (a & b) / 255
    s = (a + b) + 256
    m = (a + b) & 300
    e = (a + b) / 256 == 1
}
