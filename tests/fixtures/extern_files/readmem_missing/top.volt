// rom.hex and rom.mem sit next to rom.sv but are not in @source: the
// simulator does not find them and the test fails (ADR-0164, #568).
@source("rom.sv")
extern module Rom {
    in  clk      : clock
    in  addr     : u2
    out hex_data : u8
    out bin_data : u8
}

module Top {
    in  clk      : clock
    in  addr     : u2
    out hex_data : u8
    out bin_data : u8

    let r = Rom { clk: clk, addr: addr }
    hex_data = r.hex_data
    bin_data = r.bin_data
}
