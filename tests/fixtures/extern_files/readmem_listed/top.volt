// A data file listed in @source is copied under its own name next to the
// extern's SystemVerilog file and is not compiled (ADR-0164).
@source("rom.sv", "rom.hex", "rom.mem")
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

    // rom.hex line 1 is 11 and rom.mem line 1 is 00000001: address 0.
    invariant: addr != 0 || (hex_data == 0x11 && bin_data == 1)
    // rom.hex line 4 is 44 and rom.mem line 4 is 00001000: address 3.
    invariant: addr != 3 || (hex_data == 0x44 && bin_data == 8)
}
