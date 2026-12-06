//~ PASS
// #604: the bit inverse of a range select of a constant was written as
// `~(2'((8'hA5) >> 6))`. The SystemVerilog is valid and Verilator reads it
// as IEEE 1800 does (`~2'b10 = 2'b01`), but Yosys 0.66 takes the width of
// the operand of a narrowing size cast (8 bits here) into its context: the
// `~` ran at 8 bits, so `volt verify` and synthesis saw z = 0 and read r
// from an index out of range (x), with no diagnostic. On 0.1.13 `volt
// verify` reported E5001 for the invariants below, and verified their
// negation.
// Right answer (type-inference §3.4 and §3.5: a range select of a u8 is
// bits<N>, `~` keeps its operand's type): K = 0xA5 = 1010_0101, so
// K[7:6] = 10 and ~K[7:6] = 01 = 1; z is true and r reads b[1]. Fixed by
// the pull request that closes #604, which writes a size cast at its own
// width around an operation whose value depends on its width when its
// operand holds a narrowing size cast (`2'(~(2'((8'hA5) >> 6)))`).
// `crates/volt-driver/tests/narrowing_cast_yosys_tests.rs` runs this file
// with sby.
const K : u8 = 0xA5

module ConstRangeSelectBitNot {
    in  _clk : clock
    in  b    : u4
    out z    : bool
    out r    : bool

    z = ~K[7:6] == (1 as bits<2>)
    r = b[~K[7:6]]

    invariant: z
    invariant: r == b[1]
}

test "the inverse of K[7:6] is 1" {
    let dut = ConstRangeSelectBitNot { };
    dut.b = 0x0;
    step(1);
    // ~K[7:6] = ~10 = 01 = 1 (bits<2>).
    assert_true(dut.z);
}

test "the index reads bit 1" {
    let dut = ConstRangeSelectBitNot { };
    dut.b = 0x2;
    step(1);
    // b = 0010: bit 1 is 1.
    assert_true(dut.r);
    dut.b = 0xD;
    step(1);
    // b = 1101: bit 1 is 0; bit 0, 2 and 3 are 1, so a read of any other
    // bit would give 1.
    assert_false(dut.r);
}
