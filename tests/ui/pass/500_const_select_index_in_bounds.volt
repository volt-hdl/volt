// #500 (ADR-0167 Decision 6): an index or a part-select start written as
// a bit, range or part select of a constant gets the bounds check; in
// bounds it reads the bit the constant's bits name. The forms out of bounds
// are tests/ui/fail/500_const_select_index_out_of_bounds.volt.
//
// K = 0xA5 = 1010_0101 (bit 7 first): K[7:6] = 2, K[7:4] = 10, K[2:0] = 5,
// K[1:0] = 1, K[4:3] = 0, K[1] = 0. S : i8 = -91 has the same eight bits
// (256 - 91 = 165 = 0xA5). ARR[1] = 0x5A = 0101_1010: ARR[1][2:1] = 01 =
// 1, ARR[1][4:3] = 11 = 3. The test values below come from these bits by
// hand; crates/volt-driver/tests/const_select_index_tests.rs runs them in
// Verilator. `b[~K[7:6]]` is checked in that file and in the fail file,
// not here: Yosys folds its SystemVerilog at the wrong width (a separate
// issue, whose fix adds the form back).
const K : u8 = 0xA5
const J : u8 = K
const S : i8 = -91
const ARR : [u8; 2] = [0xA5, 0x5A]

module ConstSelectIndexInBounds {
    in  b : u4
    in  c : u8
    in  a : [u8; 4]
    out r_range  : bool
    out r_up     : u4
    out r_down   : u2
    out r_nested : bool
    out r_chain  : bool
    out r_arith  : bool
    out r_cut    : bool
    out r_bit    : bool
    out r_signed : bool
    out r_part   : bool
    out r_array  : u8
    out r_arr0   : u8
    out r_arr2   : u8
    out r_arr3   : u8
    out r_lvalue : u4
    out r_cast   : bool
    out r_elem   : bool

    r_range  = b[K[7:6]]                    // index 2
    r_up     = c[K[1:0] +: 4] as u4         // start 1: c[4:1]
    r_down   = c[K[2:0] -: 2] as u2         // start 5: c[5:4]
    r_nested = b[K[7:4][1:0]]               // 1010[1:0] = 2
    r_chain  = b[J[1:0]]                    // J = K: index 1
    r_arith  = b[(K[1:0] as u2) + 2]        // 1 + 2 = 3
    r_cut    = b[K[7:4] as u4 as u2]        // 10 mod 4 = 2 (W2010)
    r_bit    = b[if K[1] { 3 as u2 } else { 0 as u2 }]  // K[1] = 0: index 0
    r_signed = b[S[1:0]]                    // index 1
    r_part   = b[K[0 +: 2]]                 // K[1:0] = 1
    r_array  = a[K[1:0]]                    // element 1
    r_arr0   = a[K[4:3]]                    // element 0
    r_arr2   = a[K[7:6]]                    // element 2
    r_arr3   = a[ARR[1][4:3]]               // element 3
    r_cast   = b[(K as u8)[7:6]]            // index 2
    r_elem   = b[ARR[1][2:1]]               // index 1
    comb {
        r_lvalue = 0
        r_lvalue[K[1:0]] = true             // bit 1: 0b0010 = 2
    }
}

// b = 0b0101: b[0] = 1, b[1] = 0, b[2] = 1, b[3] = 0.
// c = 0xB6 = 1011_0110: c[4:1] = 1011 = 11, c[5:4] = 11 = 3.
// a = 0x44332211: element i is byte i, a[0] = 0x11, a[1] = 0x22, a[2] =
// 0x33, a[3] = 0x44.
test "in bounds selects read b = 5" {
    let dut = ConstSelectIndexInBounds { };
    dut.b = 5;
    dut.c = 0xB6;
    dut.a = 0x44332211;
    step(1);
    assert_eq(dut.r_range, true);
    assert_eq(dut.r_up, 11);
    assert_eq(dut.r_down, 3);
    assert_eq(dut.r_nested, true);
    assert_eq(dut.r_chain, false);
    assert_eq(dut.r_arith, false);
    assert_eq(dut.r_cut, true);
    assert_eq(dut.r_bit, true);
    assert_eq(dut.r_signed, false);
    assert_eq(dut.r_part, false);
    assert_eq(dut.r_array, 0x22);
    assert_eq(dut.r_arr0, 0x11);
    assert_eq(dut.r_arr2, 0x33);
    assert_eq(dut.r_arr3, 0x44);
    assert_eq(dut.r_lvalue, 2);
    assert_eq(dut.r_cast, true);
    assert_eq(dut.r_elem, false);
}

// b = 0b1010: every bit flips. c = 0x49 = 0100_1001: c[4:1] = 0100 = 4,
// c[5:4] = 00 = 0. a = 0x11223344: a[0] = 0x44, a[1] = 0x33, a[2] = 0x22,
// a[3] = 0x11.
test "in bounds selects read b = 10" {
    let dut = ConstSelectIndexInBounds { };
    dut.b = 10;
    dut.c = 0x49;
    dut.a = 0x11223344;
    step(1);
    assert_eq(dut.r_range, false);
    assert_eq(dut.r_up, 4);
    assert_eq(dut.r_down, 0);
    assert_eq(dut.r_nested, false);
    assert_eq(dut.r_chain, true);
    assert_eq(dut.r_arith, true);
    assert_eq(dut.r_cut, false);
    assert_eq(dut.r_bit, false);
    assert_eq(dut.r_signed, true);
    assert_eq(dut.r_part, true);
    assert_eq(dut.r_array, 0x33);
    assert_eq(dut.r_arr0, 0x44);
    assert_eq(dut.r_arr2, 0x22);
    assert_eq(dut.r_arr3, 0x11);
    assert_eq(dut.r_lvalue, 2);
    assert_eq(dut.r_cast, false);
    assert_eq(dut.r_elem, true);
}
