//~ E2003
// #778: a clock domain says when a signal changes; it is not a signal.
domain Fast {
    clock = posedge
    reset = sync active_high
}

module M {
    in  clk : clock
    in  rst : reset
    in  a : u8
    out z : u8
    out q : u8
    reg r : u8 = 0
    on clk {
        r <= Fast
        //~^ ERROR 'Fast' is a clock domain, not a value
    }
    q = r
    z = a | Fast
    //~^ ERROR 'Fast' is a clock domain, not a value
}
