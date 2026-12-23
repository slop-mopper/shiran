# hardware.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Never pass a user's selector as a Vivado pattern or rely on a default
# device. Match the exact name in the same collection that we list.
proc select_one {kind objects name} {
    set matches {}
    foreach object $objects {
        if {[get_property NAME $object] eq $name} {
            lappend matches $object
        }
    }
    if {[llength $matches] != 1} {
        error "expected one $kind named '$name', found [llength $matches]"
    }
    return [lindex $matches 0]
}

proc hardware {} {
    global action endpoint cable device part bitstream
    check_release
    stage connect
    open_hw_manager
    set server [connect_hw_server -url $endpoint]
    check_messages

    stage cables
    # Without -quiet Vivado treats an empty enumeration as a Tcl error.
    set targets [get_hw_targets -quiet -of_objects $server]
    if {$action eq "cables"} {
        set lines {}
        foreach target $targets {
            lappend lines "Cable: [get_property NAME $target]"
        }
        if {![llength $lines]} { return "No cables found on $endpoint" }
        return [join $lines "\n"]
    }

    set target [select_one cable $targets $cable]
    stage devices
    current_hw_target $target
    open_hw_target $target
    set devices [get_hw_devices -of_objects $target]
    if {$action eq "devices"} {
        set lines {}
        foreach item $devices {
            lappend lines "Device: [get_property NAME $item] (part: [get_property PART $item])"
        }
        return [join $lines "\n"]
    }

    stage select
    set selected [select_one device $devices $device]
    set parts [get_parts $part]
    if {[llength $parts] != 1} { error "cannot resolve part '$part'" }
    # JTAG identifies silicon, not the package, speed grade or board wiring.
    set expected [get_property DEVICE $parts]
    set actual [get_property PART $selected]
    if {$expected eq "" || ![string equal -nocase $expected $actual]} {
        error "$device is '$actual', expected '$expected' for $part"
    }
    current_hw_device $selected
    set_property PROGRAM.FILE $bitstream $selected
    check_messages
    return [use_device $target $selected]
}

if {[catch {hardware} message]} {
    catch {close_hw_manager}
    puts stderr "SHIRAN: $message"
    exit 1
}
record result.txt $message
record completed.txt $action
if {$action eq "debug"} {
    # Leave the selected chain open until the user closes the GUI.
    puts "SHIRAN: $message"
} else {
    # Closing the manager releases this connection, not the user's server.
    catch {close_hw_manager}
    exit 0
}
