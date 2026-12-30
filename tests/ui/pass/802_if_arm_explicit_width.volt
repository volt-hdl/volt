// #802: the two ways around W2018 (an arm of an if or match expression
// that is cut to the width the arms share), and forms that lose nothing.
// With a = 255, b = 200, c = false: 'wide' is 455, the v0.2.0 value, and
// 'narrow' is 199, today's value. An expression written to a target or
// under a wide 'as' keeps its carry today, and '& 15' does not read the
// bits that are cut. None of these gets W2018.

module IfArmExplicitWidth {
    in  a : u8
    in  b : u8
    in  k : u2
    in  c : bool
    out y1 : u16
    out y2 : u16
    out y3 : u16
    out y4 : u16
    out y5 : u8

    let wide : u9 = if c { b } else { a + b }
    y1 = wide as u16
    let narrow : u8 = match k { 0 => b, _ => a + b }
    y2 = narrow as u16
    y3 = if c { b } else { a + b }
    y4 = (if c { b } else { a + b }) as u16
    y5 = ((if c { b } else { a + b }) & 15) / 3
}
