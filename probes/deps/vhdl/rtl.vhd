library support;
use work.dims.all;
architecture rtl of leaf is
begin
    -- A selected name without a use clause for this package.
    result <= support.sizes.twice(columns);
end architecture;
