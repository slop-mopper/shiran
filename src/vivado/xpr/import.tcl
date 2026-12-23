# import.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Query the saved design, not XML path hints or the previous run directory.
# Neither commands nor Tcl lists are reconstructed from the inventory.
proc emit {args} {
    global inventory
    foreach field $args {
        if {[regexp {[\t\r\n]} $field]} { error "unsupported control character in project data" }
    }
    puts $inventory [join $args \t]
}

proc active_runs {} {
    set impl [current_run -implementation]
    set synth [current_run -synthesis]
    if {[llength $impl] != 1 || [llength $synth] != 1 ||
        [get_property PARENT $impl] ne $synth} {
        error "select an active implementation run and its synthesis parent in Vivado"
    }
    emit runs $synth $impl
    foreach run [get_runs] {
        if {$run eq $synth || $run eq $impl} { continue }
        # IP and BD out-of-context runs have their own BlockSrcs filesets.
        if {[get_property FILESET_TYPE [get_property SRCSET $run]] ne "BlockSrcs"} {
            emit extra $run
        }
    }
    foreach key {PART SRCSET CONSTRSET} {
        if {[get_property $key $synth] ne [get_property $key $impl]} {
            error "active runs differ in $key"
        }
    }
    return [list $synth $impl]
}

proc run_settings {run} {
    set values [dict create STRATEGY [get_property STRATEGY $run]]
    foreach key [list_property $run] {
        # Report object names contain the run name. They differ even for
        # identical strategies on two runs and do not configure the design.
        if {[string match STEPS.* $key] && ![string match STEPS.*.REPORTS $key]} {
            dict set values $key [get_property $key $run]
        }
    }
    return $values
}

# Compare against the selected strategy, not the release default. Otherwise
# the manifest would pin every setting implied by a named strategy.
proc overrides {kind settings} {
    set run [current_run -$kind]
    set strategy [dict get $settings STRATEGY]
    if {[lsearch -exact [list_property_value STRATEGY $run] $strategy] < 0} {
        emit review "unsupported $kind strategy: $strategy"
        return
    }
    set_property STRATEGY $strategy $run
    # Even a managed default can turn on physical optimisation.
    emit strategy $kind $strategy
    dict for {key value} $settings {
        if {[get_property -quiet $key $run] eq $value} { continue }
        set step [string tolower [lindex [split $key .] 1]]
        if {[string match STEPS.*.ARGS.DIRECTIVE $key] &&
            $step in {synth_design opt_design place_design phys_opt_design route_design post_route_phys_opt_design}} {
            emit directive $step $value
        } elseif {$key eq "STEPS.SYNTH_DESIGN.ARGS.MORE OPTIONS" && [string trim $value] eq "-sfcu"} {
            emit note "Shiran selects -sfcu automatically for multiple SystemVerilog sources"
        } else {
            emit review "unsupported $kind override $key=$value"
        }
    }
}

proc selected {obj} {
    if {[get_property -quiet IS_GENERATED $obj] eq "1" ||
        [get_property -quiet PARENT_COMPOSITE_FILE $obj] ne ""} { return 0 }
    if {![get_property IS_ENABLED $obj]} {
        emit note "disabled file excluded: $obj"
        return 0
    }
    return 1
}

proc inputs {fs} {
    set exports {}
    set hdl {}
    # create_ip_run moves the XCI itself out of DesignSrcs. Its BlockSrcs
    # run is not another target, but the standalone IP is still a source.
    set sets [linsert [get_filesets -quiet -filter {FILESET_TYPE == BlockSrcs}] 0 $fs]
    foreach obj [get_files -quiet -of_objects $sets] {
        if {![selected $obj]} { continue }
        set type [get_property FILE_TYPE $obj]
        if {"synthesis" ni [get_property USED_IN $obj]} {
            if {"implementation" in [get_property USED_IN $obj]} {
                emit review "implementation-only input: $obj"
            } else {
                emit note "non-synthesis input excluded: $obj"
            }
            continue
        }
        set path [get_property NAME $obj]
        if {![file isfile $path]} { error "missing design input: $path" }
        if {[get_property -quiet IS_GLOBAL_INCLUDE $obj] eq "1"} {
            emit review "global include: $path"
        }
        switch -exact -- $type {
            IP - "Block Designs" {
                set name [file rootname [file tail $path]]
                if {![regexp {^[a-zA-Z][a-zA-Z0-9_]*$} $name]} { error "unsupported module name: $name" }
                set kind [expr {$type eq "IP" ? "ip" : "bd"}]
                lappend exports [list $kind $name]
            }
            VHDL - "VHDL 2008" - Verilog - SystemVerilog {
                dict set hdl $path [list $type [get_property LIBRARY $obj]]
            }
            "Verilog Header" - "SystemVerilog Header" {
                emit note "headers are resolved through HDL includes: $path"
            }
            default { emit review "unsupported $type input: $path" }
        }
    }
    # Preserve the active compilation order without introducing generated
    # sources. Also keep enabled files outside the current top's hierarchy.
    foreach obj [get_files -quiet -compile_order sources -used_in synthesis -of_objects $fs] {
        set path [get_property NAME $obj]
        if {[dict exists $hdl $path]} {
            emit hdl {*}[dict get $hdl $path] $path
            dict unset hdl $path
        }
    }
    dict for {path info} $hdl { emit hdl {*}$info $path }
    return $exports
}

