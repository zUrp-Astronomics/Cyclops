#!/usr/bin/env python3
"""The series of patches for OST: its index, its mechanical proof, its application.

    series.py prove --series DIR --repo REPO --base COMMIT [--work DIR]
    series.py apply --series DIR --repo REPO
    series.py selftest

The index, DIR/index.txt, is the only source of the series' order and of its dependencies
(README.md, "The series of patches"). `prove` checks, and fails on the first that is missing,
naming the case and the patch:

  (d) the index is coherent: a file for each patch, no patch file outside it, no dependency on an
      identifier that is absent, placed after, or in a cycle; and the `Depends on:` lines of a
      patch's message, when it has some, say what the index says;
  (a) the series, stacked in the index's order, applies on the base (`git am`);
  (b) each patch applies alone on the base and the closure of its declared dependencies;
  (c) each patch that declares no dependency applies at each position of the series: before each
      patch of the stack, and after the last (`git apply --check`); the stack there is the series
      without it and without the patches that depend on it;
  (e) the `index a..b` lines of each patch chain on the stack, checked while (a) stacks it: for each
      file it changes, `a` is the blob the file has before it (the base's, or what the patch before
      it that touched the file produced; none for a file it creates) and `b` the blob it has after.
      `git am` applies by context: a patch whose blobs are another stack's still applies, which
      only this case sees.

It proves application only, in a worktree of REPO at COMMIT, and builds nothing. `apply` applies
the series on REPO's checkout, in the index's order, by `git am`. `selftest` plays the proof on
example patches against a small repository built for the purpose (not OST), on a correct series,
which must pass, and on one series per way the proof must fail, which must each fail on the case
expected: one that passes green fails the self-test.

Standard library and git only. Exit status: 0 proved, 1 a case failed, 2 a usage error.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile

INDEX = "index.txt"
LOT_ID = re.compile(r"^L(\d+)$")
PATCH_ID = re.compile(r"^L(\d+)\.(\d+)$")
LOT_DIR = re.compile(r"^(\d\d)-[a-z0-9]+(?:-[a-z0-9]+)*$")
PATCH_NAME = re.compile(r"^(\d\d)-[a-z0-9]+(?:-[a-z0-9]+)*\.patch$")
COMMIT = re.compile(r"^[0-9a-f]{7,40}$")
DEPENDS_ON = re.compile(r"^Depends on:(.*)$")
# Who applies the patches: the committer of the commits `git am` makes; each keeps its author.
IDENTITY = {"name": "ost-bench", "email": "ost-bench@cyclops.invalid"}


class Failure(Exception):
    """A case of the proof that does not hold: its letter, what it is about, and why."""

    def __init__(self, case, subject, text):
        super().__init__(f"({case}) {subject}: {text}")
        self.case = case


def git_env():
    """git without the machine's configuration (no hook, signing or am.threeWay of the user's)."""
    env = dict(os.environ)
    env.update({
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_TERMINAL_PROMPT": "0",
        "GIT_AUTHOR_NAME": IDENTITY["name"],
        "GIT_AUTHOR_EMAIL": IDENTITY["email"],
        "GIT_COMMITTER_NAME": IDENTITY["name"],
        "GIT_COMMITTER_EMAIL": IDENTITY["email"],
        "LC_ALL": "C",
    })
    return env


def git(cwd, *args, check=True, stdin=None):
    result = subprocess.run(["git", "-C", cwd, *args], env=git_env(), input=stdin,
                            capture_output=True, text=True)
    if check and result.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)} in {cwd}: {result.stderr.strip()}")
    return result


def tail(text, lines=12):
    kept = [line for line in text.strip().splitlines() if line.strip()][-lines:]
    return "".join(f"\n      {line}" for line in kept)


# --- The index ---------------------------------------------------------------------------------

class Patch:
    def __init__(self, ident, lot, deps, file, line):
        self.id = ident
        self.lot = lot
        self.deps = deps
        self.file = file
        self.line = line

    def __str__(self):
        return f"{self.id} ({self.file})"


class Index:
    """The parsed index: its lots, its patches in the order of application, its excluded commits."""

    def __init__(self, series_dir):
        self.dir = os.path.abspath(series_dir)
        self.path = os.path.join(self.dir, INDEX)
        self.lots = {}       # lot id -> directory
        self.patches = []    # in the order of application
        self.excluded = []   # (commit, reason, line)
        self.by_id = {}

    def path_of(self, patch):
        return os.path.join(self.dir, patch.file)

    def closure(self, patch):
        """The declared dependencies of `patch` and theirs, in the index's order."""
        seen, todo = set(), list(patch.deps)
        while todo:
            ident = todo.pop()
            if ident not in seen:
                seen.add(ident)
                todo.extend(self.by_id[ident].deps)
        return [p for p in self.patches if p.id in seen]


