//~ E2003
// #480: a shift amount of a signed integer type compiled with no
// diagnostic and shifted by the wrong amount. SystemVerilog reads a shift
// amount as an unsigned number; spec type-inference.md sec. 3.3 asked the
// amount only to be numeric, and ADR-0120 says what a shift by the width or
// more gives, not a negative amount. The emitter wrote `x >> i`, `x << i`
// and `s >>> i`, so for i : i3 = -1 (the bits 111) the design below shifted
// by 7: x >> i was x >> 7, x << i was x << 7 and s >> i was s >>> 7; for
// j : i4 = -1 the amount was 15, the u8 result 0 and the signed result the
// sign bits (measured in the fix of #475 with volt test in Verilator 5.054,
// ADR-0147 "Sınırlar"). The same value -1 gave a different result for each
// width of the amount. Right answer (ADR-0149, the maintainer's decision on
// #480, 2026-11-28): a shift amount whose type is a signed integer is
// E2003, like a signed index (ADR-0147); the rule looks at the type, so an
// iN amount whose value is never negative is rejected too. Convert the
// amount explicitly to an unsigned number of the same width:
// `x >> (i as u3)` shifts by 7 for i = -1, as before, but the source says
// so. Fixed by the pull request that closes #480. The design is rejected,
// so it carries no test block; the conversion of the help is checked in
// Verilator by crates/volt-driver/tests/signed_shift_amount_sim_tests.rs.

module SignedShiftAmount {
    in  i : i3
    in  j : i4
    in  x : u8
    in  s : i8
    out a : u8
    out b : u8
    out c : i8
    out d : u8

    a = x >> i
    b = x << i
    c = s >> i
    d = x >> j
}
