#!/usr/bin/env python3
"""The checks of the patches of OST #264 that need neither a build nor OST's toolchain: git and
python3 alone, from the bundle of upstream.txt. Criterion numbers are those of README.md.

    check264.py --bundle FILE [--output FILE]

1. The bundle's and the commit's fingerprints, as upstream.txt pins them.
2. `git am` of the 0001 on the commit: no conflict (criterion 1). The 0002 is checked by check264doc.py.
3. The paths and the hunks the patches touch (criterion 2).
4. The concept table (CONCEPTS.md) against the rewritten dummy: its keys and functions (criterion 4).
5. The rewritten dummy's JSON and code: no duplicated JSON key, no key the code of OST does not read,
   no commented-out line of code, no redeclared `_image` (criterion 7). The readers are named:
   libs/utils/propertyfactory.cpp, libs/utils/elementfactory.cpp (key by type),
   libs/utils/lovfactory.cpp, libs/datastore.cpp (p, globallov).
6. The way of OST's patches (criterion 11): English, a Changelog: trailer, no Lot:/Depends on:, not
   debian/, the version or OST's CI.
7. proof-output.txt against this directory: the patches' fingerprints it names, every line one of
   the checks written in prove264.py, played on the build it says.

Prints each check and exits 0 when they all pass, 1 when one fails. Standard library only.
"""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = []
FAILED = []


def check(ok, what):
    line = f"[static] {'ok' if ok else 'FAILED'} {what}"
    print(line)
    OUT.append(line)
    if not ok:
        FAILED.append(what)


def git(repo, *args, env=None, check_rc=True):
    r = subprocess.run(["git", "-C", repo, *args], capture_output=True, text=True, env=env)
    if check_rc and r.returncode != 0:
        raise SystemExit(f"git {' '.join(args)}: {r.stderr}")
    return r.stdout


def pin(key):
    for line in open(os.path.join(HERE, "upstream.txt")):
        parts = line.split()
        if len(parts) >= 2 and parts[0] == key:
            return parts[1]
    raise SystemExit(f"no {key} in upstream.txt")


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def duplicates(pairs):
    seen = {}
    for k, v in pairs:
        if k in seen:
            DUPES.append(k)
        seen[k] = v
    return seen


DUPES = []


def factory_keys(path, name):
    """The JSON keys a reader of OST looks at: pData["key"] or pData.contains("key")."""
    return set(re.findall(r'%s\["(\w+)"\]' % name, open(path).read())) | set(re.findall(r'%s\.contains\("(\w+)"\)' % name, open(path).read()))


def element_keys_by_type(path):
    """elementfactory.cpp's keys, type by type: each `if (pData["type"].toString() == "x")` block."""
    text = open(path).read()
    keys = {}
    for m in re.finditer(r'if \(pData\["type"\]\.toString\(\) == "(\w+)"\)\s*\{', text):
        depth = 1
        i = m.end()
        while depth and i < len(text):
            depth += (text[i] == "{") - (text[i] == "}")
            i += 1
        block = text[m.end():i]
        keys[m.group(1)] = set(re.findall(r'pData\["(\w+)"\]', block)) | set(re.findall(r'pData\.contains\("(\w+)"\)', block))
        keys[m.group(1)] |= {"type"}
    return keys


