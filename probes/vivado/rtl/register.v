// register.v
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

module OutputRegister(input wire clk, input wire d, output reg q);
    always @(posedge clk)
        q <= d;
endmodule
