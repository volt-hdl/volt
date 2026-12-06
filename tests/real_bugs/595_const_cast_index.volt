//~ PASS
// #595: an index written as a cast of a constant (`x[K as u3]` with
// `const K : i8`) passed `volt check` and `volt build` with exit code 0,
// but the generated SystemVerilog selected bits of the literal the
// constant folds to: `x[(-8'sd1)[2:0]]` for K = -1, `x[8'sd1[2:0]]` for
// K = 1. SystemVerilog selects bits of a name, not of a literal, so
// Verilator and Yosys rejected the file and `volt test` stopped there.
// Right answer: `as u3` keeps the low three bits of the value
// (type-inference §3.6, ADR-0115; ADR-0167 Decision 2 gives the same value
// to the type checker): -1 is 1111_1111 in i8, its low three bits are 111,
// so -1 as u3 = 7; 1 as u3 = 1. Both are indices of a u8 (0..7), so the
// design is valid and reads bits 7 and 1. An explicit error, not a silent
// wrong result; the test blocks pin the value. Fixed by the pull request
// that closes #595.
const K : i8 = -1
const J : i8 = 1

module ConstCastIndex {
    in  x : u8
    out y : bool
    out z : bool
    y = x[K as u3]
    z = x[J as u3]
}

test "only bit 7 set" {
    let dut = ConstCastIndex { };
    dut.x = 0x80;
    step(1);
    // x = 1000_0000: bit 7 (y) is 1, bit 1 (z) is 0.
    assert_true(dut.y);
    assert_false(dut.z);
}

test "only bit 1 set" {
    let dut = ConstCastIndex { };
    dut.x = 0x02;
    step(1);
    // x = 0000_0010: bit 7 (y) is 0, bit 1 (z) is 1.
    assert_false(dut.y);
    assert_true(dut.z);
}

test "every bit but 7 and 1 set" {
    let dut = ConstCastIndex { };
    dut.x = 0x7D;
    step(1);
    // x = 0111_1101: bits 7 and 1 are 0. A cut to bit 0 or bit 6 would
    // read 1 here.
    assert_false(dut.y);
    assert_false(dut.z);
}
