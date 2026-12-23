# debug.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Read the running device and its probe descriptions. Do not programme
# the FPGA, arm a capture or drive any VIO outputs.
proc use_device {target selected} {
    global probes cable device
    stage probes
    set_property PROBES.FILE $probes $selected
    refresh_hw_device -update_hw_probes true $selected
    check_messages
    return "Opened Hardware Manager for $device on $cable; not programmed"
}
