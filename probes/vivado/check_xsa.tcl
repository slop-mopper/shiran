# check_xsa.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Optional check for the PS7 fixture, not a shiran runtime dependency.
# Run with the matching xsct -nodisp in a directory containing only design.xsa.
if {[catch {
    set platform [hsi open_hw_design [file normalize design.xsa]]
    set cores [hsi get_cells -hier -filter {IP_TYPE==PROCESSOR}]
    foreach core {ps7_cortexa9_0 ps7_cortexa9_1} {
        if {[lsearch -exact $cores $core] == -1} {
            error "missing $core; found $cores"
        }
    }
    # These are live HSI handles. Printing them after close can crash XSCT.
    puts "Processors: $cores"
    hsi close_hw_design $platform
} message]} {
    puts stderr $message
    exit 1
}
exit 0
