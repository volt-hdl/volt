// #490 (ADR-0167 Decision 5): a negative constant shift amount is E2024
// whatever its type; these forms are not negative and compile. as cuts the
// value and ~ inverts in the operand's width (ADR-0167 Decisions 2 and 3):
// (K - 4) as u9 is -1 mod 512 = 511, S as u8 is 255 (the code of E2003's
// help for a signed amount), ~B is 255 - 5 = 250. All are below the
// widths 600 and 300, so there is no W2013 either. Outside a shift amount
// K - 4 follows the type rule of the same expression with signals: in a
// u16 assignment it is 65535, and (K - 4) > 100 compares in 9 bits (511 >
// 100). crates/volt-driver/tests/negative_shift_amount_sim_tests.rs checks
// the values in Verilator.

const K : u8 = 3
const S : i8 = -1
const B : u8 = 5

module ConstShiftAmountTypeRule {
    in  w : uint<600>
    in  x : bits<300>
    out a : uint<600>
    out b : bits<300>
    out c : bits<300>
    out e : u16
    out f : bool

    a = w >> ((K - 4) as u9)
    b = x >> (S as u8)
    c = x >> ~B
    e = K - 4
    f = (K - 4) > 100
}
