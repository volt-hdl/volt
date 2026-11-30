// sync() sources whose clock domain inference knows, in every form the
// constraint model used to miss (#372, #421, ADR-0153): nine lets, an
// instance output bound by a let, a wire driven in a comb block, a port
// annotated with a clock port's name and a let over it, and a register on a
// clock port
// annotated with another clock port (`c1 : clock @a_clk`, domain A). Each
// bridge into b_clk is constrained from A's period in the .xdc, c1 gets its
// create_clock, and the port annotated `@a_clk` is captured by `sync_d_src`
// (ADR-0054); the constraint files name that cell, and the timing job's
// sweep reads this design into OpenSTA.

domain A { clock = posedge, reset = none, frequency = 100.mhz, }
domain B { clock = posedge, reset = none, frequency = 50.mhz, }

module Src {
    in  clk : clock @A
    in  d   : bool  @A
    out o   : bool  @A

    reg r : bool = false
    on clk {
        r <= d
    }
    o = r
}

pub module SyncSourceForms {
    in  a_clk : clock @A
    in  b_clk : clock @B
    in  c1    : clock @a_clk
    in  d     : bool  @a_clk
    in  e     : bool  @A
    out y9    : bool  @B
    out yi    : bool  @B
    out yw    : bool  @B
    out yd    : bool  @B
    out yl    : bool  @B
    out yq    : bool  @B
    out n     : u8    @A

    reg r : bool = false
    on a_clk {
        r <= e
    }

    let l1 = r
    let l2 = l1
    let l3 = l2
    let l4 = l3
    let l5 = l4
    let l6 = l5
    let l7 = l6
    let l8 = l7
    let l9 = l8
    y9 = sync(l9, b_clk)

    let s  = Src { clk: a_clk, d: e }
    let so = s.o
    yi = sync(so, b_clk)

    wire w : bool
    comb {
        w = !r
    }
    yw = sync(w, b_clk)

    yd = sync(d, b_clk)

    let dl = d && r
    yl = sync(dl, b_clk)

    reg n_r : u8 = 0
    reg q_r : bool = false
    on c1 {
        n_r <= n_r + 1
        q_r <= e
    }
    n = n_r
    yq = sync(q_r, b_clk)
}
