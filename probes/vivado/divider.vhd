library ieee;
use ieee.std_logic_1164.all;
use ieee.numeric_std.all;
use work.widths.all;

entity divider is
    generic (bits : positive := default_bits);
    port (clk : in std_logic; led : out std_logic);
end entity;

architecture rtl of divider is
    signal count : unsigned(bits - 1 downto 0) := (others => '0');
begin
    process (clk)
    begin
        if rising_edge(clk) then
            count <= count + 1;
        end if;
    end process;

    led <= count(count'high);
end architecture;
