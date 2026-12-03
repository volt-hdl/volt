// #563: counts 0, 1, 2 after reset and stays at 2; q == 3 cannot happen after reset.
module Cnt (input logic clk, input logic rst, output logic [1:0] q);
    always_ff @(posedge clk)
        if (rst) q <= 2'd0;
        else if (q < 2'd2) q <= q + 2'd1;
endmodule
