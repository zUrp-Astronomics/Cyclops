#!/usr/bin/env bash
# The proof of the lot L15 in a real headless browser, as a trial plays it (never a job of ci.yml):
# OST built by bench.sh, the modules of the measures and the front as the package installs it included;
# nginx, the browser and Playwright installed; M9 on the built tree; then front_proof.py (its head says what
# it proves). In OST's own CI image, like the bench (it installs system packages: never on a workstation),
# from the repository's root:
#   docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/tests/front_proof.sh
# with OST_BENCH_IMAGE the `container:` of the job `ost-bench` in .gitea/workflows/ci.yml.
set -euo pipefail

TESTS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BENCH_DIR="$(dirname "$TESTS")"
WORK="${OST_BENCH_WORK:-/tmp/ost-bench}"
PLAYWRIGHT_VERSION=1.64.1

OST_BENCH_ONLY=measures bash "$BENCH_DIR/bench.sh" build

echo "== nginx, Playwright $PLAYWRIGHT_VERSION and its browser" >&2
apt-get install -y -qq --no-install-recommends -o Acquire::Retries=5 nginx openssl python3-venv >/dev/null
python3 -m venv "$WORK/front-venv"
"$WORK/front-venv/bin/pip" install -q "playwright==$PLAYWRIGHT_VERSION"
"$WORK/front-venv/bin/playwright" install --with-deps chromium-headless-shell

echo "== front/package.json's prepare-www, what the APK is made from" >&2
(
    cd "$WORK/ostserver/front"
    # shellcheck disable=SC2016
    sh -c "$(python3 -I -c 'import json; print(json.load(open("package.json"))["scripts"]["prepare-www"])')"
    for file in js/app.js js/chart-libs.js js/platform.js js/sky-screen.js js/templates/index.js gitdata.json; do
        [ -f "www/$file" ] || { echo "ost-bench: prepare-www left no www/$file" >&2; exit 1; }
    done
    rm -rf www
)

# The commit before the lot: the series without any of L15's patches.
PRE_L15="$(git -C "$WORK/ostserver" log --format=%H --grep='^Lot: L15$' | tail -n 1)~1"

echo "== the browser" >&2
status=0
"$WORK/front-venv/bin/python" "$TESTS/front_proof.py" all --build "$WORK/build" --src "$WORK/ostserver" \
    --series "$BENCH_DIR/upstream-patches" --bench "$BENCH_DIR" --work "$WORK/front" --pre-l15 "$PRE_L15" || status=$?

echo "== M9 on the built tree, as the bench gives it" >&2
python3 -I "$BENCH_DIR/ost_bench.py" --build "$WORK/build" --work "$WORK/runs-m9" --bench "$BENCH_DIR" --only measures:m9 | grep '^.*M9' || true
exit "$status"
