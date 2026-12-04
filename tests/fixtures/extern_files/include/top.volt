// rtl/masked.sv includes "mask.svh" (next to it) and "offset.svh" (in
// rtl/include/). Headers are copied under their own names, at their path
// below rtl/, and every folder of the copies is an include folder.
@source("rtl/masked.sv", "rtl/mask.svh", "rtl/include/offset.svh")
extern module Masked {
    in  clk : clock
    in  a   : u8
    out y   : u8
}

module Top {
    in  clk : clock
    in  a   : u8
    out y   : u8

    let m = Masked { clk: clk, a: a }
    y = m.y

    // MASK is 0x5A and OFFSET is 3 (the two headers).
    invariant: y == ((a ^ 0x5A) + 3)[7:0] as u8
}
