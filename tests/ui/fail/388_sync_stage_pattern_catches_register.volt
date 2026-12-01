//~ E0017
// The first stage of the synchronizer of `x` is the register sync_x_stage0
// (ADR-0065: the constraint files cut the path into it and mark both stages
// ASYNC_REG, get_cells {sync_x_stage0_reg*}). The user register
// `sync_x_stage0_regq` has the cells sync_x_stage0_regq_reg*, which that
// pattern also selects: the false path and ASYNC_REG would apply to it
// (ADR-0154). Rename the register.

domain A { clock = posedge, reset = none, frequency = 100.mhz, }
domain B { clock = posedge, reset = none, frequency = 50.mhz, }

module T {
    in  a_clk : clock @A
    in  b_clk : clock @B
    in  d     : bool @A
    out y     : bool @B
    out z     : bool @B

    reg x : bool = false
    on a_clk {
        x <= d
    }

    reg sync_x_stage0_regq : bool = false
    on b_clk {
        sync_x_stage0_regq <= y
    }

    y = sync(x, b_clk)
    z = sync_x_stage0_regq
}
