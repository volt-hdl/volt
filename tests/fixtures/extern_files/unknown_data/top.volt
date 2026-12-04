//~ NET-SKIP: its @source names rom.init, a data file with an extension Volt does not know; Volt compiles it, and Verilator stops on it on purpose (ADR-0164)
// rom.init is a data file with an extension Volt does not know: it is
// compiled, so the run stops with the compiler's error instead of
// running without it (ADR-0164).
@source("rom.sv", "rom.init")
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

    invariant: addr != 0 || data == 0x11
}
