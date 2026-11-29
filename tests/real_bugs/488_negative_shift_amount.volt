//~ E2024
// #488: a shift amount whose value is known at compile time and negative
// compiled with no diagnostic. ADR-0149 rejects a shift amount of a signed
// integer type (E2003); the rule looks at the type, and an unsuffixed
// literal has the literal type, so x >> -1 and x << -1 were accepted. A
// generic const K : i8 stays a literal too (ADR-0148 Decision 3), so G<-1>
// with x >> K was accepted as well. The emitter wrote x >> -1, x << -1 and
// s >>> -1; SystemVerilog reads a shift amount as an unsigned number, the
// 32-bit -1 as 2^32 - 1, so for x : u8 = 151 and s : i8 the design below
// gave x >> -1 = 0, x << -1 = 0 and s >> -1 = -1 (measured in the fix of
// #480 with Verilator 5.054). In constant evaluation the same negative
// amount was already E2024 (const C : u8 = 1 << -1). Right answer
// (ADR-0149 Decision 6, the maintainer's decision on #488, 2026-11-29): a
// shift amount whose value is known at compile time and negative is E2024,
// as x[-1] is E2006 for an index. Write a non-negative amount, or the other
// shift operator for the other direction (x << 1 for x >> -1). Fixed by
// the pull request that closes #488. The design is rejected, so it carries
// no test block; the help's code is checked in Verilator by
// crates/volt-driver/tests/negative_shift_amount_sim_tests.rs.

module G<const K : i8> {
    in  x : u8
    out y : u8

    y = x >> K
}

module NegativeShiftAmount {
    in  x : u8
    in  s : i8
    out a : u8
    out b : u8
    out c : i8
    out d : u8

    a = x >> -1
    b = x << -1
    c = s >> -1
    let g = G<-1> { x: x }
    d = g.y
}
