# build.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Non-project batch flow. Rust supplies the inputs as Tcl data above.
proc worst_slack {delay} {
    set paths [get_timing_paths -delay_type $delay -max_paths 1]
    if {[llength $paths] != 1} {
        error "no constrained $delay timing path; check clock and I/O constraints"
    }
    set slack [get_property SLACK $paths]
    if {![string is double -strict $slack] || !(abs(double($slack)) < Inf)} {
        error "missing or invalid $delay timing slack"
    }
    return $slack
}

proc prepare_ip {name path} {
    set ip [load_ip $name $path]
    set xci [get_files -quiet [list [get_property IP_FILE $ip]]]
    if {[llength $xci] != 1} {
        error "cannot resolve XCI for IP '$name'"
    }
    generate_target synthesis $ip
    if {[get_property GENERATE_SYNTH_CHECKPOINT $xci]} {
        synth_ip $ip
    }
    check_messages
}

proc build {} {
    global part top top_library sources constraints generics verilog_options goal allow_negative_slack ips blocks
    initialise
    if {$goal eq "export-hw" && ![llength [info commands write_hw_platform]]} {
        error "this Vivado has no write_hw_platform command for XSA export"
    }
    configure_runs
    set_property DEFAULT_LIB $top_library [current_project]
    foreach entry $ips {
        prepare_ip {*}$entry
    }

    # Leave the block design's synthesis checkpoint mode to Vivado.
    # Use the returned wrapper path: the output tree belongs to Vivado.
    foreach entry $blocks {
        lassign $entry name path
        set_property TARGET_LANGUAGE VHDL [current_project]
        set bd [load_block $name $path]
        generate_target all $bd
        # For one BD, make_wrapper returns a path, not a Tcl list.
        # Using lindex here would split a checkout path containing spaces.
        set wrapper [make_wrapper -files $bd -top]
        check_messages
        if {[file tail $wrapper] ne "${name}_wrapper.vhd" ||
            ![file isfile $wrapper] || [file size $wrapper] == 0} {
            error "expected one VHDL wrapper for '$name', got '$wrapper'"
        }
        read_vhdl -vhdl2008 -library $top_library [list $wrapper]
        check_messages
    }

    stage inputs
    foreach source $sources {
        lassign $source language library path
        switch -exact -- $language {
            vhdl { read_vhdl -vhdl2008 -library $library [list $path] }
            verilog { read_verilog -library $library [list $path] }
            systemverilog { read_verilog -sv -library $library [list $path] }
            default { error "unknown source language '$language'" }
        }
    }
    foreach path $constraints {
        read_xdc [list $path]
    }

    run_step synth synth_design [list -top $top -part $part {*}$generics {*}$verilog_options {*}$options(synth_design)]
    report_utilization -file synth-utilisation.rpt
    write_checkpoint synth.dcp
    check_messages
    if {$goal eq "synth"} { return }

    run_step opt opt_design $options(opt_design)
    if {$enabled(power_opt_design)} { run_step power power_opt_design {} }
    run_step place place_design $options(place_design)
    if {$enabled(post_place_power_opt_design)} { run_step post-place-power power_opt_design {} }
    if {$enabled(phys_opt_design)} { run_step phys-opt phys_opt_design $options(phys_opt_design) }
    run_step route route_design $options(route_design)
    if {$enabled(post_route_phys_opt_design)} {
        run_step post-route-phys-opt phys_opt_design $options(post_route_phys_opt_design)
    }
    report_route_status -file route.rpt
    report_utilization -file utilisation.rpt
    report_timing_summary -delay_type min_max -file timing.rpt
    write_checkpoint routed.dcp
    if {![report_route_status -boolean_check ROUTED_FULLY] ||
        [report_route_status -boolean_check ERRORS_IN_ROUTES]} {
        error "incomplete routing or routing errors; see route.rpt"
    }

    stage timing
    set setup [worst_slack max]
    set hold [worst_slack min]
    puts "SHIRAN: worst setup slack $setup ns, hold slack $hold ns"
    record slack.txt [list $setup $hold]
    if {$setup < 0 || $hold < 0} {
        if {!$allow_negative_slack} {
            error "negative slack; see timing.rpt"
        }
        puts stderr "SHIRAN: WARNING: continuing despite negative slack (--allow-failed-timing-closure)"
    }
    check_messages
    if {$goal eq "impl"} { return }

    # Export from this routed design before the XSA flow closes it. The
    # presence of instantiated debug cores, not a manifest IP name, matters.
    if {[llength [get_debug_cores -quiet]]} {
        stage probes
        write_debug_probes design.ltx
        check_messages
        if {![file isfile design.ltx] || [file size design.ltx] == 0} {
            error "missing debug probes for the routed design"
        }
    }

    if {$goal eq "export-hw"} {
        # 2021.1 rejects the live non-project design. Reopen the checkpoint
        # from this invocation on all releases. The export runs bit generation
        # itself; a second write_bitstream would embed a different timestamp.
        stage handoff
        # JTAG identifies silicon, not the package and speed grade.
        record device.txt [get_property DEVICE [get_parts $part]]
        set output [pwd]
        close_project
        # The internal bit generator splits unquoted paths containing spaces.
        if {[info exists ::xsa_scratch]} { cd $::xsa_scratch }
        open_checkpoint [file join $output routed.dcp]
        check_messages
        write_hw_platform -fixed -include_bit design.xsa
        if {[info exists ::xsa_scratch]} {
            check_messages
            file copy design.xsa [file join $output design.xsa]
            cd $output
        }
    } else {
        stage bitstream
        write_bitstream design.bit
    }
    check_messages
}

if {[catch {build} message]} {
    puts stderr "SHIRAN: $message"
    exit 1
}
record completed.txt $goal
exit 0
