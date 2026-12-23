# edit.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# start_ip_gui returns before the dialogue has been accepted or cancelled.
# Only an explicit console command exports. Never write to the input path.
set shiran_dir [pwd]

proc shiran_export {} {
    global shiran_dir module editing_bd new_vlnv
    check_messages
    set path [file join $shiran_dir candidate.tcl]
    if {$editing_bd} {
        validate_block $module
        check_messages
        write_bd_tcl -include_layout $path
    } else {
        if {[info exists new_vlnv]} {
            # The new-IP dialogue, not -module_name, decides the actual name.
            set ip [get_ips -quiet]
            if {[llength $ip] != 1 || [get_property IPDEF $ip] ne $new_vlnv ||
                [get_property IS_LOCKED $ip]} {
                error "expected exactly one unlocked IP of type '$new_vlnv'"
            }
            set module [get_property NAME $ip]
        } else {
            set ip [get_ips -quiet $module]
            if {[llength $ip] != 1 || [get_property NAME $ip] ne $module} {
                error "expected IP '$module'"
            }
        }
        write_ip_tcl $ip $path
    }
    check_messages
    if {![file isfile $path] || [file size $path] == 0} {
        error "missing export for '$module'"
    }
    set exported $module
    if {[info exists new_vlnv]} { append exported " " [get_property IPDEF $ip] }
    record [file join $shiran_dir exported.txt] $exported
    puts "SHIRAN: review $path before using it in your project"
}

proc show_editor {} {
    global module editing_bd new_vlnv
    if {[catch {
        if {[info exists new_vlnv]} {
            stage "create $new_vlnv"
            start_ip_gui -vlnv $new_vlnv
        } elseif {$editing_bd} {
            open_bd_design [get_files ${module}.bd]
        } else {
            stage "edit $module"
            start_ip_gui -ip [get_ips $module]
        }
    } message]} {
        puts stderr "SHIRAN: $message"
        exit 1
    }
    puts "SHIRAN: after accepting the changes, run shiran_export in the Tcl Console."
}

if {[catch {
    initialise
    if {[info exists new_vlnv]} {
        if {[llength [catalogue $new_vlnv true]] != 1} {
            error "expected one standalone IP '$new_vlnv' for $part; see 'shiran ip list'"
        }
    } elseif {$editing_bd} {
        set_property TARGET_LANGUAGE VHDL [current_project]
        if {[info exists export_script]} {
            load_block $module $export_script
            stage "edit $module"
        } else {
            # Empty is intentional until the user requests shiran_export.
            stage "create $module"
            create_bd_design $module
            check_messages
        }
    } else {
        load_ip $module $export_script
    }
} message]} {
    puts stderr "SHIRAN: $message"
    exit 1
}
after idle show_editor
