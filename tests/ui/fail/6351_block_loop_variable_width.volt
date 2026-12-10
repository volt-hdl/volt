//~ E2005
// #635: in each iteration of a `for` the loop variable is an unsuffixed
// literal (const-eval.md §8), so `i < 3` compares two unsuffixed literals
// and gets E2005, as `1 < 3` does outside a loop. The diagnostic names the
// loop variable and is reported once for the loop, with the note of a
// module-level `for` (ADR-0172 §4). 0.1.15 gave one E2005 per iteration,
// each naming the substituted value ('0' .. '7'): nine here in `comb`.

module BlockLoopVariableWidth {
    in  clk : clock
    out y : [bool; 8]
    out z : [bool; 8]
    reg r : [bool; 8] = [false; 8]

    comb {
        for i in 0..8 {
            y[i] = false
            if i < 3 { y[i] = true }
            //~^ ERROR cannot determine the width of the loop variable 'i'
            //~| ERROR cannot determine the width of the literal '3'
        }
    }

    on clk {
        for i in 0..8 {
            if i + 1 < 3 { r[i] <= true }
            //~^ ERROR cannot determine the width of an expression built from the loop variable 'i'
            //~| ERROR cannot determine the width of the literal '3'
        }
    }
    z = r
}
