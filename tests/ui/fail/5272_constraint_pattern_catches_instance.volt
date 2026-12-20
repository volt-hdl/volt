//~ E0017
// `@multicycle(2)` on `slow` is written as get_cells {slow_reg*} (ADR-0054);
// the instance `slow_reg_u` is a cell whose name starts with slow_reg, and
// its flip-flops are named slow_reg_u/... after flattening, so the pattern
// would relax the paths into them too. The design is rejected (ADR-0189):
// rename the instance.

domain A { clock = posedge, reset = none, frequency = 100.mhz }

module Sub {
    in  clk : clock @A
    in  a   : u8 @A
    out y   : u8 @A
    reg r : u8 = 0
    on clk { r <= a }
    y = r
}

module T {
    in  clk : clock @A
    in  d   : u8 @A
    out q   : u8 @A
    out z   : u8 @A

    @multicycle(2)
    reg slow : u8 = 0
    on clk { slow <= d }
    q = slow

    let slow_reg_u = Sub { clk: clk, a: slow }
    z = slow_reg_u.y
}
