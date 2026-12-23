# CTU CAN FD: opt-in VHDL regression

Run these Bash commands from the shiran root on Linux. The download is a
[pinned GitHub copy](https://github.com/djmazure/ctucanfd_ip_core/tree/f25fe172730ae620ca44d8e7bca13a83ef2a34db)
of CTU CAN FD, not a build dependency. Only HDL and source lists are needed.
Keep the temporary directory for logs and remove it when finished.

```bash
set -euo pipefail
cargo +stable build --release --locked
shiran="$PWD/target/release/shiran"
probe="$PWD/probes/ctu"
work=$(mktemp -d)
echo "$work"
rev=f25fe172730ae620ca44d8e7bca13a83ef2a34db
curl -fsSL "https://codeload.github.com/djmazure/ctucanfd_ip_core/tar.gz/$rev" -o "$work/ctu.tgz"
tar -xzf "$work/ctu.tgz" -C "$work" --strip-components=1 \
    "ctucanfd_ip_core-$rev/src" "ctucanfd_ip_core-$rev/test"
cp "$probe"/{shiran.toml,read_id.vhd,feature.toml} "$work/"
cd "$work"
"$shiran" sources
"$shiran" test
```

The first test adds one bench to 89 unordered RTL files. Expect
`CTU DEVICE_ID=0207CAFD` on both NVC and GHDL. The assertion checks the low
16 bits, not the version. No hardware or CAN interface is needed.

## CTU's own tests

`feature.toml` uses the standalone bench, not the alternate gate-level or
VUnit top. It selects 89 RTL and 213 verification files. CTU's data sets
exceed NVC 1.23.1's default limits. Pass a local wrapper to shiran rather
than changing the installation. Continue in the same shell:

```bash
"$shiran" --manifest feature.toml sources --test loopback >plan.tsv
wc -l plan.tsv
cat >nvc-large <<'EOF'
#!/bin/sh
set -eu
for arg in "$@"; do
    case "$arg" in
        -a|-e|-r) echo "$arg" >>"$COUNT_LOG"; break ;;
    esac
done
exec "$SHIRAN_NVC_CACHE_INPUTS" -M 64m -H 256m "$@"
EOF
chmod +x nvc-large
export COUNT_LOG="$PWD/stages.log"
export SHIRAN_NVC="$PWD/nvc-large" SHIRAN_NVC_CACHE_INPUTS="$(command -v nvc)"
for phase in cold warm clean; do
    : >"$COUNT_LOG"
    args=()
    if [[ $phase == clean ]]; then args=(--no-cache); fi
    "$shiran" --manifest feature.toml test "${args[@]}" >"$phase.log" 2>&1
    grep -E 'Test name:|VIP: Test PASSED|^PASS |^REUSE |^CACHE ' "$phase.log"
    test "$(grep -c 'VIP: Test PASSED' "$phase.log")" = 2
    if [[ $phase == warm ]]; then
        grep -q '^CACHE hit' "$phase.log"
        test "$(grep -cx -- -a "$COUNT_LOG")" = 0
    else
        test "$(grep -cx -- -a "$COUNT_LOG")" = 302
    fi
    test "$(grep -cx -- -e "$COUNT_LOG")" = 2
    test "$(grep -cx -- -r "$COUNT_LOG")" = 2
done
```

These runs exercise `device_id` and `mode_loopback`, not the entire suite.
The latter uses explicit nominal and data bit timing. Start in a fresh
temporary checkout. Expect 302, 0 and 302 analyses respectively, with two
independent elaborations and simulations every time. Count tool calls
rather than `analyse-*.log` files: those logs are copied to both tests.

The [GHDL mcode comparison](../../INVESTIGATION.md#ctu-standalone-test-environment)
requires a **temporary copy** of the downloaded bench. In that copy change
`simulators` to `["ghdl"]` in `feature.toml` and initialise `last_clk_event`
to `0 ns` in `test/main_tb/agents/timestamp_agent/timestamp_agent.vhd`.
Use `SHIRAN_GHDL` for the wrapper, set `SHIRAN_GHDL_CACHE_INPUTS` to the
absolute path to the mcode executable and replace the wrapper's last line
with `exec "$SHIRAN_GHDL_CACHE_INPUTS" "$@"`. This is not a pass on the original
verification sources.

## Optional independent order check

In a Python environment with `vunit-hdl==4.7.1`, still in `$work`, run
`python3 "$probe/check_plan.py" "$shiran"`. This compares file selection
against CTU's four source lists, checks the order against VUnit's direct
analysis edges, then shuffles both libraries' files five times. It does
not need a simulator. Neither the runner nor the HDL tests require Python.
