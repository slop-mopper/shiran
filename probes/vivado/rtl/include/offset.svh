// offset.svh
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

`ifdef USE_OFFSET
    localparam int extra_bits = `OFFSET;
`else
    localparam int extra_bits = 0;
`endif
