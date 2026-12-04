module Rom2(input logic clk, input logic [1:0] addr, output logic [7:0] a_data, output logic [7:0] b_data);
    logic [7:0] a_mem [0:3];
    logic [7:0] b_mem [0:3];
    initial $readmemh("a/rom.hex", a_mem);
    initial $readmemh("b/rom.hex", b_mem);
    assign a_data = a_mem[addr];
    assign b_data = b_mem[addr];
endmodule
