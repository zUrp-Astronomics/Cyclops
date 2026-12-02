# shellcheck shell=bash
# SOURCE: cyclops — 4_Firmware/ci/rust-env.sh, sourced by check.sh
# AUTHOR: engineer
# DATE: 2026-10-11
# STATUS: active
#
# Makes the pinned Rust toolchain available, on a machine that may have no Rust at all, and exports
# RUST_TOOLCHAIN, the version `4_Firmware/rust-toolchain.toml` names. Three cases, in this order:
#
# - rustup is on the PATH (a workstation, a pod): it installs the toolchain if it lacks it, as before;
# - no rustup, but the toolchain is already on the PATH, at that version, with clippy and rustfmt:
#   it is used as it is, and rustup is neither downloaded nor run. That is CI's case: the steps
#   `Outils — Rust` and `Dépendances — Rust` of `.gitea/workflows/ci.yml` (scripts/ci/recettes/
#   rust.sh) put the toolchain on the PATH and the crates under the job's cargo configuration;
# - neither: rustup is downloaded at a pinned version, checked against its SHA-256 before it runs,
#   and installs the toolchain; rustup checks what it downloads against the release manifest.
#
# CARGO_HOME and RUSTUP_HOME are kept if the caller set them, else they live in HOME; $CARGO_HOME/bin
# goes first on the PATH but in the second case (rustup's proxies and the images' build.sh rely on
# it). With rustup, the toolchain comes with the `targets` of rust-toolchain.toml (aarch64, for the
# Pi): rustup installs their `rust-std` with it.
#
# When the toolchain cannot be had — rustup cannot be downloaded, or cannot install it (no network,
# a read-only rustup) — it returns 75, the code of a prerequisite unavailable (`## Test`, CLAUDE.md;
# the relevance probe reads it). Any other failure returns 1.
#
# Needs: bash, sha256sum, a C linker (cc) for Rust to link with; curl in the third case.

RUSTUP_VERSION=1.29.1
# From https://static.rust-lang.org/rustup/archive/1.29.1/<triple>/rustup-init.sha256
RUSTUP_INIT_SHA256_X86_64=dda7234360b7f578ca8b0ddcb80145646fa61a67c1720a5abc7051b35c9fcb71
RUSTUP_INIT_SHA256_AARCH64=15f6e4ce9f583b929c996c91562bad6d4454f3281de858b02cdfdef615fac433

FIRMWARE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export FIRMWARE_DIR

export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"

rust_env_fail() {
    echo "rust-env: $*" >&2
    return 1
}

# A prerequisite that cannot be had: the code 75.
rust_env_unavailable() {
    echo "rust-env: prerequisite unavailable: $*" >&2
    return 75
}

rust_env_install_rustup() {
    local triple sha tmp
    case "$(uname -m)" in
        x86_64) triple=x86_64-unknown-linux-gnu sha=$RUSTUP_INIT_SHA256_X86_64 ;;
        aarch64) triple=aarch64-unknown-linux-gnu sha=$RUSTUP_INIT_SHA256_AARCH64 ;;
        *) rust_env_fail "no pinned rustup for $(uname -m)" || return ;;
    esac
    command -v curl >/dev/null 2>&1 || { rust_env_unavailable "curl, to download rustup"; return; }
    tmp="$(mktemp -d)"
    echo "rust-env: installing rustup $RUSTUP_VERSION into $CARGO_HOME" >&2
    curl --proto '=https' --tlsv1.2 --silent --show-error --fail --location --retry 3 --retry-all-errors \
        --output "$tmp/rustup-init" \
        "https://static.rust-lang.org/rustup/archive/$RUSTUP_VERSION/$triple/rustup-init" ||
        { rust_env_unavailable "rustup could not be downloaded"; return; }
    echo "$sha  $tmp/rustup-init" | sha256sum --check --quiet ||
        rust_env_fail "rustup-init does not match its pinned SHA-256" || return
    chmod +x "$tmp/rustup-init"
    "$tmp/rustup-init" -y --quiet --no-modify-path --profile minimal --default-toolchain none ||
        { rust_env_unavailable "rustup-init failed"; return; }
    rm -rf "$tmp"
}

# The toolchain on the PATH is the pinned one, with the components the checks run: its rustc and
# its cargo at that version (read in the workspace, where a rustup proxy would read
# rust-toolchain.toml), clippy and rustfmt.
rust_env_posed() {
    (
        cd "$FIRMWARE_DIR" || exit 1
        [ "$(rustc -V 2>/dev/null | cut -d' ' -f2)" = "$RUST_TOOLCHAIN" ] &&
            [ "$(cargo -V 2>/dev/null | cut -d' ' -f2)" = "$RUST_TOOLCHAIN" ] &&
            cargo clippy -V >/dev/null 2>&1 && cargo fmt --version >/dev/null 2>&1
    )
}

RUST_TOOLCHAIN="$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$FIRMWARE_DIR/rust-toolchain.toml")"
[ -n "$RUST_TOOLCHAIN" ] || { rust_env_fail "no channel in rust-toolchain.toml"; return 1; }
export RUST_TOOLCHAIN

if ! command -v rustup >/dev/null 2>&1 && [ ! -x "$CARGO_HOME/bin/rustup" ] && rust_env_posed; then
    echo "rust-env: Rust $RUST_TOOLCHAIN is on the PATH ($(command -v cargo)), with clippy and rustfmt: rustup is not used" >&2
else
    export PATH="$CARGO_HOME/bin:$PATH"
    if ! command -v rustup >/dev/null 2>&1; then
        rust_env_install_rustup || return
    fi
    rustup toolchain install "$RUST_TOOLCHAIN" --profile minimal --component clippy,rustfmt >&2 ||
        { rust_env_unavailable "rustup cannot install Rust $RUST_TOOLCHAIN"; return; }
fi
