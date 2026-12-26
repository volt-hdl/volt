// #787: no bit is lost, so there is no W2015: the target holds the carry,
// or the width is written.

module DivisionByALiteralThatCutsNothing {
    in  a : u8
    in  b : u8
    out carry : u9
    out wide : u16
    out written : u8

    carry = (a + b) / 2
    wide = a * b / 3
    written = ((a as u16 + b as u16) / 2) as u8
}
