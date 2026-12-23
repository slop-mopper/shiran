-- dims.vhd
-- SPDX-License-Identifier: MPL-2.0
-- This file was created by an AI model: gpt-6.3-astra

library support;
context support.shared_ctx;
package dims is new support.shape generic map (n => width);
