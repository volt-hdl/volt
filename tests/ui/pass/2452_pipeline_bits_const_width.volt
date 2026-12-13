// A bits<W> value, W a constant, crosses two stage boundaries (ADR-0038 §2,
// #245): the register chain f_a_r, d_a_r is bits<W>, and its zero is
// `0 as bits<W>`.
const W : u32 = 12

pipeline(3) ConstWidthPipe {
    in  clk : clock
    in  x   : bits<W>
    out y   : bits<W>

    stage F {
        let a : bits<W> = x
    }
    stage D {
        let b : bits<W> = a
    }
    stage E {
        let c : bits<W> = a ^ b
    }

    y = stage(E).c
}
