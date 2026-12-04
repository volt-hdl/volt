//~ PASS
//~ FAILS address_0_reads_zero
// #568: the SystemVerilog body of an extern loads its memory with
// $readmemh("rom.hex"). volt test ran the simulator in its own folder,
// where rom.hex was not, and Verilator only warned "$readmem file not
// found" and left the memory at 0; Volt did not show the warning and the
// test below passed (0.1.12: "1 passed; 0 failed", exit code 0), although
// its assertion is false for the source. ADR-0164 (extends ADR-0076 and
// ADR-0162): a test in which the simulator cannot find a $readmem file
// fails, and the report names the file and the line of the body. Here
// rom.hex sits next to rom.sv but is not in @source, so the simulator
// does not get it. Fixed by the pull request that closes #568. The value
// below is computed by hand: the first line of rom.hex is 11, $readmemh
// loads it into mem[0], so at address 0 data is 0x11 and
// `assert_eq(dut.data, 0)` is false for the source.
@source("rom.sv")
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
}

test "address 0 reads zero" {
    let dut = Top { };
    dut.addr = 0;
    step(1);
    assert_eq(dut.data, 0);
}
