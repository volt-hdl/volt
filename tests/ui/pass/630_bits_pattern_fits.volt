// #630 (ADR-0173): an integer pattern that fits a bits<N> subject
// (0..2^N - 1) or a bool subject (0..=1) stays accepted, as in
// instruction decoders (`match instr[6:0] { 0x33 => .. }`). The patterns
// that do not fit are E2010: tests/ui/fail/630_* and 630?_*.
//
// The test values come from the patterns by hand: the earliest arm whose
// value equals the subject is taken, `_` takes the rest. They run in
// Verilator from crates/volt-driver/tests/bits_pattern_fits_tests.rs.
// `rest` reads the bits outside the select, so every input bit is used
// (Verilator lint, output_net_tests).

const SEVEN : u16 = 7
const ONE   : u8 = 1

module BitsPatternFits {
    in  bt    : bits<3>
    in  b     : bool
    in  instr : u32
    out y     : u3
    out z     : u2
    out t     : u2
    out k     : u2
    out op    : u2
    out rest  : bits<25>

    y = match bt { 0 => 1, 5 => 2, 0x7 => 3, 0b110 => 4, 2 | 3 => 5, _ => 6 }
    z = match b { 0 => 1, 1 => 2, _ => 3 }
    t = match b { true => 1, false => 2, _ => 3 }
    k = match b { ONE => 1, _ => 2 }
    op = match instr[6:0] { 0x33 => 1, 0x13 => 2, SEVEN => 3, _ => 0 }
    rest = instr[31:7]
}

// bt = 5: the arm `5 => 2`. b = true is 1: `1 => 2`, `true => 1`,
// `ONE => 1`. instr = 0x33: instr[6:0] = 0x33, `0x33 => 1`.
test "bt = 5, b = true, opcode 0x33" {
    let dut = BitsPatternFits { };
    dut.bt = 5;
    dut.b = true;
    dut.instr = 0x33;
    step(1);
    assert_eq(dut.y, 2);
    assert_eq(dut.z, 2);
    assert_eq(dut.t, 1);
    assert_eq(dut.k, 1);
    assert_eq(dut.op, 1);
}

// bt = 3: `2 | 3 => 5`. b = false is 0: `0 => 1`, `false => 2`, `_ => 2`.
// instr = 0x80013: instr[6:0] = 0x13 (bit 19 is outside the select),
// `0x13 => 2`; rest = instr[31:7] = 0x80013 >> 7 = 0x1000 (bit 19 is bit 12).
test "bt = 3, b = false, opcode 0x13" {
    let dut = BitsPatternFits { };
    dut.bt = 3;
    dut.b = false;
    dut.instr = 0x80013;
    step(1);
    assert_eq(dut.y, 5);
    assert_eq(dut.z, 1);
    assert_eq(dut.t, 2);
    assert_eq(dut.k, 2);
    assert_eq(dut.op, 2);
    assert_eq(dut.rest, 0x1000);
}

// bt = 7: `0x7 => 3`; bt = 6: `0b110 => 4`; bt = 1 names no arm: `_ => 6`.
// instr = 0x87: instr[6:0] = 0x07 = SEVEN, `SEVEN => 3`; instr = 0x133:
// instr[6:0] = 0x33, `0x33 => 1`; instr = 0x7F names no arm: `_ => 0`.
test "every other arm" {
    let dut = BitsPatternFits { };
    dut.b = false;
    dut.bt = 7;
    dut.instr = 0x87;
    step(1);
    assert_eq(dut.y, 3);
    assert_eq(dut.op, 3);
    dut.bt = 6;
    dut.instr = 0x133;
    step(1);
    assert_eq(dut.y, 4);
    assert_eq(dut.op, 1);
    dut.bt = 1;
    dut.instr = 0x7F;
    step(1);
    assert_eq(dut.y, 6);
    assert_eq(dut.op, 0);
}
