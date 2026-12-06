//~ E2024
// #490 (ADR-0167 Decision 5): a shift amount whose value is known at
// compile time and negative is E2024, whatever its type. With
// const K : u8 = 3, K - 4 has the flexible type u9, not the literal type,
// so the rule of ADR-0149 Decision 6 did not look at it: the emitter wrote
// the constant -1 as the amount, x >> (-1), which SystemVerilog reads as a
// shift by 2^32 - 1, while the same expression with signals gives 511.
// Give the amount its width, x >> ((K - 4) as u9), for the shift by 511.
// A chain of constants (J = K + 1 = 4, L = J) and a generic argument with
// a typed constant (M - N with N : u8 = 4, G<3>) get the same diagnostic.

const K : u8 = 3
const J : u8 = K + 1
const L : u8 = J
const N : u8 = 4

module G<const M : u8> {
    in  x : uint<600>
    out y : uint<600>

    y = x >> (M - N)
    //~^ ERROR invalid shift amount: -1
}

module NegativeConstShiftAmount {
    in  w : uint<600>
    out a : uint<600>
    out b : uint<600>
    out c : uint<600>
    out d : uint<600>
    out e : uint<600>

    a = w >> (K - 4)
    //~^ ERROR invalid shift amount: -1
    b = w << (K - 4)
    //~^ ERROR invalid shift amount: -1
    c = w >> (J - 6)
    //~^ ERROR invalid shift amount: -2
    d = w >> (L - 5)
    //~^ ERROR invalid shift amount: -1
    let g = G<3> { x: w }
    e = g.y
}
