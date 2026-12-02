#!/usr/bin/env bash
# The tests of ci-scope.sh, anywhere with bash, git and node, offline: a fake origin (a bare
# repository served by file://), a checkout of it as actions/checkout leaves one (one commit deep),
# and a fake forge API (node) that answers the runs of each commit. Each case says what it expects;
# the first that differs fails the script. Run: `bash .gitea/scripts/ci-scope-test.sh`.
set -euo pipefail

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/ci-scope.sh"
work="$(mktemp -d)"
server_pid=
cleanup() {
    [ -z "$server_pid" ] || kill "$server_pid" 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT

failures=0
check() { # WHAT EXPECTED GOT
    if [ "$2" = "$3" ]; then
        echo "ok   $1"
    else
        echo "FAIL $1: expected $2, got $3"
        failures=$((failures + 1))
    fi
}

export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
git_() { git -c init.defaultBranch=main -c commit.gpgsign=false "$@"; }

# --- classify -------------------------------------------------------------------------------------
for path in .gitea/workflows/ci.yml .gitea/scripts/ci-scope.sh .gitea/README.md .github/workflows/zurp-site.yml .github/README.md \
    .lcars.json CLAUDE.md 4_Firmware/CLAUDE.md CLAUDE.local.md .claude .claude/settings.json .claude/notes.md \
    4_Firmware/.claude/x.md 4_Firmware/fake-mount/README.md 7_Docs/contrat-fiche.md \
    4_Firmware/image/README.md 4_Firmware/vendor/README.md 4_Firmware/vendor/libcamera/README.md \
    4_Firmware/vendor/libcamera-sys/README.md \
    4_Firmware/fake-mount/upstream/TeenAstroMainUnit/Commands.md \
    4_Firmware/fake-mount/upstream/TeenAstroMainUnit/README.md \
    4_Firmware/shc_cyclops_teenastro/upstream/libraries/ephemeris-master/README.md \
    5_App/ost/upstream-patches/01-isolated-fixes/README.md 5_App/ost/upstream-patches/index.txt \
    4_Firmware/solve/src/lib.rs 4_Firmware/corpus/corpus.txt 9_Assets/zurp.yml LICENSE README; do
    check "classify $path" "code $path" "$(bash "$SCRIPT" classify "$path")"
done
for path in README.md 4_Firmware/solve/README.md 7_Docs/contrat-teenastro.md 7_Docs/README.md \
    4_Firmware/mutants/CARTE.md 5_App/ost/README.md 5_App/ost/issue-264/DEFECTS.md \
    4_Firmware/stardb/DATA-LICENCES.md 9_Assets/README.md; do
    check "classify $path" "doc $path" "$(bash "$SCRIPT" classify "$path")"
done

# --- the diff (pull_request, workflow_dispatch) ---------------------------------------------------
origin="$work/origin.git"
git_ init -q --bare "$origin"
git -C "$origin" config uploadpack.allowFilter true
git -C "$origin" config uploadpack.allowAnySHA1InWant true
dev="$work/dev"
git_ init -q "$dev"
mkdir -p "$dev/src" "$dev/doc" "$dev/4_Firmware/fake-mount" "$dev/.gitea/scripts"
echo code >"$dev/src/a.rs"
echo doc >"$dev/doc/a.md"
echo readme >"$dev/README.md"
echo sieve >"$dev/4_Firmware/fake-mount/README.md"
git -C "$dev" add -A
git_ -C "$dev" commit -q -m root
git -C "$dev" remote add origin "$origin"
git -C "$dev" push -q origin HEAD:refs/heads/main

branch() { # NAME: a branch from main's tip, then the commands that follow, committed
    local name="$1"
    shift
    git -C "$dev" checkout -q -B "$name" main
    (cd "$dev" && eval "$*")
    git -C "$dev" add -A
    git_ -C "$dev" commit -q --allow-empty -m "$name"
    git -C "$dev" push -q -f origin "HEAD:refs/heads/$name"
    git -C "$dev" rev-parse HEAD
}
# main moves on after the branches fork: a code commit the branches do not have.
git -C "$dev" checkout -q main
docs_only="$(branch docs-only 'echo more >>README.md; echo more >>doc/a.md')"
docs_then_code="$(branch docs-then-code 'echo more >>README.md')"
git -C "$dev" checkout -q docs-then-code
echo more >>"$dev/src/a.rs"
git_ -C "$dev" commit -q -am code
docs_then_code="$(git -C "$dev" rev-parse HEAD)"
git -C "$dev" push -q -f origin HEAD:refs/heads/docs-then-code
code_only="$(branch code-only 'echo more >>src/a.rs')"
ci_only="$(branch ci-only 'echo x >.gitea/scripts/x.sh')"
reader="$(branch reader 'echo more >>4_Firmware/fake-mount/README.md')"
renamed="$(branch renamed 'git mv src/a.rs src/a.md')"
deleted="$(branch deleted 'git rm -q src/a.rs')"
git -C "$dev" checkout -q main
echo later >>"$dev/src/a.rs"
git_ -C "$dev" commit -q -am "main moves on"
git -C "$dev" push -q origin HEAD:refs/heads/main
main="$(git -C "$dev" rev-parse HEAD)"
# A branch from the main that moved on, whose own commit is documentation: the base is the merge
# base, so main's code commit is not in its diff.
docs_after="$(branch docs-after 'echo after >>doc/a.md')"

scope() { # MODE EVENT SHA BASE: what the script writes to GITHUB_OUTPUT, MODE `run` for no argument
    local out="$work/output" checkout="$work/checkout" mode="$1"
    shift
    [ "$mode" != run ] || mode=
    rm -rf "$checkout" "$out"
    git_ clone -q --depth 1 --no-local "file://$origin" "$checkout" 2>/dev/null
    git -C "$checkout" config --local http.https://forge.invalid/.extraheader "AUTHORIZATION: basic x"
    mkdir -p "$checkout/.gitea/scripts"
    cp "$SCRIPT" "$checkout/.gitea/scripts/ci-scope.sh"
    : >"$out"
    GITHUB_OUTPUT="$out" CI_SCOPE_EVENT="$1" CI_SCOPE_SHA="$2" CI_SCOPE_BASE="$3" \
        CI_SCOPE_REPO=o/r CI_SCOPE_TOKEN=tok CI_SCOPE_API="${API:-http://127.0.0.1:9}" \
        bash "$checkout/.gitea/scripts/ci-scope.sh" $mode 2>>"$work/log"
    # The checkout is left as it was made: one commit deep, no promisor remote.
    [ "$(git -C "$checkout" rev-parse --is-shallow-repository)" = true ] &&
        [ -z "$(git -C "$checkout" config --get remote.origin.promisor || true)" ] || echo "checkout-changed"
    tr '\n' ' ' <"$out" | sed 's/ $//'
}
decide() { # EVENT SHA BASE: the run= the script writes, with no argument
    scope run "$@" | sed 's/^run=//'
}

for event in pull_request workflow_dispatch; do
    check "$event: documentation only" false "$(decide $event "$docs_only" main)"
    check "$event: documentation, then code" true "$(decide $event "$docs_then_code" main)"
    check "$event: code only" true "$(decide $event "$code_only" main)"
    check "$event: .gitea/ touched" true "$(decide $event "$ci_only" main)"
    check "$event: a .md a suite reads" true "$(decide $event "$reader" main)"
    check "$event: code renamed to .md" true "$(decide $event "$renamed" main)"
    check "$event: code deleted" true "$(decide $event "$deleted" main)"
    check "$event: empty diff (main itself)" true "$(decide $event "$main" main)"
    check "$event: documentation on a main that moved on" false "$(decide $event "$docs_after" main)"
    check "$event: base given as a commit" false "$(decide $event "$docs_only" "$(git -C "$dev" rev-parse "$docs_only~1")")"
    check "$event: a commit the origin does not have" true "$(decide $event 0123456789abcdef0123456789abcdef01234567 main)"
done
check "push: plays" true "$(decide push "$docs_only" main)"
check "classification is not used under schedule (no API): plays" true "$(decide schedule "$docs_only" main)"

# The two questions apart, as the jobs of the template's form ask them (`doc-only`, the step
# `Portée du diff`; `already-green`, the step `Déjà vert sur ce commit`): each writes its output only
# when it skips, and nothing under an event that is not its own.
for event in pull_request workflow_dispatch; do
    check "doc-only, $event: documentation only" doc_only=true "$(scope doc-only $event "$docs_only" main)"
    check "doc-only, $event: a .md a suite reads" "" "$(scope doc-only $event "$reader" main)"
    check "doc-only, $event: code only" "" "$(scope doc-only $event "$code_only" main)"
    check "doc-only, $event: empty diff (main itself)" "" "$(scope doc-only $event "$main" main)"
    check "doc-only, $event: a commit the origin does not have" "" "$(scope doc-only $event 0123456789abcdef0123456789abcdef01234567 main)"
    check "already-green, $event: not its question" "" "$(scope already-green $event "$docs_only" main)"
done
check "doc-only, schedule: not its question" "" "$(scope doc-only schedule "$docs_only" main)"
check "doc-only, push: plays" "" "$(scope doc-only push "$docs_only" main)"

# --- the runs (schedule) --------------------------------------------------------------------------
# Each commit's runs, as the forge answers them; `other` answers every commit's runs (a forge that
# ignores head_sha), `broken` answers HTTP 500.
cat >"$work/runs.json" <<'JSON'
{
  "green-push":      [{"id": 10, "event": "push", "status": "completed", "conclusion": "success", "path": "ci.yml@refs/heads/main"}],
  "green-schedule":  [{"id": 11, "event": "schedule", "status": "completed", "conclusion": "success", "path": "ci.yml@refs/heads/main"}],
  "red-push":        [{"id": 12, "event": "push", "status": "completed", "conclusion": "failure", "path": "ci.yml@refs/heads/main"}],
  "green-then-red":  [{"id": 21, "event": "schedule", "status": "completed", "conclusion": "failure", "path": "ci.yml@refs/heads/main"},
                      {"id": 20, "event": "push", "status": "completed", "conclusion": "success", "path": "ci.yml@refs/heads/main"}],
  "red-then-green":  [{"id": 31, "event": "schedule", "status": "completed", "conclusion": "success", "path": "ci.yml@refs/heads/main"},
                      {"id": 30, "event": "push", "status": "completed", "conclusion": "failure", "path": "ci.yml@refs/heads/main"}],
  "cancelled":       [{"id": 40, "event": "schedule", "status": "completed", "conclusion": "cancelled", "path": "ci.yml@refs/heads/main"}],
  "dispatch-green":  [{"id": 50, "event": "workflow_dispatch", "status": "completed", "conclusion": "success", "path": "ci.yml@refs/heads/main"}],
  "pr-green":        [{"id": 51, "event": "pull_request", "status": "completed", "conclusion": "success", "path": "ci.yml@refs/pull/3/head"}],
  "probe-green":     [{"id": 52, "event": "push", "status": "completed", "conclusion": "success", "path": "probe-test-relevance.yml@refs/heads/main"}],
  "running":         [{"id": 61, "event": "schedule", "status": "in_progress", "conclusion": "", "path": "ci.yml@refs/heads/main"},
                      {"id": 60, "event": "schedule", "status": "completed", "conclusion": "failure", "path": "ci.yml@refs/heads/main"}],
  "running-on-green":[{"id": 71, "event": "schedule", "status": "in_progress", "conclusion": "", "path": "ci.yml@refs/heads/main"},
                      {"id": 70, "event": "push", "status": "completed", "conclusion": "success", "path": "ci.yml@refs/heads/main"}],
  "none":            []
}
JSON
port_file="$work/port"
node - "$work/runs.json" "$port_file" <<'JS' &
const http = require("http"), fs = require("fs");
const table = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const server = http.createServer((request, response) => {
  const url = new URL(request.url, "http://x");
  const sha = url.searchParams.get("head_sha");
  const page = Number(url.searchParams.get("page") || 1), limit = Number(url.searchParams.get("limit") || 50);
  if (request.headers.authorization !== "token tok" || url.pathname !== "/api/v1/repos/o/r/actions/runs") {
    response.writeHead(404); response.end("{}"); return;
  }
  if (sha === "broken") { response.writeHead(500); response.end("down"); return; }
  let runs;
  if (sha === "other-green" || sha === "other-red") {
    // A forge that ignores head_sha: 120 green runs of other commits, then this commit's own run.
    runs = Array.from({ length: 120 }, (_, i) => ({ id: 1000 + i, head_sha: "x" + i, event: "schedule", status: "completed", conclusion: "success", path: "ci.yml@refs/heads/main" }));
    runs.push({ id: 5, head_sha: sha, event: "push", status: "completed", conclusion: sha === "other-green" ? "success" : "failure", path: "ci.yml@refs/heads/main" });
  } else {
    runs = (table[sha] || []).map((run) => ({ ...run, head_sha: sha }));
  }
  response.writeHead(200, { "Content-Type": "application/json" });
  response.end(JSON.stringify({ total_count: runs.length, workflow_runs: runs.slice((page - 1) * limit, page * limit) }));
});
server.listen(0, "127.0.0.1", () => fs.writeFileSync(process.argv[3], String(server.address().port)));
JS
server_pid=$!
for _ in $(seq 50); do [ -s "$port_file" ] && break; sleep 0.1; done
[ -s "$port_file" ] || { echo "FAIL the fake API did not start"; exit 1; }
API="http://127.0.0.1:$(cat "$port_file")/api/v1/"

check "schedule: green push run" false "$(decide schedule green-push main)"
check "schedule: green schedule run" false "$(decide schedule green-schedule main)"
check "schedule: red push run" true "$(decide schedule red-push main)"
check "schedule: green, then red" true "$(decide schedule green-then-red main)"
check "schedule: red, then green" false "$(decide schedule red-then-green main)"
check "schedule: cancelled" true "$(decide schedule cancelled main)"
check "schedule: a green dispatch vouches for nothing" true "$(decide schedule dispatch-green main)"
check "schedule: a green pull_request vouches for nothing" true "$(decide schedule pr-green main)"
check "schedule: another workflow's green run" true "$(decide schedule probe-green main)"
check "schedule: running, the last completed red" true "$(decide schedule running main)"
check "schedule: running, the last completed green" false "$(decide schedule running-on-green main)"
check "schedule: no run" true "$(decide schedule none main)"
check "schedule: the API fails" true "$(decide schedule broken main)"
check "schedule: the API ignores head_sha, this commit green" false "$(decide schedule other-green main)"
check "schedule: the API ignores head_sha, this commit red" true "$(decide schedule other-red main)"
check "already-green, schedule: green push run" already_green=true "$(scope already-green schedule green-push main)"
check "already-green, schedule: red, then green" already_green=true "$(scope already-green schedule red-then-green main)"
check "already-green, schedule: green, then red" "" "$(scope already-green schedule green-then-red main)"
check "already-green, schedule: a green dispatch vouches for nothing" "" "$(scope already-green schedule dispatch-green main)"
check "already-green, schedule: no run" "" "$(scope already-green schedule none main)"
check "already-green, schedule: the API fails" "" "$(scope already-green schedule broken main)"
check "doc-only, schedule: the runs are not its question" "" "$(scope doc-only schedule green-push main)"
check "last-run: green-then-red" "failure 21 schedule" \
    "$(CI_SCOPE_SHA=green-then-red CI_SCOPE_REPO=o/r CI_SCOPE_TOKEN=tok CI_SCOPE_API="$API" bash "$SCRIPT" last-run 2>/dev/null)"
check "last-run: the API from the server" "success 10 push" \
    "$(CI_SCOPE_SHA=green-push CI_SCOPE_REPO=o/r CI_SCOPE_TOKEN=tok CI_SCOPE_API= CI_SCOPE_SERVER="${API%/api/v1/}" bash "$SCRIPT" last-run 2>/dev/null)"
check "last-run: a wrong token" "" \
    "$(CI_SCOPE_SHA=green-push CI_SCOPE_REPO=o/r CI_SCOPE_TOKEN=bad CI_SCOPE_API="$API" bash "$SCRIPT" last-run 2>/dev/null || true)"

if [ "$failures" -ne 0 ]; then
    echo "ci-scope-test: $failures failures; the script's log:"
    cat "$work/log"
    exit 1
fi
echo "ci-scope-test: all passed"
