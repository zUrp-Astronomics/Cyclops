#!/usr/bin/env bash
# Builds OST's documentation site with the 0001 and 0002 applied, with the theme vendored in the
# repository, in its five languages, and records what the build gave for dev-module. Needs git, curl
# and tar; run from the repository's root, on the forge's runner (it reads the workshop's copy of
# OST) or anywhere with OST_BENCH_BUNDLE set:
#   bash 5_App/ost/issue-264/hugo264.sh
# Hugo is taken from its release, at the version OST's own documentation job uses (CI/doc.yml),
# checked by SHA-256. Writes OST264_OUTPUT (default: check264doc-hugo.txt in the work directory)
# and prints it.

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
VERSION=0.122.0
ARCHIVE="hugo_extended_${VERSION}_linux-amd64.tar.gz"
HUGO_SHA256=6c9ba859a170af8bbfb8197f33499d0bd07bf7076436d1ac9775f9f49d434e10
WORK="${OST264_WORK:-/tmp/ost-264-doc}"
OUTPUT="${OST264_OUTPUT:-$WORK/check264doc-hugo.txt}"
GIT="$WORK/git"
LANGS=(fr en de es it)

rm -rf "$WORK/hugo" "$WORK/git" "$WORK/public"
mkdir -p "$WORK/hugo"
curl -fsSL -o "$WORK/hugo/$ARCHIVE" "https://github.com/gohugoio/hugo/releases/download/v${VERSION}/${ARCHIVE}"
echo "$HUGO_SHA256  $WORK/hugo/$ARCHIVE" | sha256sum -c - >&2
tar -xzf "$WORK/hugo/$ARCHIVE" -C "$WORK/hugo" hugo
HUGO="$WORK/hugo/hugo"

OST_UPSTREAM="$HERE/upstream.txt" bash "$HERE/../source.sh" "$GIT" "$WORK"
git -C "$GIT" -c user.name=ost-264 -c user.email=ost-264@localhost am -q "$HERE"/0001-*.patch "$HERE"/0002-*.patch

cd "$GIT/documentation"
"$HUGO" --gc --minify --destination "$WORK/public" 2>"$WORK/hugo.log" >"$WORK/hugo.stats" || { cat "$WORK/hugo.log" "$WORK/hugo.stats" >&2; exit 1; }
if grep -q 'REF_NOT_FOUND\|ERROR' "$WORK/hugo.log"; then
    cat "$WORK/hugo.log" >&2
    exit 1
fi

patch2="$(ls "$HERE"/0002-*.patch)"
{
    echo "# patch $(basename "$patch2"): sha256=$(sha256sum "$patch2" | cut -d' ' -f1)"
    echo "# run: ${GITHUB_RUN_ID:-local}"
    echo "# hugo: $("$HUGO" version)"
    for lang in "${LANGS[@]}"; do
        if [ "$lang" = en ]; then dir="$WORK/public/dev/dev-module"; else dir="$WORK/public/$lang/dev/dev-module"; fi
        pages="$(find "$dir" -name index.html | sed "s#$WORK/public/##" | LC_ALL=C sort)"
        echo "# dev-module pages $lang: $(printf '%s\n' "$pages" | grep -c .)"
        printf '%s\n' "$pages"
    done
} >"$OUTPUT"
cat "$OUTPUT"
