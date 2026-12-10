//~ E2005
// #635: a module-level `for` puts each iteration's value as an unsuffixed
// literal in place of the loop variable (ADR-0056), so `i < 3` gets E2005
// as `1 < 3` does. The diagnostic names the loop variable, not the value,
// and its copies fold into one with the note "reported once; occurs in N
// unrolled 'for' iterations" (ADR-0068). 0.1.15 gave one E2005 per
// iteration, each naming the substituted value.

module ModuleLoopVariableWidth {
    out y : [bool; 8]
    out z : [bool; 4]

    for i in 0..8 {
        y[i] = i < 3
        //~^ ERROR cannot determine the width of the loop variable 'i'
        //~| ERROR cannot determine the width of the literal '3'
    }
    for i in 0..2 {
        for j in 0..2 {
            z[i * 2 + j] = i < j
            //~^ ERROR cannot determine the width of the loop variable 'i'
            //~| ERROR cannot determine the width of the loop variable 'j'
        }
    }
}
