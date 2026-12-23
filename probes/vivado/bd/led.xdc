# Fixture only, not board pin assignments. The PS7 supplies the fabric clock.
set_property -dict {PACKAGE_PIN W11 IOSTANDARD LVCMOS33} [get_ports {led[0]}]
