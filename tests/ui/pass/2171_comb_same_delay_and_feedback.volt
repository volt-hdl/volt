// #217: comb blocks and on blocks whose writes to one target agree in
// delay compile without E5010: two values of the same stage, a literal
// default (literals carry no timing), a hold write `r <= r`, a feedback
// loop through a comb wire (a counter has no fixed delay and is
// unconstrained), and a declared wire over a mix of stages, which is the
// retiming assertion (ADR-0037, type-inference.md §12, ADR-0126).

@strict_timing
module CombSameDelay {
    in  clk : clock
    in  x   : u32
    out y   : u32
    out z   : u32
    out q   : u32
    out f   : u32

    reg a  : Delayed<u32, 1> = 0
    reg a2 : Delayed<u32, 1> = 0
    reg b  : Delayed<u32, 2> = 0
    reg r  : u32 = 0
    reg cnt : u32 = 0
    wire nxt : u32
    on clk {
        a  <= x
        a2 <= x ^ 1
        b  <= a
        if x[0] { r <= a } else if x[1] { r <= a2 } else { r <= r }
        cnt <= nxt
    }

    wire w : u32
    comb { if x[0] { w = a } else { w = a2 } }
    y = w + a

    wire d : u32
    comb {
        d = 0
        if x[2] { d = b }
    }
    z = d + b + r

    comb { if x[3] { nxt = cnt + 1 } else { nxt = 0 } }
    q = nxt

    wire fw : Delayed<u32, 2>
    comb { if x[4] { fw = b } else { fw = a } }
    f = fw
}
