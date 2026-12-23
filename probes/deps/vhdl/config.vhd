-- config.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

library engine;
configuration checked of check_top is
    for test
        for b : leaf
            use entity engine.leaf(rtl);
        end for;
    end for;
end configuration;
