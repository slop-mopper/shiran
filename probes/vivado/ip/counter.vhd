-- counter.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

-- Tool exercise only: the parent directory's example pins are not board data.
library ieee;
use ieee.std_logic_1164.all;

entity counter is
    port (clk : in std_logic; led : out std_logic);
end entity;

architecture rtl of counter is
    component tick is
        port (clk : in std_logic; q : out std_logic_vector(11 downto 0));
    end component;
    signal count : std_logic_vector(11 downto 0);
begin
    ticks : tick port map (clk => clk, q => count);
    led <= count(count'high);
end architecture;
