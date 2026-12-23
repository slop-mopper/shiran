# xpr.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Managed hand-off only. Vivado owns the runs; do not translate a strategy
# into non-project options or launch any of the runs during export.
proc project_runs {fileset} {
    global strategies directives generics verilog_options
    dict for {kind strategy} $strategies {
        set run [current_run -$kind]
        if {[lsearch -exact [list_property_value STRATEGY $run] $strategy] < 0} {
            error "unknown strategy '$strategy' for $run"
        }
        set_property STRATEGY $strategy $run
    }
    dict for {step directive} $directives {
        if {$step eq "synth_design"} {
            set run [current_run -synthesis]
        } else {
            set run [current_run -implementation]
        }
        set key STEPS.[string toupper $step]
        if {[lsearch -exact [list_property_value $key.ARGS.DIRECTIVE $run] $directive] < 0} {
            error "unknown $step directive '$directive'"
        }
        if {$step eq "phys_opt_design" || $step eq "post_route_phys_opt_design"} {
            set_property $key.IS_ENABLED true $run
        }
        set_property $key.ARGS.DIRECTIVE $directive $run
    }

    set values {}
    foreach {flag value} $generics { lappend values $value }
    if {[llength $values]} { set_property GENERIC $values $fileset }
    set defines {}
    for {set i 0} {$i < [llength $verilog_options]} {incr i} {
        set flag [lindex $verilog_options $i]
        if {$flag eq "-sfcu"} {
            set run [current_run -synthesis]
            set key {STEPS.SYNTH_DESIGN.ARGS.MORE OPTIONS}
            set extra [string trim "[get_property $key $run] -sfcu"]
            set_property -dict [list $key $extra] $run
            continue
        }
        set value [lindex $verilog_options [incr i]]
        switch -exact -- $flag {
            -include_dirs { set_property INCLUDE_DIRS $value $fileset }
            -verilog_define { lappend defines $value }
            default { error "unsupported project option $flag" }
        }
    }
    if {[llength $defines]} { set_property VERILOG_DEFINE $defines $fileset }
}

proc add_hdl {language library path} {
    set types [dict create vhdl {VHDL 2008} verilog Verilog systemverilog SystemVerilog]
    set obj [add_files -fileset sources_1 -norecurse [list $path]]
    set_property FILE_TYPE [dict get $types $language] $obj
    set_property LIBRARY $library $obj
}

# Check live references in a reopened copy, not historical paths recorded
# in XML. Generated products are not required to exist before launch_runs.
proc reopen {root} {
    global part top top_library
    stage reopen
    open_project [file join $root design.xpr]
    set fs [get_filesets sources_1]
    if {[get_property PART [current_project]] ne $part ||
        [get_property TOP $fs] ne $top || [get_property TOP_LIB $fs] ne $top_library} {
        error "project did not retain the selected part and top"
    }
    foreach fileset [list $fs [get_filesets constrs_1]] {
        foreach object [get_files -quiet -of_objects $fileset] {
            set path [file normalize [get_property NAME $object]]
            if {![file isfile $path] || [string first "$root/" $path] != 0} {
                error "missing or external project input: $path"
            }
        }
    }
    foreach path [get_property INCLUDE_DIRS $fs] {
        set path [file normalize $path]
        if {![file isdirectory $path] || [string first "$root/" $path] != 0} {
            error "missing or external include directory: $path"
        }
    }
    check_messages
    close_project
}

proc export_project {} {
    global workspace part top top_library ips blocks sources constraints
    check_release
    stage project
    set managed [file join $workspace managed]
    set portable [file join $workspace portable]
    create_project design $managed -part $part
    set project [current_project]
    set fs [get_filesets sources_1]
    # Manual ordering preserves the plan, including explicit order and
    # files with no dependency edges. Disable automatic top selection too.
    set_property SOURCE_MGMT_MODE None $project
    set_property DEFAULT_LIB $top_library $project
    if {[llength $blocks]} { set_property TARGET_LANGUAGE VHDL $project }

    foreach entry $ips { load_ip {*}$entry }
    foreach entry $blocks {
        lassign $entry name path
        set bd [load_block $name $path]
        # make_wrapper normally writes below design.gen. Keep an editable
        # source even when Vivado regenerates all output products.
        set wrapper [make_wrapper -files $bd -top]
        set copy [file join $managed inputs ${name}_wrapper.vhd]
        file copy $wrapper $copy
        add_hdl vhdl $top_library $copy
    }
    stage inputs
    foreach source $sources { add_hdl {*}$source }
    foreach path $constraints {
        add_files -fileset constrs_1 -norecurse [list $path]
    }
    set_property TOP $top $fs
    set_property TOP_LIB $top_library $fs
    stage settings
    project_runs $fs
    check_messages
    close_project

    file mkdir $portable
    foreach entry {design.xpr design.srcs inputs} {
        set path [file join $managed $entry]
        if {[file exists $path]} { file rename $path $portable }
    }
    reopen [file normalize $portable]
}

if {[catch {export_project} message]} {
    puts stderr "SHIRAN: $message"
    exit 1
}
record completed.txt $goal
exit 0
