// Both bodies read "rom.hex", from two different files: in the one folder
// where the simulator runs, the two files would be placed at the same
// path (ADR-0164, E1012).
@source("a/rom.sv", "a/rom.hex")
extern module RomA {
    in  clk  : clock
    in  addr : u2
    out data : u8
}

@source("b/rom.sv", "b/rom.hex")
extern module RomB {
    in  clk  : clock
    in  addr : u2
    out data : u8
}

module Top {
    in  clk  : clock
    in  addr : u2
    out a    : u8
    out b    : u8

    let ra = RomA { clk: clk, addr: addr }
    let rb = RomB { clk: clk, addr: addr }
    a = ra.data
    b = rb.data
}
