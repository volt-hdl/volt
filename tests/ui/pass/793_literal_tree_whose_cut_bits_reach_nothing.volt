// #793: literal trees that do not fit their place where the cut bits reach
// nothing, and trees that the width of the operation holds.

module LiteralTreeFits {
    in  a : u8
    in  b : u8
    out n : u8
    out p : u8
    out m : u8
    out k : u8
    out o : u8
    out f : u16
    out x : u8
    out g : u8
    out z : u8
    out l : bool
    out w : u16
    out r : u16
    let v = (300 | 1) - a
    n = a & (300 | 1)
    p = a + (300 | 1)
    m = a - (300 | 1)
    k = a * (300 | 1)
    o = a | (300 | 1)
    f = v as u16
    x = 300 ^ 256
    g = ~300 & 255
    z = ~0
    l = (300 | 1) - a < b + b
    w = a | (300 | 1)
    r = a | ((600 | 1) % 256)
}
