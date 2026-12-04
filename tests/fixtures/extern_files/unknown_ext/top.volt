// A file with an extension Volt does not know is compiled, as before
// (ADR-0164): here it holds the extern's body.
@source("rtl/inv.vg")
extern module Inv {
    in  clk : clock
    in  a   : u8
    out y   : u8
}

module Top {
    in  clk : clock
    in  a   : u8
    out y   : u8

    let i = Inv { clk: clk, a: a }
    y = i.y

    invariant: y == ~a
}
