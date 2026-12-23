// board.sv
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

module MixedBoard #(
    parameter integer Bits = 16,
    parameter bit Invert = 0
) (
    input logic clk,
    output wire led
);
    import settings::*;
    wire divided;

    divider #(.bits(Bits + extra_bits)) counter (.clk(clk), .led(divided));
    OutputRegister buffer_led (.clk(clk), .d(divided ^ Invert), .q(led));
endmodule
