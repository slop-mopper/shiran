-- rtl.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

library support;
use work.dims.all;
architecture rtl of leaf is
begin
    -- A selected name without a use clause for this package.
    result <= support.sizes.twice(columns);
end architecture;
