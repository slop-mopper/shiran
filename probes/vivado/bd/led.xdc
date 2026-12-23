# led.xdc
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Fixture only, not board pin assignments. The PS7 supplies the fabric clock.
set_property -dict {PACKAGE_PIN W11 IOSTANDARD LVCMOS33} [get_ports {led[0]}]
