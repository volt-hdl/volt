//~ W2010
//~ E2022
// #422: the type checker's constant evaluator ignored `as`, took `~` at an
// unbounded width and let `<<` push a value bit into the sign bit of its
// 128-bit integer, so the checks that read a constant's value saw a value
// the hardware never has. On 0.1.13:
// - x << (9 as u3) gave W2010 and W2013 "shift amount 9 exceeds"; the cast
//   leaves 9 mod 8 = 1 (the emitter already shifted by 1);
// - w[~K] with K : u8 = 5 gave E2006 "index -6"; ~K in u8 is
//   255 - 5 = 250, an index of bits<300>;
// - x >> (1 << 127) gave E2024 "invalid shift amount: -2^127"; 1 << 127 is
//   2^127, which does not fit the evaluator's range (const-eval §1): an
//   overflow, E2022, not a negative amount.
// Right answer (ADR-0167 Decisions 2, 3 and 4; type-inference §3.6,
// ADR-0115): every check sees the value that `as` cuts (W2010 still says
// that it cuts), `~` works in the width of its operand's type, and a `<<`
// that loses a value bit is an overflow (E2022). The expected codes are
// exactly W2010 (9 as u3) and E2022 (1 << 127); a, b and c themselves are
// correct. Fixed by the pull request for #422 (wrong diagnostics, not a
// silent wrong result; the maintainer asked for the reproduction).

const K : u8 = 5

module ConstCastBitNotShl {
    in  x : u8
    in  w : bits<300>
    out a : u8
    out b : bool
    out c : u8

    a = x << (9 as u3)
    b = w[~K]
    c = x >> (1 << 127)
}
