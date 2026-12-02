#!/usr/bin/env bash
# The proof of the lot L14 in a real headless browser, as a trial plays it (never a job of ci.yml): OST built by
# bench.sh, the front as the package installs it; nginx, the browser and Playwright installed as for L15's proof;
# then L14's criteria (sky_proof.py), then L15's own (front_proof.py) with L14 in place, its crit 13: none broken
# by this lot. In OST's own CI image, like the bench, from the repository's root:
#   docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/tests/sky_proof.sh
set -euo pipefail

TESTS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BENCH_DIR="$(dirname "$TESTS")"
WORK="${OST_BENCH_WORK:-/tmp/ost-bench}"
PLAYWRIGHT_VERSION=1.64.1

OST_BENCH_ONLY=measures bash "$BENCH_DIR/bench.sh" build

apt-get install -y -qq --no-install-recommends -o Acquire::Retries=5 nginx openssl python3-venv libfaketime >/dev/null
python3 -m venv "$WORK/front-venv"
"$WORK/front-venv/bin/pip" install -q "playwright==$PLAYWRIGHT_VERSION"
"$WORK/front-venv/bin/playwright" install --with-deps chromium-headless-shell

# The commit before the lot L15 (L14 comes after it in the index).
PRE_L15="$(git -C "$WORK/ostserver" log --format=%H --grep='^Lot: L15$' | tail -n 1)~1"

echo "== the patches' diffs (proof-patches.sha256)" >&2
for patch in "$BENCH_DIR"/upstream-patches/14-sky-without-navigator/*.patch; do
    echo "$(sed -n '/^diff --git/,$p' "$patch" | sha256sum | cut -d' ' -f1)  $(basename "$patch")" >&2
done

status=0
"$WORK/front-venv/bin/python" "$TESTS/sky_proof.py" all --build "$WORK/build" --src "$WORK/ostserver" \
    --series "$BENCH_DIR/upstream-patches" --bench "$BENCH_DIR" --work "$WORK/sky" --pre-l15 "$PRE_L15" ${SKY_ONLY:+--only "$SKY_ONLY"} || status=$?
[ -z "${SKY_ONLY:-}" ] || exit "$status"
echo "== L15's own proof, with the lot L14 in place" >&2
"$WORK/front-venv/bin/python" "$TESTS/front_proof.py" all --build "$WORK/build" --src "$WORK/ostserver" \
    --series "$BENCH_DIR/upstream-patches" --bench "$BENCH_DIR" --work "$WORK/front" --pre-l15 "$PRE_L15" || status=$?
exit "$status"
