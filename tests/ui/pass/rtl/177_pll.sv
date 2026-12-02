// SystemVerilog body of Pll in 177_volt_pll_wrapper_clock_output.volt
// (ADR-0076): a stand-in that passes the reference clock through.
`default_nettype none
module Pll (
    input  logic refclk,
    output logic c0
);
    assign c0 = refclk;
endmodule
`default_nettype wire
