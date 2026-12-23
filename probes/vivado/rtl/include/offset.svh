`ifdef USE_OFFSET
    localparam int extra_bits = `OFFSET;
`else
    localparam int extra_bits = 0;
`endif
