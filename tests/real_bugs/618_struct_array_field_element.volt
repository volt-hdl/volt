//~ PASS
// #618: an element select of a struct's array field read from a built-in
// primitive's output, from a cast `raw as P` or from an instance output
// selected a bit instead of the element: `f.rd_data.a[1]` was emitted as
// `4'(1'((f_rd_data[7:0]) >> 1))`, `(d as UA).a[1]` as
// `4'(1'((d[7:0]) >> 1))` and `u.o.a[1]` as `4'(u_o_a[1])`, bit 1, with no
// diagnostic, while the register gave `r_a[4 +: 4]`. An array field is a
// packed vector with element 0 in the low bits (ADR-0056, ADR-0077 Karar
// 3): element 1 of `[u4; 2]` is bits [7:4]. Fixed by the pull request that
// closes #618.
struct UA {
    a : [u4; 2]
}

module Src {
    in  d : u8
    out o : UA
    o = d as UA
}

module M {
    in  clk      : clock
    in  d        : u8
    out via_fifo : u4
    out via_raw  : u4
    out via_reg  : u4
    out via_inst : u4

    reg r : UA = UA { a: [0, 0] }
    on clk {
        r <= d as UA
    }
    let f = SyncFifo<UA, 2> { clk: clk, wr_data: d as UA, wr_en: true, rd_en: true }
    let u = Src { d: d }

    via_fifo = f.rd_data.a[1]
    via_raw  = (d as UA).a[1]
    via_reg  = r.a[1]
    via_inst = u.o.a[1]
}

// d = 0xA5 = 1010_0101: a[0] = 0101 = 5 (the low bits), a[1] = 1010 = 10.
// Bit 1 of 0xA5 is 0, the value each bit select read. Four steps carry the
// word through the FIFO.
test "element one" {
    let dut = M { };
    dut.d = 0xA5;
    step(4);
    assert_eq(dut.via_fifo, 10);
    assert_eq(dut.via_raw, 10);
    assert_eq(dut.via_reg, 10);
    assert_eq(dut.via_inst, 10);
}
