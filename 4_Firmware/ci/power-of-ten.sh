#!/usr/bin/env bash
# Measures the production code against the Power of Ten (power-of-ten.py says how, and with which
# tools) and writes 4_Firmware/power-of-ten/measures.md and the summary of its CARTE.md.
#
# Run by hand, from anywhere: `bash 4_Firmware/ci/power-of-ten.sh`. It is not a gate: no job plays
# it, and it fails only when a tool fails to run, never on what it measures. It needs what
# check.sh needs (the network, a C++ compiler) and make, nm and python3; it installs the pinned
# toolchain itself (rust-env.sh). It builds in 4_Firmware/target/power-of-ten/, apart from the
# suite's build.

set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/rust-env.sh"
cd "$FIRMWARE_DIR"
exec python3 "$FIRMWARE_DIR/ci/power-of-ten.py" "$@"
