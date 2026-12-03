module Limit #(parameter int LIMIT = 3) (input logic clk, input logic [1:0] a, output logic at_limit);
    assign at_limit = (a == LIMIT);
endmodule
