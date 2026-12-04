`include "mask.svh"
`include "offset.svh"
module Masked(input logic clk, input logic [7:0] a, output logic [7:0] y);
    assign y = (a ^ `MASK) + `OFFSET;
endmodule
