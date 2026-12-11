// #652: in each iteration of a `for` in `comb` or `on` the loop variable is
// an unsuffixed literal (const-eval.md §8), and a cast of an unsuffixed
// literal takes the literal's value at the target width (type-inference.md
// §3.6), as `3 as u8` does. `(i as u8) < 3` compiles here as it does in a
// module-level `for`; 0.1.16 gave it two E2005 ("cannot determine the width
// of the cast source" and "... of the loop variable 'i'").
//
// The values below are computed by hand from those two rules:
//   lt     bit i is 1 for i < 3: 0b0000_0111 = 7
//   inc[i] = i + 1 in u4: inc[7] = 8
//   off[i] = i - 4 in i8: off[0] = -4 = 0xFC = 252, off[7] = 3
//   low[i] = i in bits<3>: low[5] = 5
//   sum[i * 4 + j] = i + j in u8: sum[7] (i = 1, j = 3) = 4
//   neg[i + 2] = i in i8 for i in -2..2: neg[0] = -2 = 0xFE = 254, neg[3] = 1
//   wide[i] = (i + 12) in u4 for i in 0..4: wide[3] = 15
//   r      bit i is set on the clock edge for i < 5: 0b0001_1111 = 31

module BlockLoopVariableCast {
    in  clk   : clock
    out lt    : bits<8>
    out inc7  : u4
    out off0  : u8
    out off7  : u8
    out low5  : bits<3>
    out sum7  : u8
    out neg0  : u8
    out neg3  : u8
    out wide3 : u4
    out rl    : bits<8>
    // Every element of each array is an output too (no unused bits).
    out inc_all  : [u4; 8]
    out off_all  : [i8; 8]
    out low_all  : [bits<3>; 8]
    out sum_all  : [u8; 8]
    out neg_all  : [i8; 4]
    out wide_all : [u4; 4]

    wire inc  : [u4; 8]
    wire off  : [i8; 8]
    wire low  : [bits<3>; 8]
    wire sum  : [u8; 8]
    wire neg  : [i8; 4]
    wire wide : [u4; 4]
    reg  r    : bits<8> = 0 as bits<8>

    comb {
        lt = 0 as bits<8>
        for i in 0..8 {
            if (i as u8) < 3 { lt[i] = true }
            inc[i] = (i as u4) + 1
            off[i] = (i as i8) - 4
            low[i] = i as bits<3>
        }
        for i in 0..2 {
            for j in 0..4 {
                sum[i * 4 + j] = (i as u8) + (j as u8)
            }
        }
        for i in -2..2 { neg[i + 2] = i as i8 }
        for i in 0..4 { wide[i] = (i + 12) as u4 }
    }

    on clk {
        for i in 0..8 {
            if (i as u8) < 5 { r[i] <= true }
        }
    }

    inc7  = inc[7]
    off0  = off[0] as u8
    off7  = off[7] as u8
    low5  = low[5]
    sum7  = sum[7]
    neg0  = neg[0] as u8
    neg3  = neg[3] as u8
    wide3 = wide[3]
    rl    = r
    inc_all  = inc
    off_all  = off
    low_all  = low
    sum_all  = sum
    neg_all  = neg
    wide_all = wide
}

test "each cast of the loop variable reads its iteration's value" {
    let dut = BlockLoopVariableCast { };
    step(1);
    assert_eq(dut.lt, 7);
    assert_eq(dut.inc7, 8);
    assert_eq(dut.off0, 252);
    assert_eq(dut.off7, 3);
    assert_eq(dut.low5, 5);
    assert_eq(dut.sum7, 4);
    assert_eq(dut.neg0, 254);
    assert_eq(dut.neg3, 1);
    assert_eq(dut.wide3, 15);
    assert_eq(dut.rl, 31);
}
