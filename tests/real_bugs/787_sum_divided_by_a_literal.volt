//~ W2015
// #787: `(a + b) / 2` is computed at 8 bits, the width of y, so the carry
// of the sum is lost before the division: for a = 200 and b = 100 the
// result is 22, and the exact value is 150 (Verilator 5.054). 0.1.25 gave
// W2015 for a signal divisor and nothing for a literal one. The generated
// SystemVerilog is unchanged; the value changes in v0.2.0 (#150). Fixed by
// the pull request that closes #787.
module M {
    in  a : u8
    in  b : u8
    out y : u8
    y = (a + b) / 2
}
