// mixed_tb.sv
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

`timescale 1ns/1ps
module mixed_tb;
    bit clk = 0;
    wire [3:0] value;
    stepper dut(.clk(clk), .value(value));
    always #5 clk = ~clk;

    initial begin
        @(negedge clk);
        if (value !== 4'h3) $fatal(1, "wrong first step");
        repeat (5) @(negedge clk);
        if (value !== 4'h2) $fatal(1, "wrong wrap-around");
        if ($test$plusargs("fail")) $fatal(1, "probe fatal");
        $display("MIXED_COMPLETE");
        $finish;
    end
endmodule
