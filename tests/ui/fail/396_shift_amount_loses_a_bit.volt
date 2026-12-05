//~ E2022
// #422: `1 << 127` is 2^127, which does not fit in i128, the
// compile-time integer: a left shift that loses a value bit is a
// compile-time overflow (E2022), not a negative shift amount (E2024).
module ShiftAmountLosesABit {
    in  x : u8
    out y : u8

    y = x >> (1 << 127)
}
