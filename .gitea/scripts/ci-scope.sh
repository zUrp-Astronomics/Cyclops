#!/usr/bin/env bash
# Whether a job of `ci.yml` plays its suite. Two skips, each its own question, each a step of the job
# after `actions/checkout`:
#
#   ci-scope.sh doc-only        under pull_request and workflow_dispatch, writes `doc_only=true` to
#                               $GITHUB_OUTPUT when the diff from the merge base with CI_SCOPE_BASE to
#                               the commit is not empty and touches documentation only (`is_code`
#                               below says what is not); the step `Portée du diff` (id `scope`).
#   ci-scope.sh already-green   under schedule, writes `already_green=true` when the commit's last
#                               completed run of `ci.yml` under `schedule` or `push` is green; after a
#                               red one, or none, nothing; the step `Déjà vert sur ce commit` (id
#                               `green`).
#   ci-scope.sh                 both questions at once, `run=false` when either skips, else
#                               `run=true`. No job of ci.yml asks it any more (`pi-camera`, its last
#                               caller, took the two steps at #650); its tests ask the questions
#                               through it, so it stays.
#
# Under any other event, neither skips: the suite plays. A job whose suite does not play still
# concludes green: `main`'s protection requires every `CI / *` status.
#
# A skip never passes off as green a code that has not played. Only the runs of `schedule` and `push`
# vouch for a commit: a `push` run played every suite (that trigger is gone, its runs remain), and a
# `schedule` run played them or skipped them on an earlier green run of the same commit. A run of
# `pull_request` or `workflow_dispatch` may have been green by the documentation rule: it vouches
# for nothing. An empty diff (a dispatch on `main` itself) is not documentation: the suite plays.
# Whatever cannot be decided — the API refused, a fetch failed, no merge base — plays the suite.
#
# What it needs: bash, git and node, which every job's image has when the script runs (actions/checkout
# needs both). Not curl nor python3: `debian:trixie` does not have them.
#
# Inputs, in the environment (`ci.yml` passes them from the job's context):
#   CI_SCOPE_EVENT  the event (github.event_name)
#   CI_SCOPE_SHA    the commit tested (github.sha)
#   CI_SCOPE_BASE   the branch, or commit, the diff starts from: github.base_ref, else `main`
#   CI_SCOPE_REPO   owner/name (github.repository)
#   CI_SCOPE_API    the forge's API (github.api_url); empty: CI_SCOPE_SERVER/api/v1
#   CI_SCOPE_SERVER the forge (github.server_url)
#   CI_SCOPE_TOKEN  the job's token (github.token), read only by the run lookup
#   CI_SCOPE_WORKFLOW  the workflow whose runs vouch, `ci.yml` unless set
#
# Also: `ci-scope.sh classify PATH...` prints `code PATH` or `doc PATH` per path, and
# `ci-scope.sh last-run` prints the last vouching run of CI_SCOPE_SHA (`success <id> <event>`,
# `<conclusion> <id> <event>`, or `none`). Their tests: `bash .gitea/scripts/ci-scope-test.sh`.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# A path is code unless it is documentation: a `.md` file that no suite and no job reads. A file read
# by a suite is code whatever its extension, since changing it changes what the suite judges. The
# `.md` files read by a suite or a job, each kept code below:
#   4_Firmware/fake-mount/README.md      its sieve block, compared by fake-mount/tests/sieve.rs (test)
#   7_Docs/contrat-fiche.md              its § 12 example, read by fiche/src/lib.rs and
#                                        fiche/tests/common/mod.rs (test)
#   4_Firmware/vendor/**                 the crates plus their patches, their READMEs among them,
#                                        checked by ci/vendor-check.sh (test)
#   4_Firmware/fake-mount/upstream/**    TeenAstro's copy, two `.md` among it, checked by
#                                        ci/fake-mount-upstream.sh (test)
#   4_Firmware/shc_cyclops_teenastro/upstream/**  the hand controller's copy, one `.md` among it,
#                                        checked by ci/shc-upstream.sh (shc)
#   5_App/ost/upstream-patches/**        the series and its lots' READMEs: series.py walks the lots for
#                                        their `.patch` only, kept code all the same (ost-bench)
#   4_Firmware/image/README.md           grepped by ci/image-ostlite.sh (the image `ostlite`, not ci.yml)
# A new reader of a `.md` file adds its path here, in the same change.
is_code() {
    case "$1" in
        .gitea/* | .github/* | .lcars.json | CLAUDE*.md | */CLAUDE*.md | .claude | .claude/* | */.claude | */.claude/*)
            return 0 ;;
        4_Firmware/fake-mount/README.md | 7_Docs/contrat-fiche.md | 4_Firmware/image/README.md)
            return 0 ;;
        4_Firmware/vendor/* | 4_Firmware/fake-mount/upstream/* | 4_Firmware/shc_cyclops_teenastro/upstream/* | 5_App/ost/upstream-patches/*)
            return 0 ;;
        *.md)
            return 1 ;;
        *)
            return 0 ;;
    esac
}

say() {
    echo "ci-scope: $*" >&2
}

need() {
    local name
    for name in "$@"; do
        [ -n "${!name:-}" ] || { say "$name is not set"; exit 2; }
    done
}

# The last completed run of CI_SCOPE_WORKFLOW on CI_SCOPE_SHA under `schedule` or `push`, from the
# forge's API (node: every job's image has it, `actions/checkout` needs it).
last_run() {
    need CI_SCOPE_SHA CI_SCOPE_REPO CI_SCOPE_TOKEN
    local api="${CI_SCOPE_API:-}"
    if [ -z "$api" ]; then
        need CI_SCOPE_SERVER
        api="${CI_SCOPE_SERVER%/}/api/v1"
    fi
    CI_SCOPE_API="$api" CI_SCOPE_WORKFLOW="${CI_SCOPE_WORKFLOW:-ci.yml}" node - <<'JS'
const { URL } = require("url");
const env = process.env;
const api = env.CI_SCOPE_API.replace(/\/+$/, "");
const sha = env.CI_SCOPE_SHA, workflow = env.CI_SCOPE_WORKFLOW;
const LIMIT = 50, PAGES = 20;

function get(address) {
  return new Promise((resolve, reject) => {
    const url = new URL(address);
    const client = require(url.protocol === "https:" ? "https" : "http");
    const request = client.get(url, {
      headers: { Authorization: "token " + env.CI_SCOPE_TOKEN, Accept: "application/json" },
      timeout: 60000,
    }, (response) => {
      let body = "";
      response.setEncoding("utf8");
      response.on("data", (chunk) => (body += chunk));
      response.on("end", () => {
        if (response.statusCode !== 200) {
          reject(new Error(`HTTP ${response.statusCode} on ${url.pathname}${url.search}: ${body.slice(0, 300)}`));
          return;
        }
        try { resolve(JSON.parse(body)); } catch (e) { reject(new Error(`not JSON on ${url.pathname}: ${e.message}`)); }
      });
    });
    request.on("timeout", () => request.destroy(new Error("no answer in 60 s")));
    request.on("error", reject);
  });
}

(async () => {
  const vouching = [];
  let others = 0;
  for (let page = 1; page <= PAGES; page++) {
    const answer = await get(`${api}/repos/${env.CI_SCOPE_REPO}/actions/runs` +
      `?head_sha=${encodeURIComponent(sha)}&limit=${LIMIT}&page=${page}`);
    const runs = answer.workflow_runs;
    if (!Array.isArray(runs)) throw new Error("no workflow_runs in the answer");
    for (const run of runs) {
      if (run.head_sha !== sha) { others++; continue; }
      if (String(run.path || "").split("@")[0] !== workflow) continue;
      if (run.event !== "schedule" && run.event !== "push") continue;
      if (run.status !== "completed") continue;
      vouching.push(run);
    }
    if (runs.length < LIMIT) break;
  }
  if (others) console.error(`ci-scope: the API answered ${others} runs of other commits (its head_sha filter ignored?)`);
  if (!vouching.length) { console.log("none"); return; }
  vouching.sort((a, b) => b.id - a.id);
  const last = vouching[0];
  console.log(`${last.conclusion} ${last.id} ${last.event}`);
})().catch((e) => { console.error("ci-scope: " + e.message); process.exit(3); });
JS
}

# The paths the diff from the merge base of CI_SCOPE_BASE and CI_SCOPE_SHA touches, NUL-separated,
# read in a copy of the checkout's origin: the checkout itself is left as `actions/checkout` made it
# (one commit deep; a partial clone would make every later fetch of the job's scripts partial too).
# The copy fetches the COMMITS of both sides, without trees nor files (`--filter=tree:0`): the merge
# base is exact, computed on the whole history. The diff then reads the trees of its two ends, which
# git fetches on demand, without any file's content. A forge that ignores the filter sends the whole
# history (the verdict stays right); one that refuses leaves no merge base, and the suite plays.
# `--no-recurse-submodules`: without it a fetch looks for submodule commits in the history it got,
# and reloads the trees `tree:0` left out one by one (the template's `ci.yml`, at its head).
diff_paths() {
    need CI_SCOPE_SHA CI_SCOPE_BASE
    local repo origin copy base
    repo="$(git -C "$SCRIPT_DIR" rev-parse --show-toplevel)"
    origin="$(git -C "$repo" remote get-url origin)"
    copy="$(mktemp -d)"
    # shellcheck disable=SC2064 # the path is known now
    trap "rm -rf '$copy'" RETURN
    git init -q --bare "$copy"
    # The checkout's credentials (actions/checkout keeps the job's token in its http.*.extraheader).
    while read -r key value; do
        git -C "$copy" config --add "$key" "$value"
    done < <(git -C "$repo" config --local --get-regexp '^http\..*\.extraheader$' || true)
    git -C "$copy" remote add origin "$origin"
    git -C "$copy" config remote.origin.promisor true
    git -C "$copy" config remote.origin.partialclonefilter tree:0
    timeout 600 git -C "$copy" fetch -q --no-tags --no-recurse-submodules --filter=tree:0 origin \
        "+$CI_SCOPE_BASE:refs/scope/base" "+$CI_SCOPE_SHA:refs/scope/head" >&2 ||
        { say "cannot fetch $CI_SCOPE_BASE and $CI_SCOPE_SHA from $origin"; return 1; }
    base="$(git -C "$copy" merge-base refs/scope/base refs/scope/head)" ||
        { say "no merge base between $CI_SCOPE_BASE and $CI_SCOPE_SHA"; return 1; }
    say "the diff from $base (merge base with $CI_SCOPE_BASE) to $CI_SCOPE_SHA"
    timeout 600 git -C "$copy" diff --name-only --no-renames -z "$base" refs/scope/head
}

# Under schedule: 1 when the commit is already green (the suite does not play), else 0.
decide_runs() {
    local verdict
    if ! verdict="$(last_run)"; then
        say "the runs of $CI_SCOPE_SHA cannot be read: the suite plays"
        return 0
    fi
    case "$verdict" in
        success\ *)
            say "$CI_SCOPE_SHA is already green (run ${verdict#success }): the suite does not play"
            return 1 ;;
        none)
            say "$CI_SCOPE_SHA has no completed run under schedule or push: the suite plays" ;;
        *)
            say "$CI_SCOPE_SHA's last run is not green ($verdict): the suite plays again" ;;
    esac
    return 0
}

# Under pull_request and workflow_dispatch: 1 when the diff is documentation only, else 0.
decide_diff() {
    local list path code=() docs=0
    if ! list="$(diff_paths | tr '\0' '\n')"; then
        say "the diff cannot be read: the suite plays"
        return 0
    fi
    if [ -z "$list" ]; then
        say "the diff is empty: the suite plays"
        return 0
    fi
    while IFS= read -r path; do
        if is_code "$path"; then code+=("$path"); else docs=$((docs + 1)); fi
    done <<<"$list"
    if [ "${#code[@]}" -eq 0 ]; then
        say "the diff touches documentation only ($docs files): the suite does not play"
        return 1
    fi
    say "the diff touches ${#code[@]} files of code (and $docs of documentation), the first: ${code[*]:0:5}: the suite plays"
    return 0
}

# `doc-only`, `already-green` or `both`: 1 when that question skips the suite, else 0.
decide() {
    need CI_SCOPE_EVENT
    case "$1:$CI_SCOPE_EVENT" in
        already-green:schedule | both:schedule)
            decide_runs ;;
        doc-only:pull_request | doc-only:workflow_dispatch | both:pull_request | both:workflow_dispatch)
            decide_diff ;;
        doc-only:schedule)
            say "event schedule: no diff to read (the step Déjà vert answers): the suite plays"
            return 0 ;;
        already-green:pull_request | already-green:workflow_dispatch)
            say "event $CI_SCOPE_EVENT: only the daily run of main asks whether its commit is green: the suite plays"
            return 0 ;;
        *)
            say "event $CI_SCOPE_EVENT: the suite plays"
            return 0 ;;
    esac
}

case "${1:-}" in
    classify)
        shift
        for path in "$@"; do
            if is_code "$path"; then echo "code $path"; else echo "doc $path"; fi
        done ;;
    last-run)
        last_run ;;
    doc-only)
        need GITHUB_OUTPUT
        if ! decide doc-only; then
            echo "doc_only=true" >>"$GITHUB_OUTPUT"
            say "doc_only=true"
        fi ;;
    already-green)
        need GITHUB_OUTPUT
        if ! decide already-green; then
            echo "already_green=true" >>"$GITHUB_OUTPUT"
            say "already_green=true"
        fi ;;
    "")
        need GITHUB_OUTPUT
        if decide both; then run=true; else run=false; fi
        echo "run=$run" >>"$GITHUB_OUTPUT"
        say "run=$run" ;;
    *)
        echo "usage: ci-scope.sh [doc-only | already-green | classify PATH... | last-run]" >&2
        exit 2 ;;
esac
