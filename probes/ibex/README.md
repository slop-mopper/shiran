# Ibex: standalone SystemVerilog reference

This is a Verilator baseline for future shiran support. The core lint and
the ALU simulation have different tops. Neither runs CPU firmware.

From the shiran root in Bash, with Verilator 5.032 on `PATH`:

```bash
set -euo pipefail
work=$(mktemp -d)
echo "$work"
rev=85b41d552f14f17c3ef7e45d49f92fa216289785
curl -fsSL "https://codeload.github.com/lowRISC/ibex/tar.gz/$rev" -o "$work/ibex.tgz"
tar -xzf "$work/ibex.tgz" -C "$work" --strip-components=1
cp probes/ibex/test_alu.sv "$work/"
cd "$work"

# Supply the packages before consumers; this is not an inferred shiran plan.
prim=vendor/lowrisc_ip/ip/prim/rtl
gen=vendor/lowrisc_ip/ip/prim_generic/rtl
dv=vendor/lowrisc_ip/dv/sv/dv_utils
mapfile -t core < <(awk '$2 ~ /^rtl\/ibex_[a-z_]+\.sv$/ {print $2}' ibex_core.core)
test "${#core[@]}" = 21
verilator --lint-only --top-module ibex_core --MMD --Mdir out \
    -I"$dv" -I"$prim" -I"$gen" \
    "$prim"/{prim_util_pkg,prim_mubi_pkg,prim_secded_pkg,prim_cipher_pkg}.sv \
    "$gen"/prim_ram_1p_pkg.sv rtl/ibex{,_cheriot}_pkg.sv rtl/ibex_icache.sv "${core[@]}"

verilator --binary --timing --top-module test_alu --Mdir alu \
    rtl/ibex_pkg.sv rtl/ibex_alu.sv test_alu.sv
./alu/Vtest_alu
```

Expect `IBEX ALU: 7 checks passed`. Inspect `out/Vibex_core__ver.d` for
the actual lint inputs. The source selection above is specific to this
[revision of lowRISC Ibex](https://github.com/lowRISC/ibex/tree/85b41d552f14f17c3ef7e45d49f92fa216289785).
Remove the temporary directory when finished.
