// #610: a signed field (iN, sint<N>, Trit) of a struct value that is not a
// signal of its own was read as unsigned. A built-in primitive keeps a
// struct `T` as one packed vector (ADR-0087), and its output, like a cast
// `raw as P` written in the source, is read leaf by leaf as a slice
// `raw[7:4]` (ADR-0077 Karar 5, rule 9). The slice of a vector is
// unsigned in SystemVerilog, while the leaf is signed (rule 3: a signed
// field is `logic signed`, a Trit two signed bits), so `x as i8` was
// zero-extended and `x < 0` compared unsigned: never true, and Verilator
// stopped `volt test` with UNSIGNED. A signed leaf is now read as signed,
// the same reading as a port or a register leaf (`$signed(raw[7:4])`, the
// same-width sign reinterpretation of sv-mapping, ADR-0036).
//
// SignedFieldPrims reads the field at the output of the four single-clock
// primitives, SignedFieldCdc at the three two-clock ones, and
// SignedFieldForms the other forms of the same reading: a cast written in
// the source, an i1, a sint<4>, a nested and a Trit leaf and an `if` arm.
// The values are checked in Verilator by
// crates/volt-driver/tests/prim_struct_signed_field_tests.rs.
struct SP {
    x : i4
    y : u4
}

struct S1 {
    b : i1
    z : u7
}

struct SN {
    x : sint<4>
    y : u4
}

struct Q {
    s : SP
    z : u4
}

struct ST {
    t : Trit
    z : u6
}

domain Wd {
    clock = posedge
    reset = sync active_high
}

domain Rd {
    clock = posedge
    reset = sync active_high
}

module SignedFieldPrims {
    in  clk : clock
    in  d   : u8
    out sf_w   : i8
    out sf_lt0 : bool
    out sf_ltn : bool
    out sf_add : i8
    out rm_w   : i8
    out rm_lt0 : bool
    out rm_ltn : bool
    out rm_add : i8
    out dp_w   : i8
    out dp_lt0 : bool
    out dp_ltn : bool
    out dp_add : i8
    out sr_w   : i8
    out sr_lt0 : bool
    out sr_ltn : bool
    out sr_add : i8
    out y_all  : u4

    let f = SyncFifo<SP, 2> { clk: clk, wr_data: d as SP, wr_en: true, rd_en: true }
    let m = Ram<SP, 4> { clk: clk, addr: 0 as bits<2>, wr_data: d as SP, wr_en: true }
    let p = DualPortRam<SP, 4> {
        clk: clk,
        a_addr: 0 as bits<2>, a_wr_data: d as SP, a_wr_en: true,
        b_addr: 0 as bits<2>, b_wr_data: d as SP, b_wr_en: false,
    }
    let s = ShiftRegister<SP, 2> { clk: clk, data_in: d as SP, shift_en: true }

    sf_w   = f.rd_data.x as i8
    sf_lt0 = f.rd_data.x < (0 as i4)
    sf_ltn = f.rd_data.x < ((-2) as i4)
    sf_add = (f.rd_data.x as i8) + (1 as i8)
    rm_w   = m.rd_data.x as i8
    rm_lt0 = m.rd_data.x < (0 as i4)
    rm_ltn = m.rd_data.x < ((-2) as i4)
    rm_add = (m.rd_data.x as i8) + (1 as i8)
    dp_w   = p.a_rd_data.x as i8
    dp_lt0 = p.a_rd_data.x < (0 as i4)
    dp_ltn = p.a_rd_data.x < ((-2) as i4)
    dp_add = (p.a_rd_data.x as i8) + (1 as i8)
    sr_w   = s.data_out.x as i8
    sr_lt0 = s.data_out.x < (0 as i4)
    sr_ltn = s.data_out.x < ((-2) as i4)
    sr_add = (s.data_out.x as i8) + (1 as i8)
    y_all  = f.rd_data.y ^ m.rd_data.y ^ p.a_rd_data.y ^ s.data_out.y
}

module SignedFieldCdc {
    in  wclk : clock @Wd
    in  rclk : clock @Rd
    in  rst  : reset(sync, active_high)
    in  d    : u8 @Wd
    out af_w   : i8 @Rd
    out af_lt0 : bool @Rd
    out af_ltn : bool @Rd
    out af_add : i8 @Rd
    out hs_w   : i8 @Rd
    out hs_lt0 : bool @Rd
    out hs_ltn : bool @Rd
    out hs_add : i8 @Rd
    out ap_w   : i8 @Rd
    out ap_lt0 : bool @Rd
    out ap_ltn : bool @Rd
    out ap_add : i8 @Rd
    out y_all  : u4 @Rd

    let f = AsyncFifo<SP, 4> { wr_clk: wclk, wr_data: d as SP, wr_en: true, rd_clk: rclk, rd_en: true }
    let h = HandshakeSync<SP> { src_clk: wclk, data_in: d as SP, send: true, dst_clk: rclk }
    let a = AsyncDualPortRam<SP, 4> {
        wr_clk: wclk, wr_addr: 0 as bits<2>, wr_data: d as SP, wr_en: true,
        rd_clk: rclk, rd_addr: 0 as bits<2>,
    }

    af_w   = f.rd_data.x as i8
    af_lt0 = f.rd_data.x < (0 as i4)
    af_ltn = f.rd_data.x < ((-2) as i4)
    af_add = (f.rd_data.x as i8) + (1 as i8)
    hs_w   = h.data_out.x as i8
    hs_lt0 = h.data_out.x < (0 as i4)
    hs_ltn = h.data_out.x < ((-2) as i4)
    hs_add = (h.data_out.x as i8) + (1 as i8)
    ap_w   = a.rd_data.x as i8
    ap_lt0 = a.rd_data.x < (0 as i4)
    ap_ltn = a.rd_data.x < ((-2) as i4)
    ap_add = (a.rd_data.x as i8) + (1 as i8)
    y_all  = f.rd_data.y ^ h.data_out.y ^ a.rd_data.y
}

module SignedFieldForms {
    in  clk : clock
    in  c   : bool
    in  d   : u8
    in  dq  : u12
    out cast_w   : i8
    out cast_lt0 : bool
    out i1_w     : i8
    out sn_w     : i8
    out nest_w   : i8
    out trit_w   : i8
    out if_w     : i8
    out y_all    : u4
    out z7       : u7
    out z6       : u6

    let f  = SyncFifo<SP, 2> { clk: clk, wr_data: d as SP, wr_en: true, rd_en: true }
    let f1 = SyncFifo<S1, 2> { clk: clk, wr_data: d as S1, wr_en: true, rd_en: true }
    let fs = SyncFifo<SN, 2> { clk: clk, wr_data: d as SN, wr_en: true, rd_en: true }
    let fq = SyncFifo<Q, 2> { clk: clk, wr_data: dq as Q, wr_en: true, rd_en: true }
    let ft = SyncFifo<ST, 2> { clk: clk, wr_data: ST { t: -1, z: d[5:0] as u6 }, wr_en: true, rd_en: true }

    cast_w   = (d as SP).x as i8
    cast_lt0 = (d as SP).x < (0 as i4)
    i1_w     = f1.rd_data.b as i8
    sn_w     = fs.rd_data.x as i8
    nest_w   = fq.rd_data.s.x as i8
    trit_w   = ft.rd_data.t as i8
    if_w     = (if c { f.rd_data.x } else { 0 as i4 }) as i8
    y_all    = f.rd_data.y ^ fs.rd_data.y ^ fq.rd_data.s.y ^ fq.rd_data.z
    z7       = f1.rd_data.z
    z6       = ft.rd_data.z
}
