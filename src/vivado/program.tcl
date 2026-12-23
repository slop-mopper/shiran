# program.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Never included in a Hardware Manager GUI session.
proc use_device {target selected} {
    global action cable device
    if {$action eq "check"} { return "Matched $device on $cable; not programmed" }
    if {$action ne "program"} { error "unknown hardware action" }
    if {[get_property IS_SVF $target] || [get_property IS_STAPL $target]} {
        error "cannot programme a virtual target"
    }

    stage program
    program_hw_devices $selected
    check_messages
    return "Programmed $device on $cable"
}
