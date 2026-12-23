-- stepper_tb.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

library ieee;
use ieee.std_logic_1164.all;
library logic_lib;

entity stepper_tb is
    generic (scenario : natural := 0);
end entity;

architecture test of stepper_tb is
    signal clk   : std_logic := '0';
    signal value : std_logic_vector(3 downto 0);
begin
    clk <= not clk after 5 ns;
    dut : entity logic_lib.stepper port map (clk => clk, value => value);

    process
    begin
        wait until falling_edge(clk);
        assert value = x"3" report "wrong first step" severity failure;
        for i in 1 to 5 loop
            wait until falling_edge(clk);
        end loop;
        assert value = x"2" report "wrong wrap-around" severity failure;

        case scenario is
            when 0 => null;
            when 1 => assert false report "probe error" severity error;
            when 2 => assert false report "probe failure" severity failure;
            when 3 => wait; -- The clock keeps running.
            when 4 => std.env.finish(1);
            when others => std.env.finish;
        end case;
        -- Deliberately reachable if a simulator continues after severity error.
        report "STEPPER_COMPLETE" severity note;
        std.env.finish;
    end process;
end architecture;
