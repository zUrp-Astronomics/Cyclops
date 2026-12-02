#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/cyclops-bench/build-variants.sh
# AUTHOR: engineer
# DATE: 2026-10-15
# STATUS: active
#
# The build step of the cyclops-bench package (cyclops-bench.mk): builds cyclops-bench, and every
# compilation variant of cyclops-solve that variants.conf lists, from the workspace as it is, with
# the pinned rustc — then checks each variant BEFORE it goes into the image. A variant that fails
# a check fails the build, with its name.
#
# Per variant:
# 1. its target features hold none of the ARMv8 Crypto extension the Zero 2 W's A53 lacks
#    (`rustc --print cfg`, with RUSTC_BOOTSTRAP=1 so that ARM's unstable features are listed too);
# 2. built (`cargo build --locked --release -p cyclops-solve`, its own CARGO_TARGET_DIR), the
#    rustc mark checked in its .comment, then stripped as Buildroot strips the image's binaries
#    (`strip --remove-section=.comment --remove-section=.note`, with the strip of its own
#    architecture: Buildroot's own strip would leave the ARMv7 one untouched, and the sizes would
#    not compare). Buildroot does not strip them again (BR2_STRIP_EXCLUDE_DIRS): what is checked
#    here is, byte for byte, what the card runs;
# 3. its ELF: the architecture, and dynamic or static as its target says;
# 4. disassembled (before the strip, which would lose ARM's mapping symbols): no instruction of
#    the Crypto extension (AES, SHA, PMULL);
# 5. run under qemu-user on every frame of the image (frames.txt): each must be solved at its
#    pointing within 0.01° on ra, dec and roll (`cyclops-bench verify`). aarch64: `qemu-aarch64
#    -cpu cortex-a53`, the glibc variants against the image's own glibc (the staging sysroot).
#    ARMv7: `qemu-arm -cpu max` — qemu-arm has no Cortex-A53 model (it is an AArch64 CPU in qemu),
#    and `max` is the ARMv7 CPU that has the ARMv8 AArch32 instructions target-cpu=cortex-a53
#    allows.
#
# Writes into OUT: cyclops-bench; variants/<NAME>/cyclops-solve; variants/variants.txt, the
# manifest the card reads (cyclops-bench's `manifest` module); variants/verify-<NAME>.txt, what
# qemu gave. Environment: WORKSPACE (4_Firmware/), OUT, CONF (variants.conf), TARGET_CC and
# TARGET_CROSS (Buildroot's aarch64 toolchain), STAGING_DIR, CYCLOPS_BENCH_DATA (frames.txt and
# what it names), CYCLOPS_BENCH_HOST (cyclops-bench built for the build machine), CYCLOPS_COMMIT;
# QEMU_AARCH64 and QEMU_ARM (default qemu-aarch64-static, qemu-arm-static).

set -euo pipefail
trap 'echo "build-variants: line $LINENO failed: $BASH_COMMAND" >&2' ERR

fail() {
    echo "build-variants: $*" >&2
    exit 1
}

for var in WORKSPACE OUT CONF TARGET_CC TARGET_CROSS STAGING_DIR CYCLOPS_BENCH_DATA CYCLOPS_BENCH_HOST; do
    [ -n "${!var:-}" ] || fail "$var is not set (ci/build-image.sh sets what Buildroot does not)"
done
QEMU_AARCH64="${QEMU_AARCH64:-qemu-aarch64-static}"
QEMU_ARM="${QEMU_ARM:-qemu-arm-static}"
[ -x "$CYCLOPS_BENCH_HOST" ] || fail "no cyclops-bench for the build machine at $CYCLOPS_BENCH_HOST"
[ -s "$CYCLOPS_BENCH_DATA/frames.txt" ] || fail "no frames.txt in $CYCLOPS_BENCH_DATA"
for tool in "$QEMU_AARCH64" "$QEMU_ARM" arm-linux-gnueabihf-gcc arm-linux-gnueabihf-strip arm-linux-gnueabihf-objdump; do
    command -v "$tool" >/dev/null || fail "$tool is missing (ci/build-image.sh installs it)"
done

cd "$WORKSPACE"
RUSTC_VERSION="$(rustc --version)"
mkdir -p "$OUT/variants"
manifest="$OUT/variants/variants.txt"
: >"$manifest.part"

echo "build-variants: cyclops-bench, aarch64-unknown-linux-gnu" >&2
env -u RUSTFLAGS CARGO_TARGET_DIR="$OUT/cargo-bench" \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$TARGET_CC" \
    cargo build --locked --release -p cyclops-bench --target aarch64-unknown-linux-gnu
install -m 0755 "$OUT/cargo-bench/aarch64-unknown-linux-gnu/release/cyclops-bench" "$OUT/cyclops-bench"

# The mnemonics of the ARMv8 Crypto extension, in AArch64 and in AArch32 (`aese.8`, `vmull.p64`).
CRYPTO='[[:space:]](aese|aesd|aesmc|aesimc|sha1[a-z0-9]*|sha256[a-z0-9]*|sha512[a-z0-9]*|pmull2?|vmull[.]p64)([.][0-9a-z]+)?[[:space:]]'

