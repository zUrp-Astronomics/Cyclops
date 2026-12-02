#!/usr/bin/env bash
# One round of the newcomer test: a fresh agent (claude -p) in a jail that sees OST's tree and
# nothing else, given only the statement PROMPT. Called from the machine that runs the agent, with
# the OST tree already prepared; run-tour never touches this repository.
#   run-tour.sh TOURDIR PROMPTFILE [--resume SESSION --message FILE]
# TOURDIR holds ost/ (the tree the agent works in), home/ (its home); trace-*.jsonl is written there.

set -euo pipefail
TOUR="$(cd "$1" && pwd)"; PROMPT="$2"; shift 2
RESUME=(); TAG=initial
if [ "${1:-}" = "--resume" ]; then RESUME=(--resume "$2"); MESSAGE="$4"; TAG="$5"; PROMPT="$MESSAGE"; fi
BIN="$(readlink -f "$(command -v claude)")"
CRED="${CLAUDE_CREDENTIALS:-$HOME/.claude/.credentials.json}"
mkdir -p "$TOUR/home/.claude"; : >"$TOUR/home/.claude/.credentials.json"

exec bwrap --unshare-pid --die-with-parent \
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --symlink usr/sbin /sbin \
  --ro-bind /etc/ssl /etc/ssl --ro-bind /etc/ca-certificates /etc/ca-certificates \
  --ro-bind-try /etc/resolv.conf /etc/resolv.conf --ro-bind /etc/passwd /etc/passwd --ro-bind /etc/group /etc/group \
  --ro-bind-try /etc/hosts /etc/hosts --proc /proc --dev /dev --tmpfs /tmp --tmpfs /home --tmpfs /opt \
  --dir /home/dev --bind "$TOUR/home" /home/dev --bind "$CRED" /home/dev/.claude/.credentials.json \
  --bind "$TOUR/ost" /home/dev/ost --chdir /home/dev/ost --ro-bind "$BIN" /opt/claude/claude --ro-bind "$PROMPT" /opt/prompt.txt \
  --clearenv --setenv HOME /home/dev --setenv PATH /usr/bin:/bin --setenv LANG C.UTF-8 \
  --setenv HTTPS_PROXY "$HTTPS_PROXY" --setenv HTTP_PROXY "$HTTP_PROXY" --setenv https_proxy "$HTTPS_PROXY" --setenv http_proxy "$HTTP_PROXY" \
  --setenv CLAUDE_CODE_DISABLE_AUTO_MEMORY 1 --setenv DISABLE_AUTOUPDATER 1 \
  /bin/bash -c 'exec /opt/claude/claude -p "$(cat /opt/prompt.txt)" "$@" </dev/null' -- \
  --model opus --dangerously-skip-permissions --strict-mcp-config --output-format stream-json --verbose \
  --disallowedTools Agent Task WebFetch WebSearch "${RESUME[@]}" >"$TOUR/trace-$TAG.jsonl" 2>"$TOUR/stderr-$TAG.txt"
