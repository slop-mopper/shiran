-- bench.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

entity check_top is
end entity;

library engine;
architecture test of check_top is
    component leaf is
        port (result : out natural);
    end component;
    signal direct, bound : natural;
begin
    a : entity engine.leaf(rtl) port map (direct);
    b : component leaf port map (bound);

    process
    begin
        wait for 1 ns;
        assert direct = 6 and bound = 6 severity failure;
        report "RESULT_OK";
        std.env.finish;
    end process;
end architecture;
