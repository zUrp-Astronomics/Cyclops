#!/usr/bin/env bash
# The system packages a CI job's script needs, there or installed: played by real-corpus.sh, shc.sh
# and 5_App/ost/bench.sh, before anything else.
#
#   bash 4_Firmware/ci/system-packages.sh PACKAGE[=VERSION]...
#   bash 4_Firmware/ci/system-packages.sh --declared FILE
#
# (`--declared`: the `paquet` lines of FILE, an apt set's `paquets-ci`.) A package is there when the
# image's dpkg has it installed, or when the apt set the job's chain posed has it: the entry of
# scripts/ci/recettes/apt.sh whose directories the step `Outils — apt` put on the PATH or in
# LD_LIBRARY_PATH (its `.paquets` lists each package it posed, name, version, architecture). A
# pinned version must be the one there.
#
# In a CI job (GITHUB_ACTIONS=true), a package that is not there fails the job with the code 75
# (« prerequisite unavailable », as rust-env.sh), named: the job's image and chains pose its tools
# (.gitea/workflows/ci.yml), and its script never installs them itself, so that nothing is
# downloaded again on a warm run. Elsewhere — a fresh container, as root, the
# replays the scripts' heads give — the packages that are not there are installed by apt-get, as
# the scripts did before the chains (an apt index first, then the packages, recommendations left
# out).

set -euo pipefail

say() {
    echo "system-packages: $*" >&2
}

packages=()
if [ "${1:-}" = --declared ]; then
    [ "$#" -eq 2 ] && [ -f "$2" ] || { say "usage: system-packages.sh --declared FILE"; exit 2; }
    while read -r word package _; do
        [ "$word" = paquet ] && packages+=("$package")
    done < <(sed 's/#.*//' "$2")
else
    packages=("$@")
fi
[ "${#packages[@]}" -gt 0 ] || { say "usage: system-packages.sh PACKAGE[=VERSION]... | --declared FILE"; exit 2; }

# The apt entries the job's chains posed: the directories of PATH and LD_LIBRARY_PATH that lie in
# one (an entry holds `.paquets`, `.env` and `.contenu` at its root, one to three levels up).
entries=()
IFS=: read -r -a dirs <<<"${PATH:-}:${LD_LIBRARY_PATH:-}"
for dir in "${dirs[@]}"; do
    [ -n "$dir" ] || continue
    up="$dir"
    for _ in 1 2 3; do
        up="$(dirname "$up")"
        if [ -f "$up/.paquets" ] && [ -f "$up/.env" ] && [ -f "$up/.contenu" ]; then
            case " ${entries[*]} " in *" $up "*) ;; *) entries+=("$up") ;; esac
            break
        fi
    done
done

# The version of $1 that is there, and where, or nothing.
version_there() {
    local entry v
    for entry in "${entries[@]}"; do
        v="$(awk -v p="$1" '$1 == p { print $2; exit }' "$entry/.paquets")"
        [ -z "$v" ] || { echo "$v (the apt set $entry)"; return 0; }
    done
    v="$(dpkg-query -W -f '${db:Status-Abbrev} ${Version}' "$1" 2>/dev/null || true)"
    case "$v" in
        "ii  "*) echo "${v#ii  } (the image)" ;;
    esac
}

missing=()
for package in "${packages[@]}"; do
    name="${package%%=*}"
    there="$(version_there "$name")"
    if [ -z "$there" ]; then
        missing+=("$package")
    elif [ "$package" != "$name" ] && [ "${there%% *}" != "${package#*=}" ]; then
        say "$name is $there, not the pinned ${package#*=}"
        missing+=("$package")
    else
        say "$name $there"
    fi
done
[ "${#missing[@]}" -gt 0 ] || exit 0

if [ "${GITHUB_ACTIONS:-}" = true ]; then
    say "prerequisite unavailable: in a CI job, the job's image and chains pose these packages, and they did not: ${missing[*]}"
    say "(the job's image, the step Outils — apt of .gitea/workflows/ci.yml, or the job's step Amorce, the template's amorce): nothing is installed here"
    exit 75
fi
[ "$(id -u)" = 0 ] || { say "not there, and not root to install them: ${missing[*]}"; exit 1; }
say "installing by apt-get: ${missing[*]}"
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq -o Acquire::By-Hash=force
apt-get install -y -qq --no-install-recommends -o Acquire::Retries=5 "${missing[@]}" >/dev/null
