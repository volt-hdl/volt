module Rom(input logic clk, input logic [1:0] addr, output logic [7:0] data);
    logic [7:0] mem [0:3];
    initial $readmemh("rom.init", mem);
    assign data = mem[addr];
endmodule