proc constraints {fs} {
    set pending {}
    foreach obj [get_files -quiet -of_objects $fs] {
        if {![selected $obj]} { continue }
        set used [get_property USED_IN $obj]
        if {[get_property FILE_TYPE $obj] ne "XDC" ||
            "synthesis" ni $used || "implementation" ni $used ||
            [get_property -quiet SCOPED_TO_REF $obj] ne "" ||
            [get_property -quiet SCOPED_TO_CELLS $obj] ne ""} {
            emit review "unsupported scoped, stage-specific or non-XDC constraint: $obj"
            continue
        }
        dict set pending [get_property NAME $obj] 1
    }
    foreach obj [get_files -quiet -compile_order constraints -used_in synthesis -of_objects $fs] {
        set path [get_property NAME $obj]
        if {[dict exists $pending $path]} {
            emit xdc $path
            dict unset pending $path
        }
    }
    foreach path [dict keys $pending] { emit review "constraint absent from compile order: $path" }
}

# write_ip_tcl is forbidden on a read-only project. Only export from a
# private Save As, never reopen the original for writing or upgrade IP.
proc export_designs {exports} {
    stage exports
    set root [file normalize sandbox]
    save_project_as -exclude_run_results snapshot $root
    if {[file normalize [get_property DIRECTORY [current_project]]] ne $root} {
        error "expected private copy of project"
    }
    set locked [get_ips -quiet -filter {IS_LOCKED == 1}]
    if {[llength $locked]} { error "locked IP in saved project: $locked; no upgrade attempted" }
    file mkdir ip bd
    foreach entry $exports {
        lassign $entry kind name
        stage "$kind $name"
        if {$kind eq "ip"} {
            set ip [get_ips -quiet $name]
            if {[llength $ip] != 1 || [get_property NAME $ip] ne $name || [get_property IS_LOCKED $ip]} {
                error "missing, ambiguous or locked standalone IP: $name"
            }
            write_ip_tcl $ip [file join ip ${name}.tcl]
        } else {
            set bd [get_files -quiet ${name}.bd]
            if {[llength $bd] != 1 || [string first "$root/" [file normalize $bd]] != 0} {
                error "expected one private block design: $name"
            }
            open_bd_design $bd
            # An archived project may have no generated products. Validate
            # and save the private diagram here, not implicitly in make_wrapper
            # after write_bd_tcl has already reported BD 5-339.
            validate_block $name
            check_messages
            if {[llength [get_bd_cells -quiet -hier -filter {TYPE == module}]]} {
                emit review "RTL module references in block design $name"
            }
            write_bd_tcl -include_layout [file join bd ${name}.tcl]
            # Even an unmodified generated wrapper can have IS_GENERATED=0.
            # Compare against a fresh VHDL wrapper before omitting any HDL.
            set_property TARGET_LANGUAGE VHDL [current_project]
            set wrapper [make_wrapper -force -top -files $bd]
            file copy $wrapper [file join bd ${name}_wrapper.vhd]
        }
        emit $kind $name
    }
}

proc inspect_project {} {
    global xpr
    check_release
    stage inventory
    open_project -read_only $xpr
    lassign [active_runs] synth impl
    set project [current_project]
    set fs [get_property SRCSET $synth]
    if {[get_property DESIGN_MODE $fs] ne "RTL"} { error "expected an RTL design fileset" }
    set part [get_property PART $synth]
    set board [get_property -quiet BOARD_PART $project]
    if {$board ne ""} { emit note "board preset $board is not imported; using part $part" }
    set library [get_property -quiet TOP_LIB $fs]
    if {$library eq ""} { set library [get_property DEFAULT_LIB $project] }
    emit project [get_property NAME $project] $part $library [get_property TOP $fs]
    if {[get_property SOURCE_MGMT_MODE $project] eq "None"} { emit manual }
    foreach obj [list $project $fs] {
        if {[get_property -quiet IP_REPO_PATHS $obj] ne ""} { emit review "custom IP repositories on $obj" }
    }
    foreach value [get_property GENERIC $fs] { emit parameter $value }
    foreach value [get_property VERILOG_DEFINE $fs] { emit define $value }
    foreach path [get_property INCLUDE_DIRS $fs] {
        if {[file pathtype $path] ne "absolute"} { set path [file join [file dirname $xpr] $path] }
        emit include [file normalize $path]
    }
    foreach sim [get_filesets -quiet -filter {FILESET_TYPE == SimulationSrcs}] {
        if {[llength [get_files -quiet -of_objects $sim]]} { emit note "simulation fileset not imported: $sim" }
    }
    set synthesis [run_settings $synth]
    set implementation [run_settings $impl]
    set exports [inputs $fs]
    constraints [get_property CONSTRSET $synth]
    if {[llength $exports]} { export_designs $exports }
    close_project
    stage settings
    create_project -in_memory -part $part
    overrides synthesis $synthesis
    overrides implementation $implementation
    close_project
    check_messages
}

set inventory [open inventory.tsv w]
fconfigure $inventory -encoding utf-8 -translation lf
if {[catch {inspect_project} message]} {
    puts stderr "SHIRAN: $message"
    exit 1
}
close $inventory
record completed.txt import
exit 0
