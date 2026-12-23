-- read_id.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

-- Read the controller identity through the register bus after reset.
library ieee;
use ieee.std_logic_1164.all;
library ctu_can_fd_rtl;

entity read_id is
end entity;

architecture test of read_id is
    signal clk, reset_n, rd : std_logic := '0';
    signal data : std_logic_vector(31 downto 0);
begin
    clk <= not clk after 5 ns;

    dut : entity ctu_can_fd_rtl.can_top_level
        port map (
            clk_sys => clk, res_n => reset_n,
            res_n_out => open, scan_enable => '0', test_probe => open,
            data_in => (others => '0'), data_out => data,
            adress => (others => '0'), scs => rd, srd => rd, swr => '0',
            sbe => "1111", int => open, can_tx => open, can_rx => '1',
            timestamp => (others => '0')
        );

    process
    begin
        wait for 40 ns;
        reset_n <= '1';
        wait for 100 ns;

        -- Sample after the registered read. The upper half is revision-specific.
        rd <= '1';
        wait until rising_edge(clk);
        wait until falling_edge(clk);
        assert data(15 downto 0) = x"CAFD"
            report "bad device ID: " & to_hstring(data) severity failure;
        report "CTU DEVICE_ID=" & to_hstring(data);
        std.env.finish;
    end process;
end architecture;
