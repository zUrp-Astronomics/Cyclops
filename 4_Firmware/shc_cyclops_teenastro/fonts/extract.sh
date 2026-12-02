#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/fonts/extract.sh, the hand controller's fonts out of U8g2's u8g2_fonts.c
# AUTHOR: engineer
# DATE: 2026-10-16
# STATUS: active
#
#   extract.sh <u8g2_fonts.c> <fonts.txt>      writes the extracted file on stdout
#
# For each font of fonts.txt, in the order of u8g2_fonts.c: its comment block (Fontname, Copyright,
# Glyphs, BBX Build Mode) and its definition, `const uint8_t <name>[N] U8G2_FONT_SECTION(...) =`
# through the line that ends with `;`, byte for byte. A header names the source. Fails if a font of
# the list is not found. Deterministic: 4_Firmware/ci/shc-upstream.sh runs it on upstream's blob
# and compares with the committed u8g2_fonts_shc.c.

set -euo pipefail
[ $# -eq 2 ] || { echo "usage: extract.sh <u8g2_fonts.c> <fonts.txt>" >&2; exit 2; }
src=$1
list=$2
export LC_ALL=C

printf '/*\n  u8g2_fonts_shc.c -- the fonts of the TeenAstro hand controller, extracted byte for byte from\n'
printf '  U8g2'"'"'s src/clib/u8g2_fonts.c (TeenAstro efe66bd, libraries/U8g2, U8g2_Arduino 2.35.7) by\n'
printf '  4_Firmware/shc_cyclops_teenastro/fonts/extract.sh, from fonts.txt. Generated: do not edit.\n'
printf '  Each font keeps its own copyright and licence (see the README beside ../upstream).\n*/\n'
printf '#include "u8g2.h"\n'

awk -v listfile="$list" '
BEGIN {
    while ((getline line < listfile) > 0) {
        if (line ~ /^#/ || line ~ /^[ \t]*$/) continue
        want[line] = 1; n++
    }
}
/^\/\*/ { comment = $0 "\n"; incomment = 1; if ($0 ~ /\*\//) incomment = 0; next }
incomment { comment = comment $0 "\n"; if ($0 ~ /\*\//) incomment = 0; next }
/^const uint8_t u8g2_font_/ {
    name = $3; sub(/\[.*/, "", name)
    if (name in want) { printf "%s%s\n", comment, $0; copying = 1; found[name] = 1; if ($0 ~ /;[ \t\r]*$/) copying = 0; comment = ""; next }
    comment = ""; next
}
copying { print; if ($0 ~ /;[ \t\r]*$/) copying = 0; next }
{ comment = "" }
END {
    for (f in want) if (!(f in found)) { print "extract.sh: font not found: " f > "/dev/stderr"; bad = 1 }
    if (bad) exit 1
}' "$src"
