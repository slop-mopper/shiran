# clock.xdc
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

create_clock -period 20.000 -name sys_clk [get_ports clk]
set_output_delay -clock sys_clk -max 1.000 [get_ports led]
set_output_delay -clock sys_clk -min 0.000 [get_ports led]
