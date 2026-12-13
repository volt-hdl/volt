// A bits<1> value crosses a stage boundary (ADR-0038 §2, #245): the register
// is one bit wide and its zero is `0 as bits<1>`.
pipeline(2) OneBitPipe {
    in  clk : clock
    in  x   : bits<1>
    in  fl  : bool
    out y   : bits<1>

    stage F {
        let a : bits<1> = x
    }
    stage D {
        let b : bits<1> = a
    }

    flush F when fl

    y = stage(D).b
}
