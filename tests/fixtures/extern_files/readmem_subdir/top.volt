// rtl/rom.sv reads "data/rom.hex", a path relative to its own folder: the
// files of @source keep their folders below the folder that holds them
// all, rtl/ (ADR-0164).
@source("rtl/rom.sv", "rtl/data/rom.hex")
extern module Rom {
    in  clk  : clock
    in  addr : u2
    out data : u8
}

module Top {
    in  clk  : clock
    in  addr : u2
    out data : u8

    let r = Rom { clk: clk, addr: addr }
    data = r.data

    // rtl/data/rom.hex: 11 22 33 44.
    invariant: addr != 1 || data == 0x22
}