CONCEPTS = ["Element types", "permission", "directedit", "autoupdate", "Bool group rules", "LOV scopes", "Grids",
            "Profiles", "Graphs", "Inter-module communication", "INDI specifics", "i18n logs", "Module skeleton",
            "Status and signals", "Device and slave guards", "Action buttons", "Images and previews", "Life cycle",
            "Dynamic properties", "Enable and disable", "Progress", "Icon clicks", "Families"]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bundle", required=True)
    parser.add_argument("--output")
    parser.add_argument("--no-proof-output", action="store_true", help="skip the checks of proof-output.txt (the run writes it)")
    args = parser.parse_args()

    commit = pin("commit")
    check(sha256(args.bundle) == pin("bundle_sha256"), "the bundle's SHA-256 is upstream.txt's")

    with tempfile.TemporaryDirectory() as tmp:
        repo = os.path.join(tmp, "ost")
        os.makedirs(repo)
        git(repo, "init", "-q")
        git(repo, "fetch", "-q", args.bundle, commit)
        archive = subprocess.run(["git", "-C", repo, "archive", "--format=tar", commit], capture_output=True, check=True).stdout
        check(hashlib.sha256(archive).hexdigest() == pin("archive_sha256"), f"the archive of {commit[:8]} has upstream.txt's SHA-256")
        git(repo, "checkout", "-q", "--detach", commit)
        patches = sorted(os.path.join(HERE, f) for f in os.listdir(HERE) if re.match(r"0001-.*\.patch$", f))
        env = dict(os.environ, GIT_AUTHOR_NAME="c", GIT_AUTHOR_EMAIL="c@l", GIT_COMMITTER_NAME="c", GIT_COMMITTER_EMAIL="c@l")
        r = subprocess.run(["git", "-C", repo, "am", "-q", *patches], capture_output=True, text=True, env=env)
        check(r.returncode == 0, f"criterion 1: the {len(patches)} patch(es) apply by git am on {commit[:8]}, no other patch")
        if r.returncode != 0:
            print(r.stderr)
            return finish(args.output)

        # Criterion 2: the paths.
        paths = git(repo, "diff", "--name-only", commit, "HEAD").splitlines()
        allowed = [p for p in paths if p.startswith("src/modules/dummy/") or p == "CMakeLists.txt" or re.match(r"src/translations/.*\.ts$", p)]
        check(paths and sorted(allowed) == sorted(paths), f"criterion 2: every path is dummy/, CMakeLists.txt or src/translations/: {sorted(set(paths) - set(allowed)) or 'none other'}")

        # Criterion 2: the CMake hunks only touch the ostdummy target (its add_library to its target_compile_definitions).
        cmake_base = git(repo, "show", f"{commit}:CMakeLists.txt").splitlines()
        start = next(i for i, l in enumerate(cmake_base) if l.startswith("add_library(ostdummy"))
        end = next(i for i in range(start, len(cmake_base)) if cmake_base[i].startswith("target_compile_definitions(ostdummy"))
        check(cmake_base[end].startswith("target_compile_definitions(ostdummy"), f"the ostdummy block is lines {start + 1}-{end + 1} of the base CMakeLists.txt")
        hunks = git(repo, "diff", "-U0", commit, "HEAD", "--", "CMakeLists.txt")
        changed = []
        for m in re.finditer(r"^@@ -(\d+)(?:,(\d+))? \+\d+(?:,\d+)? @@", hunks, re.M):
            first = int(m.group(1))
            count = int(m.group(2) or 1)
            changed += [first] if count == 0 else list(range(first, first + count))
        check(all(start + 1 <= n <= end + 1 for n in changed) and changed, f"criterion 2: CMakeLists.txt's hunks only touch the ostdummy target ({changed})")

        # Criterion 2: the translations.
        dummy_cpp = open(os.path.join(repo, "src/modules/dummy/dummy.cpp")).read()
        dummy_json_text = open(os.path.join(repo, "src/modules/dummy/dummy.json")).read()
        ts_ok = True
        for p in paths:
            if not p.startswith("src/translations/"):
                continue
            diff = git(repo, "diff", "-U0", commit, "HEAD", "--", p)
            sources = re.findall(r"^[-+]\s*<source>(.*?)</source>", diff, re.M)
            bad = [s for s in sources if s not in dummy_cpp and s not in dummy_json_text]
            if bad or not sources:
                ts_ok = False
                print(f"[static] {p}: sources not in dummy: {bad}")
        check(ts_ok, "criterion 2: each changed translation entry has a source found in dummy's code or JSON")

        # Criterion 4: the table.
        table = open(os.path.join(HERE, "CONCEPTS.md"), encoding="utf-8").read()
        rows = [line for line in table.splitlines() if line.startswith("| ") and not line.startswith("| Concept") and not line.startswith("|---")]
        data = json.loads(dummy_json_text, object_pairs_hook=lambda pairs: dict(pairs))
        properties = data["p"]
        code = dummy_cpp + open(os.path.join(repo, "src/modules/dummy/dummy.h")).read()
        base_keys = set()  # properties created by the base through giveMeA*/defineMeAs*
        for libfile in ("libs/indimodule.cpp", "libs/basemodule.cpp", "libs/indimodule.json"):
            base_keys |= set(re.findall(r'"(\w+)"', open(os.path.join(repo, libfile)).read()))
        seen_concepts = []
        table_ok = True
        for row in rows:
            cells = [c.strip() for c in row.strip().strip("|").split("|")]
            concept = cells[0]
            keys = re.findall(r"`([\w.]+)`", cells[1])
            funcs = re.findall(r"`([\w:~]+)`", cells[2])
            seen_concepts.append(concept)
            for key in keys:
                prop, _, elt = key.partition(".")
                in_json = prop in properties and (not elt or elt in properties[prop]["e"])
                in_code = prop in code or prop in base_keys
                in_base = (not elt) or elt in code or elt in base_keys
                if not in_json and not (in_code and in_base):
                    table_ok = False
                    print(f"[static] concept {concept}: {key} not found in dummy.json or the code")
            for func in funcs:
                bare = func.split("::", 1)[-1]
                pattern = r"\b" + re.escape(func).replace(r"\:\:", "::") + r"\s*\("
                if not re.search(pattern, code) and not (func == bare and re.search(r"\b" + re.escape(func) + r"\s*\(", code)):
                    table_ok = False
                    print(f"[static] concept {concept}: function {func} not found in dummy.cpp")
        check(sorted(seen_concepts) == sorted(CONCEPTS), f"criterion 4: the table has the {len(CONCEPTS)} concepts: {sorted(set(CONCEPTS) ^ set(seen_concepts)) or 'all'}")
        check(table_ok, "criterion 4: every key and function of the table exists")

        # Criterion 7: duplicated keys, unread keys.
        global DUPES
        DUPES = []
        json.loads(dummy_json_text, object_pairs_hook=duplicates)
        check(not DUPES, f"criterion 7: no duplicated JSON key: {DUPES or 'none'}")

        readers = {name: os.path.join(repo, path) for name, path in (
            ("propertyfactory.cpp", "libs/utils/propertyfactory.cpp"),
            ("elementfactory.cpp", "libs/utils/elementfactory.cpp"),
            ("lovfactory.cpp", "libs/utils/lovfactory.cpp"),
            ("datastore.cpp", "libs/datastore.cpp"))}
        prop_keys = factory_keys(readers["propertyfactory.cpp"], "pData") | {"e"}
        elt_keys = element_keys_by_type(readers["elementfactory.cpp"])
        lov_keys = factory_keys(readers["lovfactory.cpp"], "pData")
        top_keys = set(re.findall(r'data\.contains\("(\w+)"\)', open(readers["datastore.cpp"]).read()))
        unread = []
        for top in data:
            if top not in top_keys:
                unread.append(f"top-level {top}")
        for key, lov in data.get("globallov", {}).items():
            unread += [f"globallov {key}.{k}" for k in lov if k not in lov_keys]
        order_dupes = []
        for pkey, prop in properties.items():
            unread += [f"{pkey}.{k}" for k in prop if k not in prop_keys]
            orders = [e.get("order") for e in prop.get("e", {}).values()]
            if len(orders) != len(set(orders)):
                order_dupes.append(pkey)
            for ekey, elt in prop.get("e", {}).items():
                t = elt.get("type")
                if t not in elt_keys:
                    unread.append(f"{pkey}.{ekey}: type {t}")
                    continue
                unread += [f"{pkey}.{ekey}.{k} ({t})" for k in elt if k not in elt_keys[t]]
        check(not unread, f"criterion 7: no JSON key the readers do not read (propertyfactory.cpp, elementfactory.cpp, lovfactory.cpp, datastore.cpp p/globallov): {unread or 'none'}")
        check(not order_dupes, f"criterion 7: no duplicated element `order` in a property: {order_dupes or 'none'}")

        # Criterion 7: commented-out code and `_image`.
        commented = []
        for name in ("dummy.cpp", "dummy.h"):
            for n, line in enumerate(open(os.path.join(repo, "src/modules/dummy", name)), 1):
                m = re.search(r"//(.*)$", line)
                if not m or "://" in line:
                    continue
                text = m.group(1).strip()
                if re.search(r"[;{}]\s*$", text) or re.match(r"(get|set|if|for|while|return|log|emit|connect)\w*\s*[(]", text):
                    commented.append(f"{name}:{n}: {text}")
        check(not commented, f"criterion 7: no commented-out line of code: {commented or 'none'}")
        h = open(os.path.join(repo, "src/modules/dummy/dummy.h")).read()
        check("Q_INIT_RESOURCE" not in dummy_cpp, "the module has no Q_INIT_RESOURCE (point 3 of section 10)")
        check(not re.search(r"\b_image\b", h) and not re.search(r"\bQPointer<fileio>\s+\w*_image", dummy_cpp), "criterion 7: no `_image` redeclared")

        # Criterion 11: the way of OST.
        log = git(repo, "log", "--format=%B%x00", f"{commit}..HEAD")
        bodies = [b.strip() for b in log.split("\x00") if b.strip()]
        check(bodies and all(re.search(r"^Changelog: \w+", b, re.M) for b in bodies), "criterion 11: a Changelog: trailer on every commit")
        check(not any(re.search(r"^(Lot|Depends on):", b, re.M) for b in bodies), "criterion 11: no Lot: nor Depends on: trailer")
        internal = re.compile(r"\b(cyclops|lcars|fleet|\bpod\b|worker|isolation)\b", re.I)
        words = [w for b in bodies for w in internal.findall(b)]
        code_words = internal.findall(dummy_cpp + dummy_json_text)
        check(not words and not code_words, f"criterion 11 and section 6: English, no internal vocabulary, no workers or isolation in commits or code: {sorted(set(words + code_words)) or 'none'}")
        email_lines = [l for l in git(repo, "log", "--format=%B", f"{commit}..HEAD").splitlines() if re.search(r"[\w.+-]+@[\w-]+\.\w+", l)]
        email_lines += [l for l in (dummy_cpp + dummy_json_text).splitlines() if re.search(r"[\w.+-]+@[\w-]+\.\w+", l)]
        check(not email_lines, f"section 6: no e-mail address in the bodies or the code: {email_lines or 'none'}")
        check(not [p for p in paths if p.startswith("debian/") or p.startswith("CI/") or "version" in p.lower()], "criterion 11: not debian/, nor the version, nor CI/")

    # Criterion 6 and the versioned output.
    output = os.path.join(HERE, "proof-output.txt")
    if args.no_proof_output:
        pass
    elif os.path.exists(output):
        lines = [l.rstrip("\n") for l in open(output, encoding="utf-8")]
        named = {re.sub(r"^# patch (\S+): sha256=(\w+)$", r"\1 \2", l).split()[0]: re.sub(r"^# patch (\S+): sha256=(\w+)$", r"\1 \2", l).split()[1]
                 for l in lines if l.startswith("# patch ")}
        actual = {os.path.basename(p): sha256(p) for p in patches}
        check(named == actual, f"the proof's output names the patches' fingerprints: {named == actual}")
        check(any(l.startswith("# run: ") and l.split()[-1] != "local" for l in lines), "the proof's output carries a run number")
        source = open(os.path.join(HERE, "prove264.py")).read()
        ids = re.findall(r'^\[(rewritten|original)\] (ok|FAILED) (\S+) ::', "\n".join(lines), re.M)
        unknown = sorted({cid for _, _, cid in ids if not re.search(r'"' + re.escape(cid) + r'"', source)})
        check(ids and not unknown, f"every line of the proof's output is a check written in prove264.py: {unknown or 'all'}")
        by_build = {"rewritten": {}, "original": {}}
        for build, status, cid in ids:
            by_build[build][cid] = status
        concept_ids = {cid for cid in by_build["rewritten"] if not cid.startswith("load.")}
        check(concept_ids and concept_ids == {cid for cid in by_build["original"] if not cid.startswith("load.")}, "the same concept checks ran on both builds")
        check(all(by_build["rewritten"].get(cid) == "ok" for cid in by_build["rewritten"]), "every check passes on the rewritten module")
        bites = [cid for cid in concept_ids if by_build["original"].get(cid) == "FAILED"]
        check(len(bites) == len(concept_ids), f"criterion 6: every concept check fails on the original module ({len(bites)} of {len(concept_ids)})")
    else:
        check(False, "proof-output.txt is in the delivery")

    return finish(args.output)


def finish(output):
    if output:
        with open(output, "w") as f:
            f.write("\n".join(OUT) + "\n")
    if FAILED:
        print(f"[static] {len(FAILED)} check(s) FAILED")
        return 1
    print("[static] every static check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
