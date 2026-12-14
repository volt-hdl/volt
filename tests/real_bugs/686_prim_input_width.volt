//~ PASS
// #686: an input of a built-in primitive was written into the generated
// SystemVerilog as a bare expression. On the right of an assignment to the
// wider port SystemVerilog widens the operands before it computes, so
// `a << 4` (a : u8) bound to a 12-bit `wr_data` kept the bits a u8 shift
// drops: the FIFO stored 0xA50 for a = 0xA5, with no diagnostic, while
// `direct = a << 4` gave 0x050. A shift and `~` have the type of their
// operand and do not widen (type-inference.md 3.3, "Kaydırma: Sol
// Operandın Tipi", and 3.4), and a narrower value of the same sign is
// widened to a written target type (section 5, ADR-0041). A struct value
// goes to a primitive as one packed vector (ADR-0087): a field value
// narrower than its field was written at its own width, and the fields
// before it moved down (`Tagged { tag: t, data: a }` read tag = 0).
// Fixed by the pull request that closes #686: an input of a primitive and
// a field of the packed vector are written like a binding of a user
// module's port, computed at their own width and then widened (ADR-0175).
struct Tagged {
    tag  : u4
    data : u12
}

module M {
    in  clk : clock
    in  a   : u8
    in  t   : u4
    out fifo_shl : u12
    out fifo_not : u12
    out ram_shl  : u12
    out ram_not  : u12
    out st_tag   : u4
    out st_data  : u12

    let f1 = SyncFifo<u12, 2> { clk: clk, wr_data: a << 4, wr_en: true, rd_en: true }
    let f2 = SyncFifo<u12, 2> { clk: clk, wr_data: ~a, wr_en: true, rd_en: true }
    let m1 = Ram<u12, 4> { clk: clk, addr: 0 as bits<2>, wr_data: a << 4, wr_en: true }
    let m2 = Ram<u12, 4> { clk: clk, addr: 0 as bits<2>, wr_data: ~a, wr_en: true }
    let f3 = SyncFifo<Tagged, 2> {
        clk: clk, wr_data: Tagged { tag: t, data: a }, wr_en: true, rd_en: true,
    }

    fifo_shl = f1.rd_data
    fifo_not = f2.rd_data
    ram_shl  = m1.rd_data
    ram_not  = m2.rd_data
    st_tag   = f3.rd_data.tag
    st_data  = f3.rd_data.data
}

// a = 0xA5 = 1010_0101. `a << 4` is a u8: 0101_0000 = 0x50 = 80 (the high
// nibble 1010 is shifted out; at 12 bits it stayed, 0xA50 = 2640). `~a` is
// a u8: 0101_1010 = 0x5A = 90 (at 12 bits 0xF5A = 3930). The struct: tag =
// 9, data = 0xA5 widened to u12 = 165. Four steps carry a word through a
// single-clock primitive.
test "a5" {
    let dut = M { };
    dut.a = 0xA5;
    dut.t = 9;
    step(4);
    assert_eq(dut.fifo_shl, 80);
    assert_eq(dut.fifo_not, 90);
    assert_eq(dut.ram_shl, 80);
    assert_eq(dut.ram_not, 90);
    assert_eq(dut.st_tag, 9);
    assert_eq(dut.st_data, 165);
}

// a = 0xFF: `a << 4` = 0xF0 = 240 (the issue's example; at 12 bits 0xFF0 =
// 4080), `~a` = 0x00 = 0 (at 12 bits 0xF00 = 3840); tag = 3, data = 255.
test "ff" {
    let dut = M { };
    dut.a = 0xFF;
    dut.t = 3;
    step(4);
    assert_eq(dut.fifo_shl, 240);
    assert_eq(dut.fifo_not, 0);
    assert_eq(dut.ram_shl, 240);
    assert_eq(dut.ram_not, 0);
    assert_eq(dut.st_tag, 3);
    assert_eq(dut.st_data, 255);
}
