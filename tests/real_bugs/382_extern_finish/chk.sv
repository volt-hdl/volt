// #382: a checker that reports a wrong value with $finish.
module Chk(input logic clk, input logic [7:0] v);
  always @(posedge clk) if (v > 8'd100) $finish;
endmodule
