-- blinky.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

library ieee;
use ieee.std_logic_1164.all;
library logic_lib;

entity blinky is
    generic (bits : positive := 20);
    port (clk : in std_logic; led : out std_logic);
end entity;

architecture rtl of blinky is
begin
    counter : entity logic_lib.divider
        generic map (bits => bits)
        port map (clk => clk, led => led);
end architecture;
