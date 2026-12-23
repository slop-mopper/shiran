`ifdef FAST
    `include "flag.svh"
`endif
`ifdef USE_FAST
    import fast_pkg::*;
`else
    import slow_pkg::step;
`endif
