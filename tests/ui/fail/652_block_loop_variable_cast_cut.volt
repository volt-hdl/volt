//~ W2010
// #652: a cast of the loop variable in a `for` in `comb` or `on` takes the
// iteration's value at the target width, as an unsuffixed literal does
// (const-eval.md §8, type-inference.md §3.6). A value that does not fit
// keeps its low bits with W2010 (ADR-0115), in each iteration where it does
// not fit, as in a module-level `for`: 16 as u4 keeps 0x0, 17 keeps 0x1.
// 0.1.16 gave two E2005 in `comb` and `on` and no W2010.

module BlockLoopVariableCastCut {
    in  clk : clock
    out a   : [u4; 4]
    out b   : [u4; 4]
    out c   : [u4; 4]
    reg r   : [u4; 4] = [0 as u4; 4]

    comb {
        for i in 14..18 { a[i - 14] = i as u4 }
        //~^ WARNING the literal 16 does not fit in u4; the cast keeps its low 4 bits (0x0)
        //~| WARNING the literal 17 does not fit in u4; the cast keeps its low 4 bits (0x1)
    }

    on clk {
        for i in 14..18 { r[i - 14] <= i as u4 }
        //~^ WARNING the literal 16 does not fit in u4; the cast keeps its low 4 bits (0x0)
        //~| WARNING the literal 17 does not fit in u4; the cast keeps its low 4 bits (0x1)
    }
    b = r

    for i in 14..18 { c[i - 14] = i as u4 }
    //~^ WARNING the literal 16 does not fit in u4; the cast keeps its low 4 bits (0x0)
    //~| WARNING the literal 17 does not fit in u4; the cast keeps its low 4 bits (0x1)
}
