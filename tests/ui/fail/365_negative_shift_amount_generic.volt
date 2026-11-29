//~ E2024
// #488 (ADR-0149 Karar 6): a shift amount whose value is known at compile
// time and negative is E2024. SystemVerilog reads a shift amount as an
// unsigned number, so x >> -1 shifted by 2^32 - 1 without a diagnostic and
// gave 0. Write a non-negative amount, or the other shift operator for the
// other direction (x << 1 for x >> -1).
// A generic const K : i8 stays a literal (ADR-0148): G<-1> makes x >> K a
// shift by -1.

module G<const K : i8> {
    in  x : u8
    out y : u8

    y = x >> K
    //~^ ERROR invalid shift amount: -1
}

module Top {
    in  x : u8
    out a : u8

    let g = G<-1> { x: x }
    a = g.y
}
