//~ E2023
// #772: `volt build` accepted this base type and wrote the port `o` 2 bits
// wide, without a diagnostic: when the width of the base type did not
// evaluate, the enum got the smallest width that holds its variants. Right
// answer: the encoding width of an enum is its base type (ADR-0074); a
// width that has no value is an error (ADR-0160), E2023 at the division as
// for a port of type `bits<1 / 0>`. The other form of the issue,
// `bits<clog2(16)>` (E2005), is in
// tests/ui/fail/772_enum_base_width_emitter_cannot_fold.volt and in
// crates/volt-driver/tests/enum_base_width_tests.rs. Fixed by the pull
// request that closes #772.
enum E : bits<1 / 0> { X = 1, Y = 2 }

module A {
    in  a : bool
    out o : E
    o = if a { E::X } else { E::Y }
}
