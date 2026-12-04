// Two lookup tables: rom.hex read with $readmemh, rom.mem with $readmemb.
module Rom(input logic clk, input logic [1:0] addr, output logic [7:0] hex_data, output logic [7:0] bin_data);
    logic [7:0] hex_mem [0:3];
    logic [7:0] bin_mem [0:3];
    initial $readmemh("rom.hex", hex_mem);
    initial $readmemb("rom.mem", bin_mem);
    assign hex_data = hex_mem[addr];
    assign bin_data = bin_mem[addr];
endmodule
