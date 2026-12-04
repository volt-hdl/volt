// Two data files with the same name in two folders keep their folders,
// so the body reads each by its own path (ADR-0164).
@source("rom.sv", "a/rom.hex", "b/rom.hex")
extern module Rom2 {
    in  clk    : clock
    in  addr   : u2
    out a_data : u8
    out b_data : u8
}

module Top {
    in  clk    : clock
    in  addr   : u2
    out a_data : u8
    out b_data : u8

    let r = Rom2 { clk: clk, addr: addr }
    a_data = r.a_data
    b_data = r.b_data
}
