//~ E2024
// #490: an unsigned constant expression whose value goes below zero
// compiled without a diagnostic as a shift amount. With const K : u8 = 3,
// the constant evaluator reads K - 4 as -1; the type of K - 4 is the
// flexible u9, not the literal type, so the negative amount rule of
// ADR-0149 Decision 6 did not look at it. The emitter wrote the amount as
// the bare -1, (w >> (-1)), which SystemVerilog reads as a shift by
// 2^32 - 1: bit 88 of the 600-bit w below was 0 in volt test (Verilator
// 5.054, measured on main 13847f84), where the same subtraction with
// signals (a = 3, b = 4) shifts by 511 and gives 1. Right answer
// (ADR-0167 Decision 5, the maintainer's decision of 2026-12-04): a shift
// amount whose value is known at compile time and negative is E2024,
// whatever its type. Give the amount its width, w >> ((K - 4) as u9), for
// the shift by 511. Fixed by the pull request that closes #490. The design
// is rejected, so it carries no test block; the shift by 511 is checked in
// Verilator by crates/volt-driver/tests/negative_shift_amount_sim_tests.rs.

const K : u8 = 3

module NegativeConstShiftAmount {
    in  t : bool
    out b : bool

    let one : uint<600> = if t { 1 } else { 0 }
    let w : uint<600> = one << 599
    b = (w >> (K - 4))[88]
}
