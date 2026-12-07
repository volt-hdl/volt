//~ PASS
// #610: a signed field of a struct read from a built-in primitive's output
// was read as unsigned. The primitive keeps the struct as one packed vector
// (ADR-0087) and its output is read leaf by leaf as a slice
// (`f_rd_data[7:4]`, ADR-0077 Karar 5 rule 9); the slice is unsigned in
// SystemVerilog, so `f.rd_data.x as i8` was zero-extended (-1 read 15) and
// `f.rd_data.x < (0 as i4)` compared unsigned (never true; Verilator
// stopped `volt test` with UNSIGNED), with no diagnostic. The leaf has the
// type of the field (rule 3: an iN field is signed), the same as the
// register leaf `r.x`. Fixed by the pull request that closes #610: a signed
// leaf is read as signed.
struct SP {
    x : i4
    y : u4
}

module M {
    in  clk      : clock
    in  d        : u8
    out via_reg  : i8
    out via_fifo : i8
    out neg_fifo : bool
    out lt_fifo  : bool

    reg r : SP = SP { x: 0, y: 0 }
    on clk {
        r <= d as SP
    }
    let f = SyncFifo<SP, 2> { clk: clk, wr_data: d as SP, wr_en: true, rd_en: true }

    via_reg  = r.x as i8
    via_fifo = f.rd_data.x as i8
    neg_fifo = f.rd_data.x < (0 as i4)
    lt_fifo  = f.rd_data.x < ((-2) as i4)
}

// d = 0xF0: x = 1111 = -1 (ADR-0077 Karar 3: the first field in the high
// bits). -1 as i8 = 1111_1111, read as 255; -1 < 0; not -1 < -2. Four
// steps carry the word through the FIFO (written in one cycle, shown the
// next).
test "minus one" {
    let dut = M { };
    dut.d = 0xF0;
    step(4);
    assert_eq(dut.via_reg, 255);
    assert_eq(dut.via_fifo, 255);
    assert_true(dut.neg_fifo);
    assert_false(dut.lt_fifo);
}

// d = 0x30: x = 0011 = +3: 3 as i8 = 3; not 3 < 0; not 3 < -2 (an unsigned
// compare read -2 as 14 and said 3 < 14).
test "plus three" {
    let dut = M { };
    dut.d = 0x30;
    step(4);
    assert_eq(dut.via_fifo, 3);
    assert_false(dut.neg_fifo);
    assert_false(dut.lt_fifo);
}

// d = 0x90: x = 1001 = -7: -7 as i8 = 1111_1001, read as 249; -7 < -2.
test "minus seven" {
    let dut = M { };
    dut.d = 0x90;
    step(4);
    assert_eq(dut.via_fifo, 249);
    assert_true(dut.neg_fifo);
    assert_true(dut.lt_fifo);
}
