// #824: the ways around W2016 at a sum whose result grows in v0.2.0, and
// sums that lose nothing. With 255 on every input y1 and y2 are 1020, the
// v0.2.0 value. A sum that is computed at its target's width, a reader of
// the low bits, an accumulator and an index whose value fits get no W2016.

const N : u32 = 2

module GrowingSumExplicitWidth {
    in  clk : clock
    in  a : u8
    in  b : u8
    in  c : u8
    in  d : u8
    in  m : [u8; 6]
    out y1 : u11
    out y2 : u16
    out y3 : u16
    out y4 : u8
    out y5 : u16
    out y6 : [u8; 2]
    out y7 : [u8; 6]

    let v : u11 = a + b + c
    y1 = v + (d as u11)
    y2 = (a + b) + (c + d)
    y3 = a + b + c
    y4 = a + b + c + d
    reg acc : u16 = 0
    on clk {
        acc <= acc + a * b
    }
    y5 = acc
    for i in 0..2 {
        y6[i] = m[i * (N + 1) + N]
    }
    // Every bit of `m` is read, so Verilator has no unused bits to report.
    y7 = m
}
