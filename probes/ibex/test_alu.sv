// test_alu.sv
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

// Standalone Verilator reference, not an SV backend for shiran.
module test_alu;
    import ibex_pkg::*;

    logic [31:0] a, b, result;
    alu_op_e op;

    ibex_alu dut (
        .operator_i(op), .operand_a_i(a), .operand_b_i(b),
        .multdiv_operand_a_i('0), .multdiv_operand_b_i('0), .multdiv_sel_i('0),
        .adder_result_o(), .adder_result_ext_o(), .result_o(result),
        .comparison_result_o(), .is_equal_result_o()
    );

    task automatic check(input alu_op_e operation, input logic [31:0] expected);
        op = operation;
        #1;
        if (result !== expected)
            $fatal(1, "op %0d: expected %h, got %h", op, expected, result);
    endtask

    initial begin
        // All ones represents both signed -1 and the largest unsigned word.
        a = '1;
        b = 1;
        check(ALU_ADD, 0);
        check(ALU_SUB, 32'hffff_fffe);
        check(ALU_XOR, 32'hffff_fffe);
        check(ALU_SLT, 1);
        check(ALU_SLTU, 0);
        check(ALU_SRA, '1);
        check(ALU_SRL, 32'h7fff_ffff);

        $display("IBEX ALU: 7 checks passed");
        $finish;
    end
endmodule
