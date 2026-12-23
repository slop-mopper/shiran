// listen.v
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

// Observe the same counter with an ILA and an input-only VIO.
module listen(input wire clk, output wire led);
    reg [7:0] count = 0;
    always @(posedge clk) count <= count + 1'b1;
    assign led = count[7];

    watcher sample (.clk(clk), .probe0(count));
    panel view (.clk(clk), .probe_in0(count));
endmodule
