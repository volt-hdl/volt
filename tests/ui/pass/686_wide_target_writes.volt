// #686, #689: a value written to a wider target is computed at its own width
// and then widened, at every place the SystemVerilog generator writes one
// (ADR-0175). A shift and `~` have the type of their operand and do not
// widen (type-inference.md 3.3 and 3.4); a narrower value of the same sign
// is widened to a written target type (section 5, ADR-0041). An input of a
// built-in primitive was written as a bare expression: on the right of an
// assignment to the wider port SystemVerilog computed it at the port's
// width (`a << 4`, a : u8, in a 12-bit `wr_data`: 0xA50 instead of 0x050).
//
// WideWritePrims binds such values to the data input of each single-clock
// primitive, WideWriteCdc to the three two-clock ones. A struct value goes
// in as one packed vector (ADR-0087): a field value narrower than its field
// keeps the other fields in place. The values are checked in Verilator by
// crates/volt-driver/tests/wide_target_write_tests.rs.
domain Wd {
    clock = posedge
    reset = sync active_high
}

domain Rd {
    clock = posedge
    reset = sync active_high
}

struct Tagged {
    tag  : u4
    data : u12
}

module WideWritePrims {
    in  clk : clock
    in  a   : u8
    in  b   : u8
    in  s   : i8
    in  t   : u4
    out sf_shl : u12
    out sf_not : u12
    out sf_sum : u12
    out sf_neg : i12
    out rm_shl : u12
    out rm_not : u12
    out dp_shl : u12
    out dp_not : u12
    out sr_shl : u12
    out sr_not : u12
    out st_tag  : u4
    out st_data : u12

    let f1 = SyncFifo<u12, 2> { clk: clk, wr_data: a << 4, wr_en: true, rd_en: true }
    let f2 = SyncFifo<u12, 2> { clk: clk, wr_data: ~a, wr_en: true, rd_en: true }
    let f3 = SyncFifo<u12, 2> { clk: clk, wr_data: (a + b) << 1, wr_en: true, rd_en: true }
    let f4 = SyncFifo<i12, 2> { clk: clk, wr_data: s << 1, wr_en: true, rd_en: true }
    let m1 = Ram<u12, 4> { clk: clk, addr: 0 as bits<2>, wr_data: a << 4, wr_en: true }
    let m2 = Ram<u12, 4> { clk: clk, addr: 0 as bits<2>, wr_data: ~a, wr_en: true }
    let p = DualPortRam<u12, 4> {
        clk: clk,
        a_addr: 0 as bits<2>, a_wr_data: a << 4, a_wr_en: true,
        b_addr: 1 as bits<2>, b_wr_data: ~a, b_wr_en: true,
    }
    let s1 = ShiftRegister<u12, 2> { clk: clk, data_in: a << 4, shift_en: true }
    let s2 = ShiftRegister<u12, 2> { clk: clk, data_in: ~a, shift_en: true }
    let m3 = Ram<Tagged, 4> {
        clk: clk, addr: 0 as bits<2>, wr_data: Tagged { tag: t, data: a << 4 }, wr_en: true,
    }

    sf_shl = f1.rd_data
    sf_not = f2.rd_data
    sf_sum = f3.rd_data
    sf_neg = f4.rd_data
    rm_shl = m1.rd_data
    rm_not = m2.rd_data
    dp_shl = p.a_rd_data
    dp_not = p.b_rd_data
    sr_shl = s1.data_out
    sr_not = s2.data_out
    st_tag  = m3.rd_data.tag
    st_data = m3.rd_data.data
}

module WideWriteCdc {
    in  wclk : clock @Wd
    in  rclk : clock @Rd
    in  rst  : reset(sync, active_high)
    in  a    : u8 @Wd
    out af_shl : u12 @Rd
    out af_not : u12 @Rd
    out hs_shl : u12 @Rd
    out hs_not : u12 @Rd
    out ap_shl : u12 @Rd
    out ap_not : u12 @Rd

    let f1 = AsyncFifo<u12, 4> { wr_clk: wclk, wr_data: a << 4, wr_en: true, rd_clk: rclk, rd_en: true }
    let f2 = AsyncFifo<u12, 4> { wr_clk: wclk, wr_data: ~a, wr_en: true, rd_clk: rclk, rd_en: true }
    let h1 = HandshakeSync<u12> { src_clk: wclk, data_in: a << 4, send: true, dst_clk: rclk }
    let h2 = HandshakeSync<u12> { src_clk: wclk, data_in: ~a, send: true, dst_clk: rclk }
    let r1 = AsyncDualPortRam<u12, 4> {
        wr_clk: wclk, wr_addr: 0 as bits<2>, wr_data: a << 4, wr_en: true,
        rd_clk: rclk, rd_addr: 0 as bits<2>,
    }
    let r2 = AsyncDualPortRam<u12, 4> {
        wr_clk: wclk, wr_addr: 0 as bits<2>, wr_data: ~a, wr_en: true,
        rd_clk: rclk, rd_addr: 0 as bits<2>,
    }

    af_shl = f1.rd_data
    af_not = f2.rd_data
    hs_shl = h1.data_out
    hs_not = h2.data_out
    ap_shl = r1.rd_data
    ap_not = r2.rd_data
}
