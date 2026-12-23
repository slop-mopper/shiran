# runs.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Setting STRATEGY on an in-memory run does not by itself configure
# non-project commands. Translate the pinned release's changed step
# properties, not a hand-maintained list of strategy definitions.
proc apply_strategy {run strategy} {
    upvar 1 options options enabled enabled selections selections
    if {[lsearch -exact [list_property_value STRATEGY $run] $strategy] < 0} {
        error "unknown strategy '$strategy' for $run"
    }
    set defaults {}
    foreach key [list_property $run] {
        if {[string match STEPS.* $key]} {
            dict set defaults $key [get_property $key $run]
        }
    }
    set_property STRATEGY $strategy $run
    if {[get_property STRATEGY $run] ne $strategy} {
        error "Vivado did not select strategy '$strategy' for $run"
    }
    puts "SHIRAN: $run strategy $strategy"
    foreach key [list_property $run] {
        if {![string match STEPS.* $key]} { continue }
        set value [get_property $key $run]
        set step [string tolower [lindex [split $key .] 1]]
        if {[string match STEPS.*.IS_ENABLED $key] && [info exists enabled($step)]} {
            # Even an unchanged managed-run default can add a step,
            # e.g. physical optimisation after placement.
            set enabled($step) $value
            continue
        }
        if {[dict exists $defaults $key] && [dict get $defaults $key] eq $value} {
            continue
        }
        set option -[string tolower [lindex [split $key .] end]]
        switch -exact -- $key {
            STEPS.SYNTH_DESIGN.ARGS.CONTROL_SET_OPT_THRESHOLD -
            STEPS.SYNTH_DESIGN.ARGS.FLATTEN_HIERARCHY -
            STEPS.SYNTH_DESIGN.ARGS.FSM_EXTRACTION -
            STEPS.SYNTH_DESIGN.ARGS.RESOURCE_SHARING -
            STEPS.SYNTH_DESIGN.ARGS.SHREG_MIN_SIZE {
                lappend options(synth_design) $option $value
            }
            STEPS.SYNTH_DESIGN.ARGS.KEEP_EQUIVALENT_REGISTERS -
            STEPS.SYNTH_DESIGN.ARGS.NO_LC {
                if {!$value} { error "cannot disable $key for '$strategy'" }
                lappend options(synth_design) $option
            }
            {STEPS.ROUTE_DESIGN.ARGS.MORE OPTIONS} {
                if {$value ne "-tns_cleanup"} { error "unsupported $key for '$strategy': $value" }
                lappend options(route_design) $value
            }
            default {
                if {![string match STEPS.*.ARGS.DIRECTIVE $key] || ![info exists options($step)]} {
                    error "unsupported strategy setting for '$strategy': $key=$value"
                }
                dict set selections $step $value
            }
        }
    }
}

# Without overrides, keep the original non-project sequence and do not
# require any run API. A physical optimisation directive enables its step.
proc configure_runs {} {
    global strategies directives goal
    upvar 1 options options enabled enabled
    array set options {
        synth_design {} opt_design {} place_design {} phys_opt_design {}
        route_design {} post_route_phys_opt_design {}
    }
    array set enabled {
        power_opt_design 0 post_place_power_opt_design 0
        phys_opt_design 0 post_route_phys_opt_design 0
    }
    if {![dict size $strategies] && ![dict size $directives]} { return }
    stage settings
    set selections {}
    dict for {kind strategy} $strategies {
        if {$kind eq "implementation" && $goal eq "synth"} { continue }
        apply_strategy [current_run -$kind] $strategy
    }
    dict for {step directive} [dict merge $selections $directives] {
        if {$step eq "synth_design"} {
            set run [current_run -synthesis]
        } else {
            if {$goal eq "synth"} { continue }
            set run [current_run -implementation]
        }
        set key STEPS.[string toupper $step].ARGS.DIRECTIVE
        if {[lsearch -exact [list_property_value $key $run] $directive] < 0} {
            error "unknown $step directive '$directive'"
        }
        if {[dict exists $directives $step] && [info exists enabled($step)]} {
            set enabled($step) 1
        }
        lappend options($step) -directive $directive
    }
    check_messages
}

# Keep the command name fixed by the caller; expand options as Tcl words.
proc run_step {stage_name command options} {
    stage $stage_name
    puts "SHIRAN: $command $options"
    $command {*}$options
}
