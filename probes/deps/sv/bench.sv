// bench.sv
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

module bench;
    `include "select.svh"
    // import absent_pkg::*;
    localparam int result = step + offset_pkg::bias;
    initial begin
        $display("RESULT=%0d", result);
        $finish;
    end
endmodule
