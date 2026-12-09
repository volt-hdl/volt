// #634: a widening `as` of an enum-valued `match` or `if` whose SV is a
// nested `?:` (three or more arms, `else if`, an arm that is itself an
// `if` or a `match`). The enum code is zero-extended (ADR-0074 Karar 3,
// rule 5). The emitter wrote `8'(((s == 2'd0) ? E_A : (s == 2'd1) ? E_B :
// E_C))`; Verilator widened the outer `?:` to the cast width and reported
// WIDTHEXPAND for the enum constants of the inner one, so `volt test`
// stopped. The value was right. The operand is now kept at the enum's
// width before the widening cast.
//
// The forms below are the issue's five, a nested `if` and `match`, a cast
// to `bits<N>`, a three-bit enum, an enum with explicit values, the cast
// as an operand, and the cast in a fn body. Their values and a clean
// `verilator --lint-only -Wall` are checked in
// crates/volt-driver/tests/enum_cast_width_tests.rs.

enum E { A, B, C }
enum E3 { P, Q, R, S, T }
enum F : u4 { X = 3, Y = 9, Z = 12 }

fn code(s: u2) -> u8 {
    (match s { 0 => E::A, 1 => E::B, _ => E::C }) as u8
}

module EnumCastNested {
    in  s   : u2
    in  t   : u2
    in  s3  : u3
    in  c   : bool
    in  d   : bool
    in  e   : E
    out m3  : u8
    out if3 : u8
    out m2  : u8
    out if2 : u8
    out sc  : u8
    out nif : u8
    out nm  : u8
    out bt  : bits<8>
    out e3w : u8
    out fw  : u8
    out ex  : u8
    out fnv : u8

    m3  = (match s { 0 => E::A, 1 => E::B, _ => E::C }) as u8
    if3 = (if c { E::A } else if d { E::B } else { E::C }) as u8
    m2  = (match s { 0 => E::A, _ => E::B }) as u8
    if2 = (if c { E::A } else { E::B }) as u8
    sc  = (if c { e } else { E::B }) as u8
    nif = (if c { if d { E::A } else { E::B } } else { E::C }) as u8
    nm  = (match s { 0 => E::A, _ => match t { 0 => E::B, _ => E::C } }) as u8
    bt  = (match s { 0 => E::A, 1 => E::B, _ => E::C }) as bits<8>
    e3w = (match s3 { 0 => E3::P, 1 => E3::Q, 2 => E3::R, 3 => E3::S, _ => E3::T }) as u8
    fw  = (match s { 0 => F::X, 1 => F::Y, _ => F::Z }) as u8
    ex  = (match s { 0 => E::A, 1 => E::B, _ => E::C }) as u8 + 1
    fnv = code(s)
}