count=0
while IFS= read -r line; do
    case "$line" in '' | '#'*) continue ;; esac
    IFS=';' read -r name target cargo_env rustflags about <<<"$line"
    [ -n "$name" ] && [ -n "$target" ] && [ -n "$about" ] || fail "variants.conf: cannot read '$line'"
    case "$target" in
        aarch64-unknown-linux-gnu)
            linker="$TARGET_CC" linker_name="Buildroot's aarch64 gcc (the image's glibc)"
            strip="${TARGET_CROSS}strip" objdump="${TARGET_CROSS}objdump"
            linkage=dynamic libc=glibc elf='ARM aarch64' link='dynamically linked'
            qemu=("$QEMU_AARCH64" -cpu cortex-a53 -L "$STAGING_DIR")
            checked="qemu-aarch64 -cpu cortex-a53, against the image's glibc"
            ;;
        aarch64-unknown-linux-musl)
            linker=rust-lld linker_name="rust-lld (Rust's self-contained musl)"
            strip="${TARGET_CROSS}strip" objdump="${TARGET_CROSS}objdump"
            linkage=static libc=musl elf='ARM aarch64' link='static(ally|-pie) linked'
            qemu=("$QEMU_AARCH64" -cpu cortex-a53)
            checked="qemu-aarch64 -cpu cortex-a53"
            ;;
        armv7-unknown-linux-gnueabihf)
            linker=arm-linux-gnueabihf-gcc linker_name="Ubuntu's arm-linux-gnueabihf-gcc and its glibc"
            strip=arm-linux-gnueabihf-strip objdump=arm-linux-gnueabihf-objdump
            linkage=static libc=glibc elf='ARM, EABI5' link='static(ally|-pie) linked'
            qemu=("$QEMU_ARM" -cpu max)
            checked="qemu-arm -cpu max (qemu-arm has no Cortex-A53)"
            ;;
        *) fail "variant $name: no linker known for $target" ;;
    esac
    triple_var="$(echo "$target" | tr 'a-z-' 'A-Z_')"
    echo "build-variants: variant $name: $target; cargo env: ${cargo_env:-(none)}; RUSTFLAGS: ${rustflags:-(none)}" >&2

    # 1. No Crypto extension among its target features. ($rustflags is split on purpose.)
    # shellcheck disable=SC2086
    features="$(RUSTC_BOOTSTRAP=1 rustc --print cfg --target "$target" $rustflags 2>/dev/null |
        sed -n 's/^target_feature="\(.*\)"$/\1/p' | tr '\n' ' ')"
    for forbidden in aes sha2 sha3 sm4 crypto; do
        case " $features " in
            *" $forbidden "*) fail "variant $name: its target features hold '$forbidden', which the Zero 2 W's Cortex-A53 lacks: $features" ;;
        esac
    done

    # 2. Built, marked, stripped.
    # shellcheck disable=SC2086
    env -u RUSTFLAGS $cargo_env RUSTFLAGS="$rustflags" CARGO_TARGET_DIR="$OUT/cargo-$name" \
        "CARGO_TARGET_${triple_var}_LINKER=$linker" \
        cargo build --locked --release -p cyclops-solve --target "$target" ||
        fail "variant $name: cargo build failed"
    built="$OUT/cargo-$name/$target/release/cyclops-solve"
    readelf -p .comment "$built" | grep -F "rustc version ${RUSTC_VERSION#rustc }" >/dev/null ||
        fail "variant $name: its .comment does not name $RUSTC_VERSION"
    binary="$OUT/variants/$name/cyclops-solve"
    install -D -m 0755 "$built" "$binary"
    "$strip" --remove-section=.comment --remove-section=.note "$binary"

    # 3. Its ELF.
    description="$(file -b "$binary")"
    grep -qF "$elf" <<<"$description" || fail "variant $name: not an $elf executable: $description"
    grep -qE "$link" <<<"$description" || fail "variant $name: not $linkage ($link): $description"

    # 4. No Crypto instruction in its code.
    # The unstripped binary is read: it is the same code, and it keeps ARM's mapping symbols
    # ($a, $d), without which objdump decodes the literal pools of 32-bit ARM code as
    # instructions (trial run 1762: sha1c, sha256h and vmull.p64 "found" in the stripped D).
    # Each one is shown with the function it sits in, when there are any.
    crypto="$("$objdump" -d --no-show-raw-insn "$built" |
        awk -v re="$CRYPTO" '/^[0-9a-f]+ <.*>:$/ { fn = $2 } $0 ~ re { print fn ": " $0 }')"
    if [ -n "$crypto" ]; then
        echo "$crypto" | sed -n 1,20p >&2
        fail "variant $name: $(echo "$crypto" | wc -l) instructions of the Crypto extension, which the Zero 2 W's A53 lacks"
    fi

    size="$(stat -c %s "$binary")"
    sha256="$(sha256sum "$binary" | cut -d' ' -f1)"
    printf 'variant=%s target=%s linkage=%s libc=%s linker="%s" cargo_env="%s" rustflags="%s" binary=%s/cyclops-solve size=%s sha256=%s checked="%s, every frame right" about="%s"\n' \
        "$name" "$target" "$linkage" "$libc" "$linker_name" "$cargo_env" "$rustflags" "$name" \
        "$size" "$sha256" "$checked" "$about" >>"$manifest.part"
    cp "$manifest.part" "$manifest"

    # 5. Right under qemu, on every frame.
    echo "build-variants: variant $name under ${qemu[*]##*/}" >&2
    if ! "$CYCLOPS_BENCH_HOST" verify --variants "$manifest" --frames "$CYCLOPS_BENCH_DATA/frames.txt" \
        --variant "$name" --wrapper "${qemu[*]}" >"$OUT/variants/verify-$name.txt" 2>&1; then
        cat "$OUT/variants/verify-$name.txt" >&2
        fail "variant $name is WRONG under qemu: it does not go into the image"
    fi
    echo "build-variants: variant $name: $size bytes, sha256 $sha256, right on every frame" >&2
    count=$((count + 1))
done <"$CONF"
[ "$count" -gt 0 ] || fail "no variant in $CONF"
mv "$manifest.part" "$manifest"
echo "build-variants: $count variants built and checked" >&2
