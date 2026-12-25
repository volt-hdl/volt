//~ E2003
// #778: `z = X_A` names an enum, not a value. 0.1.25 gave no diagnostic and
// wrote `assign z = X_A;`; in the generated SystemVerilog X_A is the
// constant of the variant `X::A` (`localparam logic [2:0] X_A = 3'd5;`), so
// z was 5 for every x, and Verilator accepted the file. A type has no value:
// an expression takes the type of the value its name stands for
// (type-inference.md 3.2), and an enum's values are its variants. Fixed by
// the pull request that closes #778.
enum X { A = 5, B = 6 }
enum X_A { P, Q }

module M {
    in  x : X
    out k : bool
    out z : u3
    k = x == X::A
    z = X_A
}
