// #618: an element select of an array value that is not a named signal of
// the module selected a bit instead of the element. An array field of a
// struct read from a built-in primitive's output or from a cast `raw as P`
// is a slice of the packed vector (ADR-0077 Karar 5, rule 9; ADR-0087),
// and an array output of an instance (an array port, or the array field of
// a struct port) is the instance's output wire; the element select of
// either was written as a bit select (`f_rd_data[7:0] >> 1` cut to one
// bit, `u_o_a[1]`), where a register or a port of the module selects the
// element (`r_a[4 +: 4]`). An array is a packed vector with element 0 in
// the low bits (ADR-0056): element i of `[T; N]` is bits
// `[W*i +: W]`, a signed element read as signed.
//
// ArrayFieldPrims reads the element at the output of the four single-clock
// primitives, ArrayFieldCdc at the three two-clock ones, ArrayFieldForms
// the other forms of the same reading: a cast written in the source, a
// field that does not start at bit 0, an instance output, an `if` and a
// `match` over struct registers, `prev()` of a struct, and signed elements.
// The values are checked in Verilator by
// crates/volt-driver/tests/struct_array_field_element_tests.rs.
struct UA {
    a : [u4; 2]
}

struct UO {
    a : [u4; 2]
    t : u4
}

struct SA {
    a : [i4; 2]
}

domain Wd {
    clock = posedge
    reset = sync active_high
}

domain Rd {
    clock = posedge
    reset = sync active_high
}

module ArrayOut {
    in  d : u8
    out o : UA
    out v : [u4; 2]
    out s : [i4; 2]
    o = d as UA
    v[0] = d[3:0] as u4
    v[1] = d[7:4] as u4
    s[0] = d[3:0] as i4
    s[1] = d[7:4] as i4
}

module ArrayFieldPrims {
    in  clk : clock
    in  d   : u8
    in  i   : bits<1>
    out sf_c : u4
    out sf_v : u4
    out rm_c : u4
    out rm_v : u4
    out dp_c : u4
    out dp_v : u4
    out sr_c : u4
    out sr_v : u4

    let f = SyncFifo<UA, 2> { clk: clk, wr_data: d as UA, wr_en: true, rd_en: true }
    let m = Ram<UA, 4> { clk: clk, addr: 0 as bits<2>, wr_data: d as UA, wr_en: true }
    let p = DualPortRam<UA, 4> {
        clk: clk,
        a_addr: 0 as bits<2>, a_wr_data: d as UA, a_wr_en: true,
        b_addr: 0 as bits<2>, b_wr_data: d as UA, b_wr_en: false,
    }
    let s = ShiftRegister<UA, 2> { clk: clk, data_in: d as UA, shift_en: true }

    sf_c = f.rd_data.a[1]
    sf_v = f.rd_data.a[i]
    rm_c = m.rd_data.a[1]
    rm_v = m.rd_data.a[i]
    dp_c = p.a_rd_data.a[1]
    dp_v = p.a_rd_data.a[i]
    sr_c = s.data_out.a[1]
    sr_v = s.data_out.a[i]
}

module ArrayFieldCdc {
    in  wclk : clock @Wd
    in  rclk : clock @Rd
    in  rst  : reset(sync, active_high)
    in  d    : u8 @Wd
    in  i    : bits<1> @Rd
    out af_c : u4 @Rd
    out af_v : u4 @Rd
    out hs_c : u4 @Rd
    out hs_v : u4 @Rd
    out ap_c : u4 @Rd
    out ap_v : u4 @Rd

    let f = AsyncFifo<UA, 4> { wr_clk: wclk, wr_data: d as UA, wr_en: true, rd_clk: rclk, rd_en: true }
    let h = HandshakeSync<UA> { src_clk: wclk, data_in: d as UA, send: true, dst_clk: rclk }
    let a = AsyncDualPortRam<UA, 4> {
        wr_clk: wclk, wr_addr: 0 as bits<2>, wr_data: d as UA, wr_en: true,
        rd_clk: rclk, rd_addr: 0 as bits<2>,
    }

    af_c = f.rd_data.a[1]
    af_v = f.rd_data.a[i]
    hs_c = h.data_out.a[1]
    hs_v = h.data_out.a[i]
    ap_c = a.rd_data.a[1]
    ap_v = a.rd_data.a[i]
}

module ArrayFieldForms {
    in  clk : clock
    in  c   : bool
    in  k   : u2
    in  d   : u8
    in  dw  : u12
    in  i   : bits<1>
    out cast_c  : u4
    out cast_v  : u4
    out off_c   : u4
    out off_v   : u4
    out offf_c  : u4
    out inst_c  : u4
    out inst_v  : u4
    out plain_c : u4
    out plain_v : u4
    out if_c    : u4
    out match_c : u4
    out sf_s    : i8
    out cast_s  : i8
    out inst_s  : i8
    out rest_t  : u4
    out rest_s  : i4

    reg r  : UA = UA { a: [0, 0] }
    reg r2 : UA = UA { a: [0, 0] }
    on clk {
        r <= d as UA
        r2 <= d as UA
    }
    let u  = ArrayOut { d: d }
    let fo = SyncFifo<UO, 2> { clk: clk, wr_data: dw as UO, wr_en: true, rd_en: true }
    let fs = SyncFifo<SA, 2> { clk: clk, wr_data: d as SA, wr_en: true, rd_en: true }

    cast_c  = (d as UA).a[1]
    cast_v  = (d as UA).a[i]
    off_c   = (dw as UO).a[1]
    off_v   = (dw as UO).a[i]
    offf_c  = fo.rd_data.a[1]
    inst_c  = u.o.a[1]
    inst_v  = u.o.a[i]
    plain_c = u.v[1]
    plain_v = u.v[i]
    if_c    = (if c { r } else { r2 }).a[1]
    match_c = (match k { 0 => r, _ => r2 }).a[1]
    sf_s    = fs.rd_data.a[1] as i8
    cast_s  = (d as SA).a[1] as i8
    inst_s  = u.s[1] as i8
    rest_t  = fo.rd_data.a[0] ^ fo.rd_data.t
    rest_s  = fs.rd_data.a[0] ^ u.s[0]

    invariant: prev(r).a[1] == prev(r.a[1])
}
