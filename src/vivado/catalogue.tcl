# catalogue.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# get_ipdefs alone also lists IP for other devices and IP Integrator-only
# blocks. Use Vivado's actual part and HDL support, not a family-name guess.
proc catalogue {query exact} {
    stage catalogue
    set part [get_property PART [current_project]]
    set rows {}
    set needle [string tolower $query]
    # Properties can vary by definition. In particular, the first entry
    # need not expose SUPPORTED_PARTS even if the requested IP does.
    foreach def [get_ipdefs] {
        set vlnv [get_property VLNV $def]
        if {$exact && $vlnv ne $query} continue
        set display [get_property DISPLAY_NAME $def]
        # Expanding SUPPORTED_PARTS for every definition can be expensive.
        if {!$exact && $query ne "" &&
            [string first $needle [string tolower $vlnv]] < 0 &&
            [string first $needle [string tolower $display]] < 0} continue
        if {"HDL" in [get_property DESIGN_TOOL_CONTEXTS $def] &&
            $part in [get_property SUPPORTED_PARTS $def]} {
            lappend rows "$vlnv\t$display"
        }
    }
    check_messages
    return $rows
}

proc list_catalogue {query} {
    if {[catch {
        initialise
        set rows [catalogue $query false]
        set out [open catalogue.tsv w]
        fconfigure $out -encoding utf-8
        foreach row [lsort $rows] { puts $out $row }
        close $out
        record completed.txt catalogue
    } message]} {
        puts stderr "SHIRAN: $message"
        exit 1
    }
    exit 0
}
