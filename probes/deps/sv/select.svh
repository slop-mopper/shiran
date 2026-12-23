// select.svh
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

`ifdef FAST
    `include "flag.svh"
`endif
`ifdef USE_FAST
    import fast_pkg::*;
`else
    import slow_pkg::step;
`endif