def parse_index(series_dir):
    """Read the index and check its coherence, the case (d) but for the messages."""
    index = Index(series_dir)
    where = INDEX
    if not os.path.isfile(index.path):
        raise Failure("d", where, f"no index: {index.path} does not exist")

    def bad(number, text):
        raise Failure("d", f"{where} line {number}", text)

    with open(index.path, encoding="utf-8") as stream:
        lines = stream.read().splitlines()
    files = {}
    for number, raw in enumerate(lines, 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        fields = line.split()
        kind = fields[0]
        if kind == "lot":
            if len(fields) != 3:
                bad(number, "a lot is `lot <Ln> <directory>`")
            ident, directory = fields[1], fields[2]
            match, dir_match = LOT_ID.match(ident), LOT_DIR.match(directory)
            if not match:
                bad(number, f"'{ident}' is not a lot identifier (L<n>)")
            if not dir_match:
                bad(number, f"'{directory}' is not a lot directory (<nn>-<english-name>)")
            if int(dir_match.group(1)) != int(match.group(1)):
                bad(number, f"the directory {directory} does not carry the number of {ident}")
            if ident in index.lots:
                bad(number, f"the lot {ident} is declared twice")
            if directory in index.lots.values():
                bad(number, f"the directory {directory} is declared for two lots")
            index.lots[ident] = directory
        elif kind == "patch":
            if len(fields) != 5:
                bad(number, "a patch is `patch <Lx.y> <Lx> <dependencies, or -> <file>`")
            ident, lot, deps_field, file = fields[1:]
            match = PATCH_ID.match(ident)
            if not match:
                bad(number, f"'{ident}' is not a patch identifier (L<x>.<y>)")
            if lot != f"L{int(match.group(1))}":
                bad(number, f"{ident} is said to be of the lot {lot}")
            if lot not in index.lots:
                bad(number, f"{ident}: its lot {lot} is not declared (a `lot` line before it)")
            if ident in index.by_id:
                bad(number, f"the patch {ident} is in the index twice")
            deps = [] if deps_field == "-" else deps_field.split(",")
            for dep in deps:
                if not PATCH_ID.match(dep):
                    bad(number, f"{ident}: '{dep}' is not a patch identifier")
            if len(set(deps)) != len(deps):
                bad(number, f"{ident}: a dependency is declared twice")
            directory, _, name = file.partition("/")
            name_match = PATCH_NAME.match(name)
            if directory != index.lots[lot] or not name_match or "/" in name:
                bad(number, f"{ident}: its file must be {index.lots[lot]}/<nn>-<name>.patch, not {file}")
            if int(name_match.group(1)) != int(match.group(2)):
                bad(number, f"{ident}: its file {name} does not carry its number {int(match.group(2)):02d}")
            if file in files:
                bad(number, f"{ident}: its file {file} is already {files[file]}'s")
            files[file] = ident
            patch = Patch(ident, lot, deps, file, number)
            index.patches.append(patch)
            index.by_id[ident] = patch
        elif kind == "excluded":
            if len(fields) < 3:
                bad(number, "an excluded commit is `excluded <commit> <reason>`")
            if not COMMIT.match(fields[1]):
                bad(number, f"'{fields[1]}' is not a commit id (7 to 40 hexadecimal digits)")
            reason = line.split(None, 2)[2]
            index.excluded.append((fields[1], reason, number))
        else:
            bad(number, f"unknown line '{kind}' (lot, patch, excluded)")

    # Each patch's file exists.
    for patch in index.patches:
        if not os.path.isfile(index.path_of(patch)):
            raise Failure("d", str(patch), f"no file {os.path.join(index.dir, patch.file)}")
    # No patch file, no directory, outside the index.
    lot_dirs = set(index.lots.values())
    for root, dirs, names in os.walk(index.dir):
        rel_root = os.path.relpath(root, index.dir)
        if rel_root == ".":
            for name in sorted(dirs):
                if name not in lot_dirs:
                    raise Failure("d", name + "/", "a directory that is not a lot of the index")
        for name in sorted(names):
            rel = os.path.normpath(os.path.join(rel_root, name))
            if name.endswith(".patch") and rel not in files:
                raise Failure("d", rel, "a patch file outside the index")
    # The dependencies: present, no cycle, placed before.
    for patch in index.patches:
        for dep in patch.deps:
            if dep not in index.by_id:
                raise Failure("d", str(patch), f"depends on {dep}, which is not in the index")
    cycle = find_cycle(index)
    if cycle:
        raise Failure("d", str(index.by_id[cycle[0]]), "a cycle of dependencies: " + " -> ".join(cycle))
    position = {p.id: i for i, p in enumerate(index.patches)}
    for patch in index.patches:
        for dep in patch.deps:
            if position[dep] > position[patch.id]:
                raise Failure("d", str(patch), f"depends on {dep}, placed after it in the index")
    # An excluded commit is never applied: no patch of the series is it.
    for commit, _, number in index.excluded:
        for patch in index.patches:
            source = from_commit(index.path_of(patch))
            if source and source.startswith(commit):
                raise Failure("d", str(patch), f"is the commit {commit}, excluded at {INDEX} line {number}")
    return index


def find_cycle(index):
    state, stack = {}, []

    def visit(ident):
        state[ident] = "open"
        stack.append(ident)
        for dep in index.by_id[ident].deps:
            if state.get(dep) == "open":
                return stack[stack.index(dep):] + [dep]
            if dep not in state:
                found = visit(dep)
                if found:
                    return found
        stack.pop()
        state[ident] = "done"
        return None

    for patch in index.patches:
        if patch.id not in state:
            found = visit(patch.id)
            if found:
                return found
    return None


def from_commit(path):
    """The commit a `git format-patch` file was made from (its first line), or None."""
    with open(path, encoding="utf-8", errors="replace") as stream:
        first = stream.readline().split()
    if len(first) >= 2 and first[0] == "From" and COMMIT.match(first[1]):
        return first[1]
    return None


def check_messages(index):
    """The `Depends on:` lines of each message, when it has some, say what the index says (d)."""
    with tempfile.TemporaryDirectory(prefix="series-msg-") as scratch:
        msg, diff = os.path.join(scratch, "msg"), os.path.join(scratch, "diff")
        for patch in index.patches:
            with open(index.path_of(patch), encoding="utf-8", errors="replace") as stream:
                result = subprocess.run(["git", "mailinfo", msg, diff], stdin=stream, env=git_env(),
                                        capture_output=True, text=True, cwd=scratch)
            if result.returncode != 0:
                raise Failure("d", str(patch), "not a patch git can read: " + result.stderr.strip())
            with open(msg, encoding="utf-8", errors="replace") as stream:
                lines = [DEPENDS_ON.match(line.strip()) for line in stream]
            said = [m.group(1).split() for m in lines if m]
            if not said:
                continue  # no such line: an imported upstream commit keeps its author's message
            declared = set()
            for tokens in said:
                if tokens and tokens[0].lower() == "none" and len(said) == 1:
                    continue
                if not tokens or not PATCH_ID.match(tokens[0]):
                    raise Failure("d", str(patch), "its message's line `Depends on: " + " ".join(tokens)
                                  + "` does not start with an identifier (or is `none` alone)")
                ident = tokens[0]
                declared.add(ident)
                named = tokens[1] if len(tokens) > 1 and tokens[1].endswith(".patch") else None
                if named and ident in index.by_id and named != index.by_id[ident].file:
                    raise Failure("d", str(patch), f"its message's `Depends on: {ident}` names the file "
                                  f"{named}, the index says {index.by_id[ident].file}")
            if declared != set(patch.deps):
                raise Failure("d", str(patch), "its message's `Depends on:` says "
                              + (", ".join(sorted(declared)) or "none") + ", the index says "
                              + (", ".join(patch.deps) or "none"))


# --- The proof ---------------------------------------------------------------------------------

class Tree:
    """A worktree of the repository, put back on the base before each case."""

    def __init__(self, repo, base, path):
        self.repo, self.base, self.path = repo, base, path

    def __enter__(self):
        if os.path.exists(self.path):
            git(self.repo, "worktree", "remove", "--force", self.path, check=False)
            shutil.rmtree(self.path, ignore_errors=True)
        git(self.repo, "worktree", "prune")
        git(self.repo, "worktree", "add", "--quiet", "--detach", self.path, self.base)
        return self

    def __exit__(self, *_):
        git(self.repo, "worktree", "remove", "--force", self.path, check=False)
        git(self.repo, "worktree", "prune", check=False)

    def fresh(self):
        git(self.path, "am", "--abort", check=False)
        git(self.path, "reset", "--quiet", "--hard", self.base)
        git(self.path, "clean", "-qfdx")

    def am(self, path):
        result = git(self.path, "-c", "am.threeWay=false", "am", "--quiet", path, check=False)
        if result.returncode != 0:
            git(self.path, "am", "--abort", check=False)
        return result

    def apply_check(self, path):
        return git(self.path, "apply", "--check", path, check=False)


INDEX_LINE = re.compile(r"^index ([0-9a-f]{7,64})\.\.([0-9a-f]{7,64})(?: [0-7]{6})?$")
DIFF_LINE = re.compile(r"^diff --git a/(.+) b/(.+)$")


def blobs(path):
    """The files a patch changes, as (path before, path after, blob before, blob after), from its
    `diff --git` and `index a..b` lines; a file whose block has no index line (a pure rename, a mode
    change) is left out."""
    found, before, after = [], None, None
    with open(path, encoding="utf-8", errors="replace") as stream:
        for line in stream:
            line = line.rstrip("\n")
            diff = DIFF_LINE.match(line)
            if diff:
                before, after = diff.group(1), diff.group(2)
                continue
            index = INDEX_LINE.match(line)
            if index and before is not None:
                found.append((before, after, index.group(1), index.group(2)))
                before = after = None
    return found


def blob_in(tree, path):
    """The blob of `path` at the tree's HEAD, or None when it has no such file."""
    result = git(tree, "rev-parse", "--verify", "--quiet", f"HEAD:{path}", check=False)
    return result.stdout.strip() or None


def same_blob(declared, actual):
    if set(declared) == {"0"}:
        return actual is None
    return actual is not None and actual.startswith(declared)


def ids(patches):
    return ", ".join(p.id for p in patches) or "none"


def prove(series_dir, repo, base, work):
    say = lambda text: print(f"series: {text}", flush=True)
    index = parse_index(series_dir)
    check_messages(index)
    say(f"(d) the index is coherent: {len(index.patches)} patch(es) in {len(index.lots)} lot(s), "
        f"{len(index.excluded)} commit(s) excluded")
    for commit, reason, _ in index.excluded:
        say(f"    excluded {commit}: {reason}")
    if not index.patches:
        say("the series is empty: (a), (b) and (c) hold trivially")
        return index
    repo = os.path.abspath(repo)
    with Tree(repo, base, os.path.abspath(work)) as tree:
        tree.fresh()
        chained = 0
        for patch in index.patches:
            files = blobs(index.path_of(patch))
            had = [blob_in(tree.path, before) for before, _, _, _ in files]
            result = tree.am(index.path_of(patch))
            if result.returncode != 0:
                raise Failure("a", str(patch), "does not apply on the base and the patches before it "
                              "in the index" + tail(result.stdout + result.stderr))
            for (before, _, declared, _), actual in zip(files, had):
                if not same_blob(declared, actual):
                    raise Failure("e", str(patch), f"its preimage of {before} is {declared}, the stack before it "
                                  f"has {actual[:12] if actual else 'no such file'}")
            for _, after, _, declared in files:
                actual = blob_in(tree.path, after)
                if not same_blob(declared, actual):
                    raise Failure("e", str(patch), f"its postimage of {after} is {declared}, applied it gives "
                                  f"{actual[:12] if actual else 'no such file'}")
            chained += len(files)
        say(f"(a) the series applies stacked: {ids(index.patches)}")
        say(f"(e) the index lines chain on the stack: {chained} file change(s), each from the blob the stack has")
        for patch in index.patches:
            tree.fresh()
            deps = index.closure(patch)
            for dep in deps:
                result = tree.am(index.path_of(dep))
                if result.returncode != 0:
                    raise Failure("b", str(patch), f"its dependency {dep.id} does not apply on the base "
                                  f"and the closure of its dependencies ({ids(deps)})"
                                  + tail(result.stdout + result.stderr))
            result = tree.am(index.path_of(patch))
            if result.returncode != 0:
                raise Failure("b", str(patch), "does not apply alone on the base and the closure of its "
                              f"declared dependencies ({ids(deps)})" + tail(result.stdout + result.stderr))
            say(f"(b) {patch.id} applies alone on the base + {ids(deps)}")
        for patch in index.patches:
            if patch.deps:
                say(f"(c) {patch.id}: declares dependencies, applies where they are (b)")
                continue
            stack = [q for q in index.patches if q is not patch and patch not in index.closure(q)]
            tree.fresh()
            for position in range(len(stack) + 1):
                where = "on the base" if position == 0 else f"after {stack[position - 1].id}"
                result = tree.apply_check(index.path_of(patch))
                if result.returncode != 0:
                    raise Failure("c", str(patch), f"does not apply {where} (the stack: "
                                  f"{ids(stack[:position])})" + tail(result.stdout + result.stderr))
                if position < len(stack):
                    result = tree.am(index.path_of(stack[position]))
                    if result.returncode != 0:
                        raise Failure("c", str(patch), f"the series without {patch.id} and what depends on "
                                      f"it stops at {stack[position]}" + tail(result.stdout + result.stderr))
            say(f"(c) {patch.id} applies at each of its {len(stack) + 1} position(s)")
    return index


def apply(series_dir, repo):
    index = parse_index(series_dir)
    for patch in index.patches:
        print(f"series: git am {patch}", flush=True)
        result = git(repo, "-c", "am.threeWay=false", "am", "--quiet", index.path_of(patch), check=False)
        if result.returncode != 0:
            print(tail(result.stdout + result.stderr, 40), file=sys.stderr)
            git(repo, "am", "--abort", check=False)
            raise Failure("a", str(patch), "does not apply on the base and the patches before it")
    return index


# --- The self-test -----------------------------------------------------------------------------

class Fixture:
    """A small repository (not OST), and example patches made on it by `git format-patch`."""

    def __init__(self, root):
        self.root = root
        self.repo = os.path.join(root, "repo")
        self.pool = os.path.join(root, "pool")
        os.makedirs(self.pool)
        os.makedirs(self.repo)
        git(self.repo, "init", "--quiet")
        self.write([f"line {n:02d} of the notes" for n in range(1, 31)])
        git(self.repo, "add", "notes.txt")
        git(self.repo, "commit", "--quiet", "-m", "base")
        self.base = git(self.repo, "rev-parse", "HEAD").stdout.strip()

    def write(self, lines):
        with open(os.path.join(self.repo, "notes.txt"), "w", encoding="utf-8") as stream:
            stream.write("\n".join(lines) + "\n")

    def patch(self, name, subject, trailers, changes, on=(), context=3):
        """A patch changing lines of notes.txt ({number: text}), made on the base plus `on`."""
        git(self.repo, "reset", "--quiet", "--hard", self.base)
        for other in on:
            git(self.repo, "am", "--quiet", os.path.join(self.pool, other))
        with open(os.path.join(self.repo, "notes.txt"), encoding="utf-8") as stream:
            lines = stream.read().splitlines()
        for number, text in changes.items():
            lines[number - 1] = text
        self.write(lines)
        message = f"{subject}\n\nProblem: an example.\nFix: an example.\n" + "".join(t + "\n" for t in trailers)
        git(self.repo, "commit", "--quiet", "-a", "-m", message)
        out = git(self.repo, "format-patch", "-1", "--stdout", f"-U{context}").stdout
        with open(os.path.join(self.pool, name), "w", encoding="utf-8") as stream:
            stream.write(out)
        return name

    def series(self, case, entries, excluded=(), extra=()):
        """A series directory: entries (id, deps, pool name, file), extra (pool name, file) unindexed."""
        directory = os.path.join(self.root, "series-" + re.sub(r"[^a-z0-9]+", "-", case.lower()))
        os.makedirs(directory)
        lots, lines = {}, []
        for ident, deps, name, file in entries:
            lots[f"L{ident[1:].split('.')[0]}"] = file.split("/")[0]
        for file in (f for _, f in extra):
            number = int(file.split("/")[0][:2])
            lots.setdefault(f"L{number}", file.split("/")[0])
        lines += [f"lot {lot} {d}" for lot, d in sorted(lots.items(), key=lambda kv: kv[1])]
        for ident, deps, name, file in entries:
            lines.append(f"patch {ident} L{ident[1:].split('.')[0]} {','.join(deps) or '-'} {file}")
        lines += [f"excluded {commit} {reason}" for commit, reason in excluded]
        with open(os.path.join(directory, INDEX), "w", encoding="utf-8") as stream:
            stream.write("# a series of the self-test\n" + "\n".join(lines) + "\n")
        for _, _, name, file in entries:
            if name:
                os.makedirs(os.path.join(directory, os.path.dirname(file)), exist_ok=True)
                shutil.copy(os.path.join(self.pool, name), os.path.join(directory, file))
        for name, file in extra:
            os.makedirs(os.path.join(directory, os.path.dirname(file)), exist_ok=True)
            shutil.copy(os.path.join(self.pool, name), os.path.join(directory, file))
        return directory


def selftest():
    me = os.path.abspath(__file__)
    failures = 0
    with tempfile.TemporaryDirectory(prefix="series-selftest-") as root:
        fx = Fixture(root)
        brick = "07-isolated-modules/01-brick.patch"
        # A: no dependency, far from the others. B: a brick. C: changes the line beside B's, so its
        # context is B's text: a real dependency on B, declared. C2: the same diff, nothing declared.
        a = fx.patch("a", "notes: change line 3", ["Lot: L1", "Depends on: none"], {3: "line 03, by A"})
        # Each made on the patches the correct series stacks before it, so that its index lines chain (e).
        b = fx.patch("b", "notes: change line 10", ["Lot: L7"], {10: "line 10, the brick of B"}, on=[a])
        c = fx.patch("c", "notes: use the brick", ["Lot: L2", f"Depends on: L7.1 {brick} (the brick)"],
                     {11: "line 11, using the brick"}, on=[a, b])
        c2 = fx.patch("c2", "notes: use the brick silently", ["Lot: L2"], {11: "line 11, using the brick"}, on=[a, b])
        cw = fx.patch("cw", "notes: use the brick, said wrong",
                      ["Lot: L2", "Depends on: L1.1 01-isolated-fixes/01-first.patch (not the brick)"],
                      {11: "line 11, using the brick"}, on=[a, b])
        # E: made on the base where A changes its context (line 3): it does not apply after A.
        e = fx.patch("e", "notes: change line 4", ["Lot: L1"], {4: "line 04, by E"})
        # D takes Z's line (23) as context, Z does not take D's (20): stacked D then Z applies, each
        # alone applies, D after Z does not.
        d = fx.patch("d", "notes: change line 20", ["Lot: L3"], {20: "line 20, by D"})
        z = fx.patch("z", "notes: change line 23", ["Lot: L4"], {23: "line 23, by Z"}, on=[d], context=1)
        a_commit = from_commit(os.path.join(fx.pool, a))
        # A2: A with the preimage of its index line another blob's: it applies by context all the same.
        with open(os.path.join(fx.pool, a), encoding="utf-8") as stream:
            stale = re.sub(r"^index [0-9a-f]+\.\.", "index 1234567..", stream.read(), count=1, flags=re.M)
        with open(os.path.join(fx.pool, "a2"), "w", encoding="utf-8") as stream:
            stream.write(stale)

        A = ("L1.1", [], a, "01-isolated-fixes/01-first.patch")
        B = ("L7.1", [], b, brick)
        C = ("L2.1", ["L7.1"], c, "02-indi-client/01-use-brick.patch")
        good = [A, B, C]  # L7 before L2: the index's order, not the names'

        # The correct series passes, and `apply` applies it in the index's order.
        directory = fx.series("correct", good, excluded=[("0123abcd", "its matter is already in the base, "
                                                          "in 4567cdef (an example)")])
        run = subprocess.run([sys.executable, "-I", me, "prove", "--series", directory, "--repo", fx.repo,
                              "--base", fx.base, "--work", os.path.join(root, "work")],
                             capture_output=True, text=True)
        if run.returncode != 0:
            failures += 1
            print(f"selftest: FAILED the correct series does not pass:{tail(run.stdout + run.stderr, 20)}")
        else:
            print("selftest: ok   the correct series passes (L1.1, L7.1, L2.1 needing L7.1, one commit excluded)")
        git(fx.repo, "reset", "--quiet", "--hard", fx.base)
        run = subprocess.run([sys.executable, "-I", me, "apply", "--series", directory, "--repo", fx.repo],
                             capture_output=True, text=True)
        subjects = git(fx.repo, "log", "--reverse", "--format=%s", f"{fx.base}..HEAD").stdout.split("\n")[:-1]
        expected = ["notes: change line 3", "notes: change line 10", "notes: use the brick"]
        if run.returncode != 0 or subjects != expected:
            failures += 1
            print(f"selftest: FAILED apply: {subjects}, not {expected}:{tail(run.stdout + run.stderr, 20)}")
        else:
            print("selftest: ok   apply follows the index's order, not the names'")

        cases = [
            # (name, entries, extra unindexed files, excluded, the failure expected)
            ("a patch that does not apply on the stack", [A, ("L1.2", [], e, "01-isolated-fixes/02-near.patch")],
             [], [], "(a) L1.2"),
            ("a dependency not declared", [A, B, ("L2.1", [], c2, "02-indi-client/01-use-brick.patch")],
             [], [], "(b) L2.1"),
            ("a patch that does not apply at a position",
             [("L3.1", [], d, "03-shared-devices/01-wide.patch"), ("L4.1", [], z, "04-systemd/01-narrow.patch")],
             [], [], "(c) L3.1"),
            ("a dependency on an absent identifier", [A, B, ("L2.1", ["L9.9"], c2, "02-indi-client/01-use-brick.patch")],
             [], [], "depends on L9.9, which is not in the index"),
            ("a patch file outside the index", good, [(e, "01-isolated-fixes/02-stray.patch")], [],
             "01-isolated-fixes/02-stray.patch: a patch file outside the index"),
            ("a Depends on line contrary to the index", [A, B, ("L2.1", ["L7.1"], cw, "02-indi-client/01-use-brick.patch")],
             [], [], "its message's `Depends on:` says L1.1, the index says L7.1"),
            ("a dependency placed after", [A, C, B], [], [], "depends on L7.1, placed after it"),
            ("a cycle", [("L7.1", ["L2.1"], b, brick), C], [], [], "a cycle of dependencies"),
            ("a patch without its file", [A, ("L1.2", [], None, "01-isolated-fixes/02-missing.patch")], [], [],
             "no file"),
            ("an excluded commit applied", good, [], [(a_commit[:12], "an example")], "is the commit"),
            ("index lines that do not chain", [("L1.1", [], "a2", "01-isolated-fixes/01-first.patch"), B, C], [], [],
             "(e) L1.1"),
        ]
        for name, entries, extra, excluded, expect in cases:
            directory = fx.series(name, entries, excluded=excluded, extra=extra)
            run = subprocess.run([sys.executable, "-I", me, "prove", "--series", directory, "--repo", fx.repo,
                                  "--base", fx.base, "--work", os.path.join(root, "work")],
                                 capture_output=True, text=True)
            said = [line for line in (run.stdout + run.stderr).splitlines() if "FAILED" in line]
            if run.returncode == 1 and said and expect in said[0]:
                print(f"selftest: ok   {name}: {said[0].removeprefix('series: ')}")
            else:
                failures += 1
                verdict = "passed green" if run.returncode == 0 else f"exited {run.returncode}"
                print(f"selftest: FAILED {name}: the proof {verdict}, expected a failure with '{expect}':"
                      + tail(run.stdout + run.stderr, 20))
    if failures:
        print(f"selftest: FAILED, {failures} case(s)")
        return 1
    print(f"selftest: ok, the correct series, apply, and {len(cases)} cases where the proof fails as it must")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("prove", help="prove the series against a repository at its base")
    p.add_argument("--series", required=True, help="the series' directory (its index.txt)")
    p.add_argument("--repo", required=True, help="a git repository holding the base commit")
    p.add_argument("--base", required=True, help="the base commit")
    p.add_argument("--work", help="the worktree to use (removed after)")
    p = sub.add_parser("apply", help="apply the series on a repository's checkout, in the index's order")
    p.add_argument("--series", required=True)
    p.add_argument("--repo", required=True)
    sub.add_parser("selftest", help="the proof against example patches, where it must pass and fail")
    args = parser.parse_args()
    try:
        if args.command == "selftest":
            return selftest()
        if args.command == "prove":
            with tempfile.TemporaryDirectory(prefix="series-proof-") as scratch:
                prove(args.series, args.repo, args.base, args.work or os.path.join(scratch, "tree"))
            print("series: proved", flush=True)
        else:
            index = apply(args.series, args.repo)
            print(f"series: {len(index.patches)} patch(es) applied", flush=True)
        return 0
    except Failure as failure:
        print(f"series: FAILED {failure}", flush=True)
        return 1


if __name__ == "__main__":
    sys.exit(main())
