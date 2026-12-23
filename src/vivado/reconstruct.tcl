# reconstruct.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Only the pinned release executes the original, version-guarded Tcl.
# Copy whole native trees, not just .bd files: the diagram may have
# child XCIs and saved layout data alongside it.
proc copy_native {name extension path} {
    set directory [file dirname [file normalize $path]]
    set root [file split [pwd]]
    set components [file split $directory]
    if {[lrange $components 0 [expr {[llength $root] - 1}]] ne $root ||
        [llength $components] <= [llength $root] ||
        [file tail $path] ne "${name}.${extension}"} {
        error "expected a locally generated ${name}.${extension}, got '$path'"
    }
    # XCI output paths can be relative to the project root via several
    # parent components. Flattening this tree writes outside the workspace.
    set relative [file join {*}[lrange $components [llength $root] end]]
    set destination [file join $::native $relative]
    file mkdir [file dirname $destination]
    file copy $directory $destination
    record "${name}.${extension}.path" [file join $relative [file tail $path]]
}

if {[catch {
    initialise
    foreach entry $ips {
        lassign $entry name path
        set ip [load_ip $name $path]
        copy_native $name xci [get_property IP_FILE $ip]
    }
    foreach entry $blocks {
        lassign $entry name path
        set_property TARGET_LANGUAGE VHDL [current_project]
        set bd [load_block $name $path]
        copy_native $name bd [get_property NAME $bd]
    }
    check_messages
    record completed.txt reconstruct
} message]} {
    puts stderr "SHIRAN: $message"
    exit 1
}
exit 0
