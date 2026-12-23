# common.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# The batch flow and editor both run in a fresh working directory.
# Keep to Tcl 8.5 commands for older Vivado installations.
proc record {path value} {
    set handle [open $path w]
    puts $handle $value
    close $handle
}

proc stage {name} {
    record stage.txt $name
    puts "SHIRAN: $name"
}

# An XDC command can fail with a critical warning rather than a Tcl error.
proc check_messages {} {
    foreach severity {ERROR {CRITICAL WARNING}} {
        if {[get_msg_config -severity $severity -count] != 0} {
            error "Vivado reported $severity; see the tool log"
        }
    }
}

proc check_release {} {
    global release
    stage version
    set actual [version -short]
    record version.txt $actual
    puts "SHIRAN: Vivado $actual"
    if {$actual ne $release} {
        error "expected Vivado $release, found $actual"
    }
}

proc initialise {} {
    global part
    check_release
    stage part
    # set_part opens an in-memory project. Replay exports here so their
    # create_project fallback never needs a saved XPR.
    set_part $part
}

# Vivado exports create variables named after modules. Give each trusted
# script its own call frame so those variables cannot shadow driver data.
proc replay {path} {
    source -notrace $path
}

proc load_ip {name path} {
    stage "ip $name"
    set before [get_ips -quiet]
    set result [replay $path]
    # Vivado exports can return 1 rather than throwing on a version mismatch.
    if {$result ne "" && $result ne "0"} {
        error "IP '$name' script returned '$result': $path"
    }
    check_messages
    set ip [get_ips -quiet $name]
    if {[llength $ip] != 1 || [get_property NAME $ip] ne $name ||
        [lsearch -exact $before $name] != -1 ||
        [llength [get_ips -quiet]] != [llength $before] + 1} {
        error "expected $path to create exactly one new IP named '$name'"
    }
    if {[get_property IS_LOCKED $ip]} {
        error "IP '$name' is locked; check release and catalogue"
    }

    set path [get_property IP_FILE $ip]
    if {![file isfile $path] || [file size $path] == 0} {
        error "missing generated XCI for IP '$name'"
    }
    puts "SHIRAN: $name [get_property IPDEF $ip]"
    return $ip
}

# Check the active diagram too: write_bd_tcl operates on it, not on a
# filename supplied by the caller. Never export whichever tab happens to be open.
proc validate_block {name} {
    if {[current_bd_design -quiet] ne $name || ![llength [get_bd_cells -quiet]]} {
        error "expected nonempty current block design '$name'"
    }
    validate_bd_design
    save_bd_design
}

proc load_block {name path} {
    stage "bd $name"
    set before [get_files -quiet *.bd]
    set result [replay $path]
    if {$result ne "" && $result ne "0"} {
        error "block design '$name' script returned '$result': $path"
    }
    check_messages

    set bd [get_files -quiet ${name}.bd]
    if {[llength $bd] != 1 || [lsearch -exact $before $bd] != -1 ||
        [llength [get_files -quiet *.bd]] != [llength $before] + 1 ||
        [file tail [get_property NAME $bd]] ne "${name}.bd"} {
        error "expected $path to create exactly one new block design named '$name'"
    }
    validate_block $name
    check_messages
    set file [get_property NAME $bd]
    if {![file isfile $file] || [file size $file] == 0} {
        error "missing generated BD for '$name'"
    }
    set locked [get_ips -quiet -filter {IS_LOCKED == 1}]
    if {[llength $locked]} {
        error "locked IP in '$name': $locked; check release and catalogue"
    }
    return $bd
}
