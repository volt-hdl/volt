// Simulation model of the two-output clock generator ClkWiz used by
// clocked_top.volt. It stands in for a vendor PLL or MMCM primitive and
// is not a PLL: core_clk follows refclk, io_clk is refclk divided by
// two, and locked rises after four refclk edges. Replace this file with
// the vendor primitive for a real board; the Volt side does not change.
`default_nettype none
module ClkWiz (
    input  logic refclk,
    output logic core_clk,
    output logic io_clk,
    output logic locked
);
    logic [2:0] lock_cnt;
    logic       div_r;
    initial begin
        lock_cnt = 3'd0;
        div_r    = 1'b0;
    end
    always @(posedge refclk) begin
        div_r <= ~div_r;
        if (lock_cnt != 3'd4) lock_cnt <= lock_cnt + 3'd1;
    end
    assign core_clk = refclk;
    assign io_clk   = div_r;
    assign locked   = (lock_cnt == 3'd4);
endmodule
`default_nettype wire
