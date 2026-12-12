//~ W2010
// #658: a cast of literal arithmetic takes the value at the target width
// (type-inference.md §3.6). A value that does not fit keeps its low bits
// with W2010 (ADR-0115), as `301 as u8` does: 301 = 0x12D keeps 0x2D, -1
// keeps 0xFF. Volt 0.1.17 gave W2010 and two E2005.

module LiteralArithCastCut {
    out a : u8
    out b : u8

    a = (300 + 1) as u8
    //~^ WARNING the literal 301 does not fit in u8; the cast keeps its low 8 bits (0x2D)
    b = (0 - 1) as u8
    //~^ WARNING the literal -1 does not fit in u8; the cast keeps its low 8 bits (0xFF)
}
