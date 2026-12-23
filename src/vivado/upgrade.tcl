# upgrade.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# In this session the lists point at temporary native copies.
# Neither a source Tcl file nor an original XCI/BD is an upgrade input.
proc ip_status {path} {
    if {[llength [get_ips -quiet]]} {
        report_ip_status -file $path
    } else {
        record $path "No IP in this design"
    }
}

proc migrate {} {
    global ips blocks
    initialise
    stage import
    foreach entry $ips {
        lassign $entry name path
        read_ip [list $path]
    }
    foreach entry $blocks {
        lassign $entry name path
        set_property TARGET_LANGUAGE VHDL [current_project]
        read_bd [list $path]
        open_bd_design [get_files ${name}.bd]
    }

    stage upgrade
    ip_status before.rpt
    set locked [get_ips -quiet -filter {IS_LOCKED == 1}]
    if {[llength $locked]} {
        puts "SHIRAN: upgrading $locked"
        upgrade_ip $locked
    }
    ip_status after.rpt
    set locked [get_ips -quiet -filter {IS_LOCKED == 1}]
    if {[llength $locked]} {
        error "IP still locked after upgrade: $locked; see after.rpt"
    }

    stage export
    file mkdir candidates/ip candidates/bd
    foreach entry $ips {
        set name [lindex $entry 0]
        set ip [get_ips -quiet $name]
        if {[llength $ip] != 1 || [get_property NAME $ip] ne $name} {
            error "expected upgraded IP '$name'"
        }
        write_ip_tcl $ip [file join candidates ip ${name}.tcl]
    }
    foreach entry $blocks {
        set name [lindex $entry 0]
        current_bd_design $name
        validate_block $name
        write_bd_tcl -include_layout [file join candidates bd ${name}.tcl]
    }

    # A critical migration warning can coexist with valid exports. Retain
    # them for diagnosis and try a strict clean synthesis, never publish them.
    if {[get_msg_config -severity ERROR -count] != 0} {
        error "Vivado reported an error during migration"
    }
    if {[get_msg_config -severity {CRITICAL WARNING} -count] != 0} {
        record critical.txt "Vivado reported critical warnings during migration"
    }
    record completed.txt migrate
}

if {[catch {migrate} message]} {
    puts stderr "SHIRAN: $message"
    exit 1
}
exit 0
