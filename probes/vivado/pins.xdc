# pins.xdc
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Tool exercise only. Not a pin assignment for an arbitrary board.
set_property -dict {PACKAGE_PIN Y9 IOSTANDARD LVCMOS33} [get_ports clk]
set_property -dict {PACKAGE_PIN W11 IOSTANDARD LVCMOS33} [get_ports led]
