-- reverse.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

library ieee;
use ieee.std_logic_1164.all;

entity reverse_board is
    generic (bits : positive := 16);
    port (clk : in std_logic; led : out std_logic);
end entity;

architecture rtl of reverse_board is
    component Counter is
        generic (Bits : positive);
        port (clk : in std_logic; led : out std_logic);
    end component;
begin
    divider : Counter
        generic map (Bits => bits)
        port map (clk => clk, led => led);
end architecture;
