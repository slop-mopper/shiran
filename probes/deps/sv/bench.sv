module bench;
    `include "select.svh"
    // import absent_pkg::*;
    localparam int result = step + offset_pkg::bias;
    initial begin
        $display("RESULT=%0d", result);
        $finish;
    end
endmodule
