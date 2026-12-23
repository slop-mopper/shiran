# classic.tcl
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Classic Vitis: use HSI for discovery and XSCT for platform generation.
proc record {path value} {
    set file [open $path w]
    puts $file $value
    close $file
}

# XSCT can read a non-existent instance back verbatim from bsp config.
# Resolve selected peripherals while the hardware design is still open.
proc bsp_settings {} {
    if {![file exists bsp.txt]} { return {} }
    set file [open bsp.txt r]
    set settings [read $file]
    close $file
    foreach {key value} $settings {
        if {$key ni {stdin stdout sleep_timer} || $value eq "none"} { continue }
        set cell [hsi get_cells -hier $value]
        if {[llength $cell] != 1} {
            error "bsp.$key: peripheral '$value' not found uniquely in the XSA"
        }
        if {$key eq "sleep_timer"} {
            set type [hsi get_property IP_NAME $cell]
            if {$type ni {ps7_globaltimer ps7_ttc}} {
                error "bsp.sleep_timer: expected a PS7 global timer or TTC, not '$value'"
            }
            if {[dict exists $settings ttc_select_cntr] && $type ne "ps7_ttc"} {
                error "bsp.ttc_select_cntr requires a TTC sleep_timer"
            }
        }
    }
    return $settings
}

proc run {} {
    global env
    set release [lindex [version] 1]
    record release.txt $release
    if {[join [lrange [split $release .] 0 1] .] ne $env(SHIRAN_EXPECTED_VITIS)} {
        error "Unexpected XSCT release: $release"
    }

    set xsa [file normalize design.xsa]
    set hardware [hsi open_hw_design $xsa]
    set cores [hsi get_cells -hier -filter {IP_TYPE==PROCESSOR}]
    # Convert all HSI handles while the design is open. Access after close
    # (even for printing a name) can crash XSCT.
    set names [join $cores "\n"]
    record processors.txt $names

    if {$env(SHIRAN_DOMAIN) eq ""} {
        hsi close_hw_design $hardware
        record complete.txt processors
        return
    }
    set cpu $env(SHIRAN_PROCESSOR)
    if {[lsearch -exact [split $names "\n"] $cpu] < 0} {
        error "Processor '$cpu' not found"
    }
    set settings [bsp_settings]
    if {$env(SHIRAN_LINKER) eq "1"} {
        # Ask HSI for the default standalone application layout on this CPU.
        # No -compile: only lscript.ld and Xilinx.spec are used, not its BSP.
        hsi generate_app -proc $cpu -os standalone -app empty_application -dir [file normalize layout]
    }
    hsi close_hw_design $hardware

    # An explicit output directory keeps platform generation in XSCT.
    # Selecting an IDE workspace instead would start Eclipse to import it.
    set domain_name $env(SHIRAN_DOMAIN)
    platform create -name board -hw $xsa -out [file normalize ws]
    domain create -name $domain_name -os standalone -proc $cpu
    domain active $domain_name
    foreach {key value} $settings {
        puts "SHIRAN: bsp.$key = $value"
        if {[catch {bsp config $key $value} message]} {
            error "bsp.$key: $message"
        }
    }
    if {[llength $settings]} { bsp write }
    platform write
    platform generate
    foreach {key value} $settings {
        set actual [bsp config $key]
        if {$actual ne $value} {
            error "bsp.$key: requested '$value', Vitis reports '$actual'"
        }
    }
    record complete.txt platform
}

if {[catch {run} message]} {
    puts stderr "SHIRAN: $message"
    puts stderr $::errorInfo
    exit 1
}
exit 0
