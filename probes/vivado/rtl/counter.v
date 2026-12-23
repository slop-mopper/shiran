// counter.v
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

module Counter #(parameter integer Bits = 16)(input wire clk, output wire led);
    reg [Bits-1:0] count = 0;

    always @(posedge clk)
        count <= count + 1'b1;

    assign led = count[Bits-1];
endmodule
