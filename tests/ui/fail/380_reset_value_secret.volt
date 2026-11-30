//~ E2021
// #209 (ADR-0151): a secret input as the reset value of a public register.
// 0.1.7 gave no E3009: the key reached the public debug output.
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }

module T {
    in  clk : clock
    in  key : u8 @Sec
    out dbg : u8 @Pub

    reg r : u8 @Pub = key
//~^ ERROR not a compile-time constant
    on clk { r <= r }
    dbg = r
}
