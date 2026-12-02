#!/usr/bin/env bash
# The tests of check.sh's installation of cargo-deny, on copies of check.sh and of its ci/tools/:
# the committed archive installs cargo-deny 0.20.2, which runs; that archive with one byte changed,
# or missing, fails the installation with the message that names it, and leaves no cargo-deny
# behind. check.sh holds no URL of github.com.
# No network: each run is watched — spies in PATH for the network's tools — and, where the machine
# allows a user namespace, the committed archive is installed again with no network at all
# (`unshare -rn`).
# Played by check.sh before the installation; anywhere with bash, sha256sum, tar and gzip:
#   bash 4_Firmware/ci/tests/check-cargo-deny_test.sh

set -euo pipefail

CI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT

[ "$(uname -m)" = x86_64 ] || { echo "check-cargo-deny_test: no pinned cargo-deny for $(uname -m)" >&2; exit 1; }

mkdir "$T/spy"
for tool in curl wget ssh scp rsync nc ncat socat telnet ftp git; do
    printf '#!/bin/sh\necho "%s $*" >>"$CCD_TEST_TOOLS_LOG"\nexit 1\n' "$tool" >"$T/spy/$tool"
    chmod +x "$T/spy/$tool"
done

failures=0
fail() {
    echo "check-cargo-deny_test: FAIL: $*" >&2
    failures=$((failures + 1))
}
fresh() { # a copy of check.sh and of ci/tools/ in $T/ci
    rm -rf "$T/ci" "$T/out"
    mkdir "$T/ci"
    cp "$CI/check.sh" "$T/ci/"
    cp -R "$CI/tools" "$T/ci/"
}
run() { # [PREFIX...]: the installation from $T/ci into $T/out, watched; stdout $T/stdout, stderr $T/err
    status=0
    rm -f "$T/tools.log"
    CCD_TEST_TOOLS_LOG="$T/tools.log" PATH="$T/spy:$PATH" \
        "$@" bash "$T/ci/check.sh" --install-cargo-deny "$T/out" >"$T/stdout" 2>"$T/err" || status=$?
    if [ -s "$T/tools.log" ]; then
        fail "the installation called a network tool: $(cat "$T/tools.log")"
    fi
}
expect_installed() { # CASE
    if [ "$status" -ne 0 ]; then
        fail "$1: the installation failed ($status): $(cat "$T/err")"
        return
    fi
    if [ "$(cat "$T/stdout")" != "$T/out/cargo-deny" ]; then
        fail "$1: printed '$(cat "$T/stdout")', not $T/out/cargo-deny"
        return
    fi
    if [ "$("$T/out/cargo-deny" --version 2>&1)" != "cargo-deny 0.20.2" ]; then
        fail "$1: the installed binary says '$("$T/out/cargo-deny" --version 2>&1)'"
    fi
}
expect_refused() { # CASE MESSAGE
    if [ "$status" -eq 0 ]; then
        fail "$1: the installation passed"
    elif ! grep -qF -- "$2" "$T/err"; then
        fail "$1: the installation failed without '$2': $(cat "$T/err")"
    fi
    if [ -e "$T/out/cargo-deny" ]; then
        fail "$1: a cargo-deny was installed all the same"
    fi
}

archive() { echo "$T/ci/tools/cargo-deny-0.20.2-x86_64-unknown-linux-musl.tar.gz"; }

# The committed archive installs cargo-deny.
fresh
run
expect_installed "the committed archive"

# One byte changed: the archive's 1000th byte, inverted.
fresh
byte="$(od -An -tu1 -j999 -N1 "$(archive)" | tr -d ' ')"
printf "\\$(printf '%03o' $((255 - byte)))" | dd of="$(archive)" bs=1 seek=999 conv=notrunc status=none
run
expect_refused "one byte changed" "does not match its pinned SHA-256"

# The archive missing.
fresh
rm "$(archive)"
run
expect_refused "the archive missing" "is missing"

# No network at all, where the machine allows a user namespace.
if unshare -rn true 2>/dev/null; then
    fresh
    run unshare -rn
    expect_installed "the committed archive, with no network (unshare -rn)"
else
    echo "check-cargo-deny_test: no user namespace here, the run without network is skipped" >&2
fi

if grep -n 'github\.com' "$CI/check.sh" >&2; then
    fail "check.sh holds a URL of github.com"
fi

if [ "$failures" -ne 0 ]; then
    echo "check-cargo-deny_test: $failures failure(s)" >&2
    exit 1
fi
echo "check-cargo-deny_test: all cases passed" >&2
