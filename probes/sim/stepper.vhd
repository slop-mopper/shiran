-- stepper.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

library ieee;
use ieee.std_logic_1164.all;
use ieee.numeric_std.all;
use work.step_pkg.all;

entity stepper is
    port (
        clk   : in  std_logic;
        value : out std_logic_vector(3 downto 0)
    );
end entity;

architecture rtl of stepper is
    signal count : unsigned(value'range) := (others => '0');
begin
    process (clk)
    begin
        if rising_edge(clk) then
            count <= count + step_size;
        end if;
    end process;
    value <= std_logic_vector(count);
end architecture;
