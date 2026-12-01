// Timing attributes on struct registers (#511, ADR-0154). A struct
// register is one SystemVerilog signal per field (ADR-0077 Karar 5:
// `rec` is rec_a, rec_i_x, rec_i_y, rec_arr), so every attribute that
// names it is written with one get_cells pattern per field:
// {rec_a_reg* rec_i_x_reg* rec_i_y_reg* rec_arr_reg*}. The neighbours
// cfg_ab and slower extend a target's name without `_reg`, so no
// pattern selects their cells (cfg_ab_reg is not cfg_a_reg..., slower_reg
// is not slow_reg...). The cell-name test (volt-driver sdc_emit_tests)
// checks every pattern against a register of the generated SV and that it
// matches no other register; the OpenSTA sweep checks the same on the
// netlist. Every field feeds an output, so synthesis keeps every flop.

domain A { clock = posedge, reset = none, frequency = 100.mhz, }

struct Inner { x : u4, y : bool }

struct Rec {
    a   : u8,
    i   : Inner,
    arr : [u4; 3],
}

struct Pair { a : u8, b : u8 }

@timing(max_delay(cfg, acc) <= 6.ns)
@multicycle(from = cfg, to = rec, cycles = 2)
module StructTiming {
    in  clk : clock @A
    in  d   : u8 @A
    in  n   : u4 @A
    out q   : u8 @A
    out q1  : u8 @A
    out q2  : u4 @A
    out q3  : bool @A
    out q4  : u4 @A
    out q5  : u8 @A
    out q6  : u8 @A

    reg cfg    : Pair = Pair { a: 0, b: 0 }
    reg cfg_ab : u8 = 0
    reg acc    : u8 = 0
    reg rec    : Rec = Rec { a: 0, i: Inner { x: 0, y: false }, arr: [0, 0, 0] }

    @false_path
    reg hold   : Rec = Rec { a: 0, i: Inner { x: 0, y: false }, arr: [0, 0, 0] }

    @multicycle(3)
    reg slow   : u8 = 0
    reg slower : u8 = 0

    on clk {
        cfg    <= Pair { a: d, b: d ^ 1 }
        cfg_ab <= d
        acc    <= cfg.a ^ cfg.b ^ cfg_ab
        rec    <= Rec { a: cfg.a, i: Inner { x: n, y: d[0] }, arr: [n, n ^ 1, n ^ 2] }
        hold   <= rec
        slow   <= d
        slower <= slow
    }

    q  = acc
    q1 = rec.a ^ hold.a
    q2 = rec.i.x ^ hold.i.x
    q3 = rec.i.y ^ hold.i.y
    q4 = rec.arr[0] ^ rec.arr[1] ^ rec.arr[2] ^ hold.arr[0] ^ hold.arr[1] ^ hold.arr[2]
    q5 = slow
    q6 = slower
}
