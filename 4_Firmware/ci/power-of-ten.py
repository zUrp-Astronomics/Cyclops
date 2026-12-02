#!/usr/bin/env python3
"""Measures Cyclops's production code against the Power of Ten and the JPL rules it keeps.

Writes `4_Firmware/power-of-ten/measures.md`: per crate, and for the hand controller's own C++
(`shc_cyclops_teenastro/src/`, `shim/`; never `upstream/`), one number per rule, measured by a tool;
for the crates of the survival path, every deviation's `file:line`. The map that reads those
numbers, classes the deviations and proposes the lints is `power-of-ten/CARTE.md`: this script
rewrites its summary table, between its markers, and nothing else of it.

It is not a gate: it exits 0 whatever it measures, and fails only when a tool fails to run.
Run it by `ci/power-of-ten.sh`, which installs the pinned toolchain first.

The tools, and what each one measures:
- clippy (the pinned toolchain's), on `--lib --bins` of every member, so without `cfg(test)`, with
  the lints of LINT_RULE and the groups pedantic and nursery forced to warn (`--force-warn`: an
  `allow` in the source does not hide them), and `too-many-lines-threshold = 60` in a clippy.toml
  of its own (CLIPPY_CONF_DIR), the workspace having none;
- the call graph of the LLVM IR rustc emits for the same targets (`--emit=llvm-ir`, opt-level 0, no
  inlining): its cycles are the recursions, direct or mutual, of statically dispatched calls; each
  function is placed by its debug information (DISubprogram, file and line);
- a lexer of Rust (this file): it keeps the production view of each file a production target
  compiles (the module tree from the target's root, the `#[cfg(test)]` and `#[test]` items removed)
  and counts in it what no lint counts: loops, growth calls, assertions, statics, macros, `dyn`,
  `unsafe`, the means of inter-process communication;
- for the C++: g++ itself, on each own translation unit, with the Makefile's flags (read from
  make) and more warnings, `-fcallgraph-info` (its call graph), `-D_FORTIFY_SOURCE=2` (glibc's
  warn_unused_result), `-fanalyzer` (GCC's static analyser); `nm` on the objects (the mutable data:
  .data and .bss); a lexer of C++ (this file) for the function lengths, the loops, the assertions,
  the macros.
"""

import collections
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

FIRMWARE = Path(__file__).resolve().parent.parent
REPO = FIRMWARE.parent
OUT_DIR = FIRMWARE / "power-of-ten"
MEASURES = OUT_DIR / "measures.md"
CARTE = OUT_DIR / "CARTE.md"
TARGET = FIRMWARE / "target" / "power-of-ten"
SHC = FIRMWARE / "shc_cyclops_teenastro"

# --- What is production ------------------------------------------------------------------------

# Production: the targets of these crates, lib and bins, as `cargo build --lib --bins` compiles
# them with the default features (so not capture's binary, which requires the feature `camera`).
PRODUCTION_CRATES = [
    "actuator", "capture", "centroid", "collector", "distortion", "estim", "exposure", "fiche",
    "fusion", "law", "liaison", "lx200", "messages", "pec", "record", "register", "solve",
    "stats", "supervisor",
]
# Tools: bench and proof tools, host tools, the fake mount; counted apart, a number per crate.
TOOL_CRATES = ["bench", "camview-bench", "corpus", "fake-mount", "skysim", "stardb"]
# Tool binaries inside production crates: the spy (run by hand) and the supervisor's test child.
TOOL_BINS = {"cyclops-lx200-spy", "cyclops-supervisor-test-child"}
# The survival path: every deviation located, file and line.
SURVIVAL = ["liaison", "supervisor", "collector", "messages", "record"]

# --- The lints, and the rule each one measures ----------------------------------------------------

LINT_RULE = {
    # Rule 2: every loop has a bound (what a lint sees of it).
    "clippy::infinite_loop": "2",
    "clippy::maybe_infinite_iter": "2",
    # Rule 4: a function of 60 lines at most (clippy counts the lines of code of the body).
    "clippy::too_many_lines": "4",
    # Rule 7: every return checked, nothing that panics in production code.
    "clippy::unwrap_used": "7",
    "clippy::expect_used": "7",
    "clippy::panic": "7",
    "clippy::unreachable": "7",
    "clippy::todo": "7",
    "clippy::unimplemented": "7",
    "clippy::indexing_slicing": "7",
    "clippy::string_slice": "7",
    "clippy::arithmetic_side_effects": "7",
    "clippy::unwrap_in_result": "7",
    "clippy::panic_in_result_fn": "7",
    "clippy::get_unwrap": "7",
    "clippy::let_underscore_must_use": "7",
    "clippy::print_stdout": "7",
    "clippy::print_stderr": "7",
    "clippy::unused_result_ok": "7",
    "unused_results": "7",
}
RULE7_PANICS = [
    "clippy::unwrap_used", "clippy::expect_used", "clippy::panic", "clippy::unreachable",
    "clippy::todo", "clippy::unimplemented", "clippy::get_unwrap",
]
RULE7_PANICS_ARITH = ["clippy::indexing_slicing", "clippy::string_slice", "clippy::arithmetic_side_effects"]
RULE7_DISCARDS = ["unused_results", "clippy::let_underscore_must_use", "clippy::unused_result_ok"]
RULE7_IN_RESULT = ["clippy::unwrap_in_result", "clippy::panic_in_result_fn"]
# print!/eprint! and their ln forms panic when the stream fails (a closed stdout, a full pipe).
RULE7_PRINT = ["clippy::print_stdout", "clippy::print_stderr"]
# Methods of std that panic on an argument out of their domain, and that no lint flags: found by the
# lexer, each to be read (a slice's copy_from_slice with lengths that differ, split_at past the
# end, a range drain out of bounds, a Duration from a negative or infinite float, a RefCell
# borrowed twice, a chunk or a step of 0, a thread the system refuses).
PANICKING_METHODS = {"copy_from_slice", "clone_from_slice", "split_at", "split_at_mut", "split_off", "swap_remove",
                     "drain", "from_secs_f64", "from_secs_f32", "mul_f64", "mul_f32", "div_f64", "div_f32",
                     "borrow_mut", "chunks", "chunks_exact", "windows", "step_by"}
GROUPS = ["clippy::pedantic", "clippy::nursery"]
CLIPPY_TOML = "too-many-lines-threshold = 60\n"
# The allowances clippy has for tests (`#[test]`, `cfg(test)`, the integration tests): a third run
# counts what rule 7 would still find in the tests with them, for the lints' proposal.
CLIPPY_TEST_ALLOWANCES = (
    "allow-unwrap-in-tests = true\nallow-expect-in-tests = true\nallow-panic-in-tests = true\n"
    "allow-indexing-slicing-in-tests = true\nallow-print-in-tests = true\n"
)

# The growth calls of rule 3, the IPC idents of the JPL row.
GROWTH = {"push", "push_back", "push_front", "push_str", "insert", "extend", "extend_from_slice",
          "append", "resize", "entry", "or_insert", "or_insert_with", "or_default", "reserve"}
SOCKETS = {"UnixStream", "UnixListener", "UnixDatagram", "TcpStream", "TcpListener", "UdpSocket"}
SHARED_MEMORY = {"mmap", "shm_open", "memfd_create", "MAP_SHARED", "MmapMut", "Mmap"}
INTERIOR = re.compile(r"\b(Atomic\w*|Mutex|RwLock|Cell|RefCell|UnsafeCell|OnceLock|OnceCell|LazyLock|Lazy)\b")
ASSERTS = {"assert", "assert_eq", "assert_ne", "debug_assert", "debug_assert_eq", "debug_assert_ne"}


def run(cmd, cwd=FIRMWARE, env=None, check=True):
    full_env = dict(os.environ)
    if env:
        full_env.update(env)
    proc = subprocess.run(cmd, cwd=cwd, env=full_env, capture_output=True, text=True)
    if check and proc.returncode != 0:
        sys.stderr.write(proc.stderr[-6000:])
        raise SystemExit(f"power-of-ten: `{' '.join(map(str, cmd))}` failed ({proc.returncode})")
    return proc


def rel(path):
    """A path relative to 4_Firmware/, as the tables write it."""
    p = Path(path)
    if not p.is_absolute():
        p = FIRMWARE / p
    try:
        return str(p.resolve().relative_to(FIRMWARE))
    except ValueError:
        return str(path)


# --- A lexer of Rust --------------------------------------------------------------------------------

RAW_STR = re.compile(r'(?:b|c)?r(#*)"')
IDENT = re.compile(r"(?:r#)?[A-Za-z_][A-Za-z0-9_]*")
NUMBER = re.compile(r"[0-9][0-9A-Za-z_]*(?:\.(?![.A-Za-z_])[0-9_]*(?:[eE][+-]?[0-9_]+)?)?(?:[A-Za-z_][0-9A-Za-z_]*)?")


def lex_rust(text):
    """Tokens (kind, text, line): comments dropped, literals kept whole."""
    toks = []
    i, n, line = 0, len(text), 1
    while i < n:
        c = text[i]
        if c == "\n":
            line += 1
            i += 1
            continue
        if c.isspace():
            i += 1
            continue
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
            continue
        if text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    line += text[j] == "\n"
                    j += 1
            i = j
            continue
        m = RAW_STR.match(text, i)
        if m and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            end = '"' + m.group(1)
            j = text.find(end, m.end())
            j = n if j < 0 else j + len(end)
            toks.append(("lit", "<str>", line))
            line += text.count("\n", i, j)
            i = j
            continue
        if c == '"' or (c in "bc" and text[i + 1:i + 2] == '"' and not (i and (text[i - 1].isalnum() or text[i - 1] == "_"))):
            j = i + (1 if c == '"' else 2)
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            toks.append(("lit", "<str>", line))
            line += text.count("\n", i, j + 1)
            i = j + 1
            continue
        if c == "'" or (c == "b" and text[i + 1:i + 2] == "'" and not (i and (text[i - 1].isalnum() or text[i - 1] == "_"))):
            k = i + 1 if c == "'" else i + 2
            if k < n and text[k] == "\\":
                j = k + 2
                while j < n and text[j] != "'":
                    j += 1
                toks.append(("lit", "<char>", line))
                i = j + 1
                continue
            if k + 1 < n and text[k + 1] == "'":
                toks.append(("lit", "<char>", line))
                i = k + 2
                continue
            m = IDENT.match(text, k)
            if m:
                toks.append(("lifetime", "'" + m.group(0), line))
                i = m.end()
                continue
            toks.append(("punct", "'", line))
            i += 1
            continue
        if c.isdigit():
            m = NUMBER.match(text, i)
            toks.append(("lit", m.group(0), line))
            i = m.end()
            continue
        m = IDENT.match(text, i)
        if m:
            toks.append(("ident", m.group(0), line))
            i = m.end()
            continue
        if text.startswith("::", i):
            toks.append(("punct", "::", line))
            i += 2
            continue
        toks.append(("punct", c, line))
        i += 1
    return toks


OPEN, CLOSE = "([{", ")]}"


def match_close(toks, i):
    """Index of the token closing the bracket opened at i."""
    depth = 0
    for j in range(i, len(toks)):
        t = toks[j][1] if toks[j][0] == "punct" else None
        if t and t in OPEN:
            depth += 1
        elif t and t in CLOSE:
            depth -= 1
            if depth == 0:
                return j
    return len(toks) - 1


def item_end(toks, k):
    """Index just past the item starting at k (a `;` at depth 0, or its body's closing brace)."""
    depth = 0
    saw_eq = False
    j = k
    while j < len(toks):
        kind, t, _ = toks[j]
        if kind == "punct":
            if t == "=" and depth == 0:
                saw_eq = True
            if t == ";" and depth == 0:
                return j + 1
            if t in OPEN:
                if t == "{" and depth == 0 and not saw_eq:
                    return match_close(toks, j) + 1
                depth += 1
            elif t in CLOSE:
                depth -= 1
        j += 1
    return j


def is_test_attr(attr):
    texts = [t for _, t, _ in attr]
    return texts == ["test"] or texts[:4] == ["cfg", "(", "test", ")"] and len(texts) == 4


def production_view(toks):
    """The tokens without the items under #[cfg(test)] or #[test]; None if the file is test-only."""
    out = []
    i = 0
    while i < len(toks):
        kind, t, _ = toks[i]
        if kind == "punct" and t == "#":
            inner = i + 1 < len(toks) and toks[i + 1][1] == "!"
            b = i + 2 if inner else i + 1
            if b < len(toks) and toks[b][1] == "[":
                e = match_close(toks, b)
                if is_test_attr(toks[b + 1:e]):
                    if inner:
                        return None
                    k = e + 1
                    while k + 1 < len(toks) and toks[k][1] == "#" and toks[k + 1][1] == "[":
                        k = match_close(toks, k + 1) + 1
                    i = item_end(toks, k)
                    continue
        out.append(toks[i])
        i += 1
    return out


# --- The module tree of each target -----------------------------------------------------------------

def module_files(root):
    """The files a target compiles, from its root, following `mod name;` outside cfg(test)."""
    files = {}
    pending = [(Path(root), True)]
    while pending:
        path, owns_dir = pending.pop()
        if path in files or not path.exists():
            continue
        view = production_view(lex_rust(path.read_text(encoding="utf-8")))
        if view is None:
            continue
        files[path] = view
        base = path.parent if owns_dir else path.parent / path.stem
        stack = []  # inline modules: (name, depth of their brace)
        depth = 0
        for idx, (kind, t, _) in enumerate(view):
            if kind == "punct" and t == "{":
                depth += 1
            elif kind == "punct" and t == "}":
                depth -= 1
                while stack and stack[-1][1] > depth:
                    stack.pop()
            if kind == "ident" and t == "mod" and idx + 2 < len(view) and view[idx + 1][0] == "ident":
                name = view[idx + 1][1]
                nxt = view[idx + 2][1]
                sub = base.joinpath(*[s for s, _ in stack])
                if nxt == ";":
                    a, b = sub / f"{name}.rs", sub / name / "mod.rs"
                    if a.exists():
                        pending.append((a, False))
                    elif b.exists():
                        pending.append((b, True))
                elif nxt == "{":
                    stack.append((name, depth + 1))
    return files


def targets():
    meta = json.loads(run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"]).stdout)
    out = []  # (crate dir, target name, kind, root, category)
    for pkg in meta["packages"]:
        crate = Path(pkg["manifest_path"]).parent.name
        for tgt in pkg["targets"]:
            kinds = set(tgt["kind"])
            if not kinds & {"lib", "bin"}:
                continue
            if "bin" in kinds and tgt.get("required-features"):
                continue  # not compiled by `--bins` with the default features
            if crate in TOOL_CRATES or tgt["name"] in TOOL_BINS:
                cat = "tool"
            elif crate in PRODUCTION_CRATES:
                cat = "prod"
            else:
                raise SystemExit(f"power-of-ten: crate {crate} is neither production nor tool")
            out.append((crate, tgt["name"], "lib" if "lib" in kinds else "bin", tgt["src_path"], cat))
    return out


# --- clippy -----------------------------------------------------------------------------------------

def lint_groups():
    sysroot = run(["rustc", "--print", "sysroot"]).stdout.strip()
    help_text = run([f"{sysroot}/bin/clippy-driver", "rustc", "-W", "help"]).stdout
    groups = {}
    for line in help_text.splitlines():
        m = re.match(r"\s*(clippy::[a-z-]+)\s+(clippy::.*)$", line)
        if m and m.group(1) in ("clippy::pedantic", "clippy::nursery", "clippy::restriction"):
            groups[m.group(1)] = {x.strip().removeprefix("clippy::").replace("-", "_") for x in m.group(2).split(",")}
    return groups


def clippy(file_cat, scope=("--lib", "--bins"), toml=CLIPPY_TOML):
    conf = tempfile.mkdtemp(prefix="power-of-ten-clippy-")
    Path(conf, "clippy.toml").write_text(toml)
    args = []
    for lint in list(LINT_RULE) + GROUPS:
        args += ["--force-warn", lint]
    proc = run(["cargo", "clippy", "--locked", "--workspace", *scope, "--message-format=json", "--", *args],
               env={"CLIPPY_CONF_DIR": conf, "CARGO_TARGET_DIR": str(TARGET / "clippy")})
    seen = set()
    diags = []  # (crate, cat, lint, file, line, col)
    for line in proc.stdout.splitlines():
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if msg.get("reason") != "compiler-message":
            continue
        m = msg["message"]
        code = (m.get("code") or {}).get("code")
        if not code or m.get("level") not in ("warning", "error"):
            continue
        prim = [s for s in m["spans"] if s["is_primary"]]
        if not prim:
            continue
        sp = prim[0]
        f = rel(sp["file_name"])
        key = (code, f, sp["line_start"], sp["column_start"])
        if key in seen:
            continue
        seen.add(key)
        crate, cat = file_cat.get(f, (f.split("/")[0], "?"))
        diags.append((crate, cat, code, f, sp["line_start"], sp["column_start"]))
    return diags


# --- The call graph of the LLVM IR ------------------------------------------------------------------

DEFINE = re.compile(r'^define [^@]*@("(?:[^"\\]|\\.)*"|[-\w.$]+)\(.*!dbg !(\d+)')
CALL = re.compile(r'\b(?:call|invoke)\b[^@%]*?(?:@("(?:[^"\\]|\\.)*"|[-\w.$]+)|(%[-\w.$]+))\(')
SUBPROGRAM = re.compile(r'^!(\d+) = distinct !DISubprogram\(name: "((?:[^"\\]|\\.)*)".*?file: !(\d+), line: (\d+)')
DIFILE = re.compile(r'^!(\d+) = !DIFile\(filename: "((?:[^"\\]|\\.)*)", directory: "((?:[^"\\]|\\.)*)"')


def ir_call_graph(file_cat, crate_names):
    tdir = TARGET / "ir"
    run(["cargo", "build", "--locked", "--workspace", "--lib", "--bins"],
        env={"CARGO_TARGET_DIR": str(tdir), "CARGO_INCREMENTAL": "0", "RUSTFLAGS": "--emit=llvm-ir,link"})
    nodes = {}  # symbol -> (name, file, line)
    edges = collections.defaultdict(set)
    indirect = collections.Counter()  # file -> indirect calls in its functions
    lls = [ll for ll in sorted((tdir / "debug" / "deps").glob("*.ll")) if ll.stem.rsplit("-", 1)[0] in crate_names]
    for ll in lls:
        subs, files, defs = {}, {}, []
        cur = None
        body_calls = collections.defaultdict(set)
        body_indirect = collections.Counter()
        with open(ll, encoding="utf-8", errors="replace") as fh:
            for line in fh:
                if line.startswith("define "):
                    m = DEFINE.match(line)
                    cur = None
                    if m:
                        cur = m.group(1)
                        defs.append((cur, m.group(2)))
                    continue
                if cur is not None:
                    if line.startswith("}"):
                        cur = None
                        continue
                    if "call" in line or "invoke" in line:
                        for cm in CALL.finditer(line):
                            if cm.group(1):
                                body_calls[cur].add(cm.group(1))
                            elif cm.group(2) and "asm" not in line:
                                body_indirect[cur] += 1
                    continue
                if line.startswith("!"):
                    m = SUBPROGRAM.match(line)
                    if m:
                        subs[m.group(1)] = (m.group(2), m.group(3), int(m.group(4)))
                        continue
                    m = DIFILE.match(line)
                    if m:
                        fname = m.group(2)
                        files[m.group(1)] = fname if fname.startswith("/") else os.path.join(m.group(3), fname)
        for sym, dbg in defs:
            name, fid, ln = subs.get(dbg, (sym, None, 0))
            nodes.setdefault(sym, (name, rel(files.get(fid, "?")), ln))
        for sym, callees in body_calls.items():
            edges[sym] |= callees
        for sym, cnt in body_indirect.items():
            indirect[nodes.get(sym, ("", "?", 0))[1]] += cnt
    # Tarjan, iterative.
    index, low, on, stack, sccs = {}, {}, set(), [], []
    counter = [0]
    for root in nodes:
        if root in index:
            continue
        work = [(root, iter(sorted(e for e in edges[root] if e in nodes)))]
        index[root] = low[root] = counter[0]
        counter[0] += 1
        stack.append(root)
        on.add(root)
        while work:
            v, it = work[-1]
            advanced = False
            for w in it:
                if w not in index:
                    index[w] = low[w] = counter[0]
                    counter[0] += 1
                    stack.append(w)
                    on.add(w)
                    work.append((w, iter(sorted(e for e in edges[w] if e in nodes))))
                    advanced = True
                    break
                if w in on:
                    low[v] = min(low[v], index[w])
            if advanced:
                continue
            work.pop()
            if work:
                low[work[-1][0]] = min(low[work[-1][0]], low[v])
            if low[v] == index[v]:
                comp = []
                while True:
                    w = stack.pop()
                    on.discard(w)
                    comp.append(w)
                    if w == v:
                        break
                if len(comp) > 1 or v in edges[v]:
                    sccs.append(comp)
    cycles = []  # (members [(name, file, line, crate, cat)], own: bool)
    for comp in sccs:
        members = []
        for sym in comp:
            name, f, ln = nodes[sym]
            crate, cat = file_cat.get(f, (None, None))
            members.append((name, f, ln, crate, cat))
        own = any(m[3] for m in members)
        if own:
            cycles.append(sorted(set(members)))
    n_funcs = collections.Counter()
    for name, f, ln in set(nodes.values()):
        if f in file_cat:
            n_funcs[file_cat[f]] += 1
    return cycles, indirect, len(nodes)


# --- The source measures ----------------------------------------------------------------------------

def source_measures(views, lines_of):
    """Per file: the loops, growth calls, assertions, functions, statics, macros, dyn, unsafe, IPC."""
    out = {}
    for path, view in views.items():
        f = rel(path)
        src = lines_of[f]
        m = collections.defaultdict(list)
        code_lines = {ln for _, _, ln in view}
        m["code_lines"] = len(code_lines)
        n = len(view)
        for i, (kind, t, ln) in enumerate(view):
            nxt = view[i + 1][1] if i + 1 < n else ""
            prv = view[i - 1][1] if i else ""
            if kind != "ident":
                continue
            if t in ("loop", "while"):
                m["loops"].append((ln, t))
            elif t == "for" and nxt != "<":
                # A `for` loop has `in` before its body; `impl Trait for Type` does not.
                depth = 0
                for j in range(i + 1, min(n, i + 200)):
                    tj = view[j][1]
                    if view[j][0] == "punct" and tj in "([":
                        depth += 1
                    elif view[j][0] == "punct" and tj in ")]":
                        depth -= 1
                    elif tj == "{" or tj == ";":
                        break
                    elif tj == "in" and depth == 0 and view[j][0] == "ident":
                        m["loops"].append((ln, "for"))
                        break
            elif t in GROWTH and prv == "." and nxt == "(":
                m["growth"].append((ln, t))
                if t in PANICKING_METHODS:
                    m["panicking"].append((ln, t))
            elif t in PANICKING_METHODS and prv in (".", "::") and nxt == "(":
                m["panicking"].append((ln, t))
            elif t == "spawn" and prv == "::" and i >= 2 and view[i - 2][1] == "thread":
                m["panicking"].append((ln, "thread::spawn"))
            elif t in ASSERTS and nxt == "!":
                m["asserts"].append((ln, t))
            elif t == "fn" and view[i + 1][0] == "ident" if i + 1 < n else False:
                m["fns"].append((ln, view[i + 1][1]))
            elif t == "fn" and nxt == "(":
                m["fn_pointers"].append((ln, "fn("))
            elif t == "static" and i + 1 < n and view[i + 1][0] == "ident" and prv not in ("&", "'"):
                j = i + 1
                mut = view[j][1] == "mut"
                j += mut
                if j + 1 < n and view[j + 1][1] == ":":
                    k = j + 2
                    ty = []
                    while k < n and view[k][1] not in ("=", ";"):
                        ty.append(view[k][1])
                        k += 1
                    ty_text = "".join(x if x in "<>,:&()[];" else " " + x for x in ty).strip()
                    mutable = mut or bool(INTERIOR.search(ty_text))
                    m["statics"].append((ln, f"{view[j][1]}: {ty_text}", mutable))
            elif t == "thread_local" and nxt == "!":
                m["statics"].append((ln, "thread_local!", True))
            elif t == "macro_rules" and nxt == "!":
                m["macros"].append((ln, view[i + 2][1] if i + 2 < n else "?"))
            elif (t in ("cfg", "cfg_attr") and prv == "[" and nxt == "(") or (t == "cfg" and nxt == "!"):
                m["cfg"].append((ln, t))
            elif t == "derive" and prv == "[":
                m["derives"].append((ln, "derive"))
            elif t == "unsafe":
                m["unsafe"].append((ln, "unsafe"))
            elif t == "dyn":
                m["dyn"].append((ln, "dyn " + nxt))
            elif t in SOCKETS:
                m["ipc_socket"].append((ln, t))
            elif t in SHARED_MEMORY:
                m["ipc_shm"].append((ln, t))
            elif t == "fs" and nxt == "::" and i + 2 < n:
                m["ipc_file"].append((ln, "fs::" + view[i + 2][1]))
            elif t in ("File", "OpenOptions") and nxt == "::" and i + 2 < n:
                m["ipc_file"].append((ln, f"{t}::{view[i + 2][1]}"))
            elif t == "Command" and nxt == "::" and i + 2 < n and view[i + 2][1] == "new":
                m["spawn"].append((ln, "Command::new"))
        # Raw pointers: `*const` / `*mut` in a type.
        for i in range(n - 1):
            if view[i][1] == "*" and view[i + 1][1] in ("const", "mut") and view[i + 1][0] == "ident":
                m["raw_pointers"].append((view[i][2], "*" + view[i + 1][1]))
        out[f] = m
    return out


# --- The C++ of the hand controller -----------------------------------------------------------------

CXX_EXTRA_WARNINGS = [
    "-Wall", "-Wextra", "-Wpedantic", "-Wshadow", "-Wconversion", "-Wsign-conversion", "-Wold-style-cast",
    "-Wcast-qual", "-Wcast-align", "-Wnull-dereference", "-Wformat=2", "-Wduplicated-cond", "-Wduplicated-branches",
    "-Wlogical-op", "-Wuseless-cast", "-Wdouble-promotion", "-Wundef", "-Wredundant-decls", "-Wmissing-declarations",
    "-Wswitch-enum", "-Wfloat-equal", "-Wstack-usage=4096",
]
GCC_DIAG = re.compile(r"^([^:\s][^:]*):(\d+):(\d+): (warning|error): (.*?)(?: \[(-W[^\]]+)\])?$")


def make_var(name):
    return run(["make", "-s", "--no-print-directory", "--eval", "print-%: ; @echo $($*)", f"print-{name}"], cwd=SHC).stdout.split()


def lex_cpp(text):
    """C++ tokens (kind, text, line) without comments; preprocessor lines as ('pp', directive, line)."""
    toks = []
    i, n, line = 0, len(text), 1
    at_line_start = True
    while i < n:
        c = text[i]
        if c == "\n":
            line += 1
            i += 1
            at_line_start = True
            continue
        if c.isspace():
            i += 1
            continue
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
            continue
        if text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            line += text.count("\n", i, j)
            i = j
            continue
        if c == "#" and at_line_start:
            j = i
            while True:
                k = text.find("\n", j)
                k = n if k < 0 else k
                if k > 0 and text[k - 1] == "\\" and k < n:
                    j = k + 1
                    continue
                break
            directive = re.match(r"#\s*(\w*)", text[i:k]).group(1)
            toks.append(("pp", directive, line))
            line += text.count("\n", i, k)
            i = k
            continue
        at_line_start = False
        m = re.match(r'(?:u8|u|U|L)?R"([^(\s]*)\(', text[i:i + 40])
        if m:
            end = ")" + m.group(1) + '"'
            j = text.find(end, i + m.end())
            j = n if j < 0 else j + len(end)
            toks.append(("lit", "<str>", line))
            line += text.count("\n", i, j)
            i = j
            continue
        if c in "\"'":
            j = i + 1
            while j < n and text[j] != c:
                j += 2 if text[j] == "\\" else 1
            toks.append(("lit", "<str>", line))
            i = j + 1
            continue
        m = re.match(r"[A-Za-z_]\w*", text[i:i + 200])
        if m:
            toks.append(("ident", m.group(0), line))
            i += m.end()
            continue
        m = re.match(r"[0-9][\w.']*", text[i:i + 80])
        if m:
            toks.append(("lit", m.group(0), line))
            i += m.end()
            continue
        if text.startswith("::", i) or text.startswith("->", i):
            toks.append(("punct", text[i:i + 2], line))
            i += 2
            continue
        toks.append(("punct", c, line))
        i += 1
    return toks


CXX_NOT_FUNC_HEAD = {"struct", "class", "union", "enum", "namespace", "extern"}
CXX_TRAILING = {"const", "override", "final", "noexcept", "volatile"}


def cpp_functions(toks):
    """Function bodies at namespace or class scope: (name, first line, last line, lines of code)."""
    code = [t for t in toks if t[0] != "pp"]
    funcs = []
    scopes = []  # 'func' or 'other'
    stmt_start = 0
    i = 0
    while i < len(code):
        kind, t, ln = code[i]
        if kind == "punct" and t == "{":
            in_func = "func" in scopes
            head = code[stmt_start:i]
            texts = [x[1] for x in head]
            is_func = False
            if not in_func and texts and not (set(texts) & CXX_NOT_FUNC_HEAD) and "=" not in texts:
                j = len(texts) - 1
                while j >= 0 and texts[j] in CXX_TRAILING:
                    j -= 1
                if j >= 0 and texts[j] == ")":
                    is_func = True
                elif ")" in texts and ":" in texts[texts.index(")"):]:
                    is_func = True  # a constructor's initialiser list
            if is_func:
                end = match_close(code, i)
                name = "?"
                if "(" in texts:
                    p = texts.index("(")
                    name = "".join(texts[max(0, p - 3):p]) if p else "?"
                body_lines = {x[2] for x in code[i:end + 1]}
                funcs.append((name, head[0][2] if head else ln, code[end][2], len(body_lines)))
                i = end + 1
                stmt_start = i
                continue
            scopes.append("other")
            stmt_start = i + 1
        elif kind == "punct" and t == "}":
            if scopes:
                scopes.pop()
            stmt_start = i + 1
        elif kind == "punct" and t == ";":
            stmt_start = i + 1
        elif kind == "punct" and t == ":" and i and code[i - 1][1] in ("public", "private", "protected"):
            stmt_start = i + 1
        i += 1
    return funcs


def cpp_measures():
    if not (SHC / "Makefile").exists():
        return None
    try:
        cxxcommon = make_var("CXXCOMMON")
        own = make_var("OWN_SOURCES") + make_var("SHIM_SOURCES")
    except SystemExit:
        return None
    cxx = os.environ.get("CXX", "c++")
    version = run([cxx, "--version"], cwd=SHC).stdout.splitlines()[0]
    work = TARGET / "shc"
    work.mkdir(parents=True, exist_ok=True)
    flags = [f for f in cxxcommon if f not in ("-MMD", "-MP")]
    warnings, analyzer, cg_nodes, cg_edges, indirect = [], [], {}, collections.defaultdict(set), 0
    nm_data = []
    for src in own:
        obj = work / (src.replace("/", "_") + ".o")
        base = ["-O2", "-g", *flags, "-c", src, "-o", str(obj)]
        proc = run([cxx, *base, "-D_FORTIFY_SOURCE=2", *CXX_EXTRA_WARNINGS, "-fcallgraph-info"], cwd=SHC, check=False)
        if proc.returncode != 0:
            sys.stderr.write(proc.stderr[-4000:])
            raise SystemExit(f"power-of-ten: {cxx} failed on {src}")
        for line in proc.stderr.splitlines():
            m = GCC_DIAG.match(line)
            if m and not m.group(1).startswith("upstream/") and not m.group(1).startswith("/"):
                warnings.append((m.group(1), int(m.group(2)), m.group(6) or "-W?", m.group(5)))
        ci = obj.with_suffix(".ci")
        if ci.exists():
            text = ci.read_text(errors="replace")
            for nm in re.finditer(r'node: \{ title: "([^"]+)" label: "([^"\\]*)(?:\\n([^"]*))?"', text):
                cg_nodes.setdefault(nm.group(1), (nm.group(2), nm.group(3) or ""))
            for em in re.finditer(r'edge: \{ sourcename: "([^"]+)" targetname: "([^"]+)"', text):
                if em.group(2) == "__indirect_call":
                    indirect += 1
                else:
                    cg_edges[em.group(1)].add(em.group(2))
        for sym in run(["nm", "-C", "--defined-only", str(obj)], cwd=SHC).stdout.splitlines():
            parts = sym.split(" ", 2)
            if len(parts) == 3 and parts[1] in "bBdD":
                nm_data.append((src, parts[1], parts[2]))
        aproc = run([cxx, "-O0", *flags, "-fanalyzer", "-c", src, "-o", str(work / "analyzer.o")], cwd=SHC, check=False)
        for line in aproc.stderr.splitlines():
            m = GCC_DIAG.match(line)
            if m and not m.group(1).startswith("upstream/") and not m.group(1).startswith("/"):
                analyzer.append((m.group(1), int(m.group(2)), m.group(6) or "-fanalyzer", m.group(5)))
    # Recursion: the cycles of the merged call graph of the own units (own nodes only have a place).
    own_syms = {s for s, (_, loc) in cg_nodes.items() if loc and not loc.startswith("upstream/") and not loc.startswith("/")}
    cycles = []
    for s in sorted(own_syms):
        # A cycle through s: s reaches itself.
        seen, todo = set(), list(cg_edges.get(s, ()))
        while todo:
            v = todo.pop()
            if v == s:
                cycles.append((cg_nodes[s][0], cg_nodes[s][1]))
                break
            if v in seen:
                continue
            seen.add(v)
            todo.extend(cg_edges.get(v, ()))
    # The lexer's measures, on every own file, headers included.
    files = sorted({*own, *[str(p.relative_to(SHC)) for d in ("src", "shim") for p in (SHC / d).glob("*.h")]})
    lexed = {}
    for f in files:
        toks = lex_cpp((SHC / f).read_text(encoding="utf-8", errors="replace"))
        funcs = cpp_functions(toks)
        idents = [t for t in toks if t[0] == "ident"]
        lexed[f] = {
            "code_lines": len({t[2] for t in toks}),
            "functions": funcs,
            "loops": [(ln, t) for k, t, ln in toks if k == "ident" and t in ("for", "while", "do")],
            "asserts": [(ln, t) for k, t, ln in idents if t == "assert"],
            "static_asserts": [(ln, t) for k, t, ln in idents if t == "static_assert"],
            "defines": [(ln, t) for k, t, ln in toks if k == "pp" and t == "define"],
            "conditionals": [(ln, t) for k, t, ln in toks if k == "pp" and t in ("if", "ifdef", "ifndef", "elif")],
            "growth": [(ln, t) for k, t, ln in idents if t in ("new", "malloc", "calloc", "realloc", "push_back", "emplace_back", "insert", "append", "resize", "reserve")],
            "casts": [(ln, t) for k, t, ln in idents if t in ("reinterpret_cast", "const_cast")],
            "virtual": [(ln, t) for k, t, ln in idents if t == "virtual"],
        }
        fp = []
        for i in range(len(toks) - 3):
            if toks[i][1] == "(" and toks[i + 1][1] == "*" and (toks[i + 2][1] == ")" or (toks[i + 2][0] == "ident" and toks[i + 3][1] == ")")):
                fp.append((toks[i][2], "(*)"))
        lexed[f]["fn_pointers"] = fp
    warnings = sorted(set(warnings))
    analyzer = sorted(set(analyzer))
    nm_data = [g for g in nm_data if not g[2].startswith("guard variable for")]
    return {
        "compiler": version, "flags": flags, "sources": own, "files": files, "warnings": warnings,
        "analyzer": analyzer, "cycles": cycles, "indirect": indirect, "globals": nm_data, "lexed": lexed,
    }


# --- The report -------------------------------------------------------------------------------------

def lint_proposal(forced, zero, prod_n, tool_n, tests_count, tests_allowed, surv_n, where):
    """The three lists of the proposal: in error now; now for production only; after corrections."""
    p10 = [x for x in forced if x in LINT_RULE]
    out = ["**1. In error now, nothing to correct** — at 0 in production, tools and tests: `[workspace.lints]` at "
           "`deny` holds under `ci/check.sh` as it is. Of the Power of Ten lints: "
           + (", ".join(f"`{x}` (rule {LINT_RULE[x]})" for x in p10 if x in zero) or "none") + "; of pedantic and nursery, "
           f"{sum(1 for x in zero if x not in LINT_RULE)}: " + ", ".join(f"`{x}`" for x in zero if x not in LINT_RULE) + ".", ""]
    prod_only = [x for x in forced if x not in zero and prod_n[x] == 0]
    out.append("**2. In error now for production only** — at 0 in production, not in the tests or the tools: they hold "
               "where `cfg(test)` is off, at the root of each production target (`#![cfg_attr(not(test), deny(…))]`, which "
               "leaves the unit tests and the integration tests out), or in `[workspace.lints]` once the tests and tools "
               "are corrected or allowed:")
    out.append("")
    out.append("| lint | rule or group | tools | tests | tests with clippy's allowances |")
    out.append("|---|---|---|---|---|")
    for x in sorted(prod_only, key=lambda x: (x not in LINT_RULE, -tests_count[x], x)):
        out.append(f"| `{x}` | {where(x)} | {tool_n[x]} | {tests_count[x]} | {tests_allowed[x]} |")
    out.append("")
    later = [x for x in forced if prod_n[x] > 0]
    out.append("**3. After corrections** — they fire in production; the count is what the corrections must remove first "
               "(the survival path's, then the rest):")
    out.append("")
    out.append("| lint | rule or group | threshold | production | survival path | tools | tests |")
    out.append("|---|---|---|---|---|---|---|")
    for x in sorted(later, key=lambda x: (x not in LINT_RULE, -prod_n[x], x)):
        thr = "60 lines (`too-many-lines-threshold`)" if x == "clippy::too_many_lines" else ""
        out.append(f"| `{x}` | {where(x)} | {thr} | {prod_n[x]} | {surv_n[x]} | {tool_n[x]} | {tests_count[x]} |")
    return out


def rule_table(header, prod_rows, tool_rows, cpp):
    """One line per rule (or per measure of a rule), the crates of the survival path in columns."""
    col = {name: i for i, name in enumerate(header)}
    by_crate = {r[0]: r for r in prod_rows}
    lx = cpp["lexed"] if cpp else {}
    cpp_funcs = [fn for d in lx.values() for fn in d["functions"]]

    def c(key):
        return lambda d: sum(len(x[key]) for x in lx.values())

    cpp_values = {
        "R1 cycles": lambda: len(cpp["cycles"]),
        "R2 loops": lambda: c("loops")(lx),
        "R3 growth calls": lambda: c("growth")(lx),
        "R4 > 60 lines": lambda: sum(1 for fn in cpp_funcs if fn[3] > 60),
        "R5 per fn": lambda: f"{c('asserts')(lx) / len(cpp_funcs):.2f}" if cpp_funcs else "–",
        "R6 mutable statics": lambda: len(cpp["globals"]),
        "R7 results dropped": lambda: f"{sum(1 for w in cpp['warnings'] if w[2] == '-Wunused-result')} (glibc's)",
        "R8 macro_rules": lambda: f"{c('defines')(lx)} #define",
        "R8 cfg": lambda: f"{c('conditionals')(lx)} #if…",
        "R9 dyn": lambda: f"{c('virtual')(lx)} virtual",
        "R9 fn/raw pointers": lambda: f"{c('fn_pointers')(lx)} fn ptr, {c('casts')(lx)} casts",
        "R10 pedantic": lambda: f"{sum(1 for w in cpp['warnings'] if w[2] != '-Wunused-result')} warnings",
        "R10 nursery": lambda: f"{len(cpp['analyzer'])} (-fanalyzer)",
    }
    rows = [
        ("1", "recursion: cycles of the call graph", "LLVM IR call graph; g++ -fcallgraph-info", "R1 cycles"),
        ("2", "loops (their bound: read, survival path only)", "lexer", "R2 loops"),
        ("2", "loops a lint finds unbounded", "clippy infinite_loop, maybe_infinite_iter", "R2 lint"),
        ("3", "growth calls (their bound: read, survival path only)", "lexer", "R3 growth calls"),
        ("4", "functions over 60 lines", "clippy too_many_lines = 60; lexer (C++)", "R4 > 60 lines"),
        ("5", "assertions per function", "lexer", "R5 per fn"),
        ("6", "mutable statics", "lexer; nm (C++)", "R6 mutable statics"),
        ("7", "unwrap, expect, panic, unreachable, todo, unimplemented", "clippy", "R7 unwrap/expect/panic…"),
        ("7", "indexing and slicing that can panic", "clippy", "R7 indexing"),
        ("7", "arithmetic that can overflow or divide by 0", "clippy", "R7 arithmetic"),
        ("7", "results dropped", "rustc unused_results, clippy; g++ _FORTIFY_SOURCE", "R7 results dropped"),
        ("7", "panics in a fn returning Result", "clippy", "R7 panic in Result fn"),
        ("7", "print!, eprint! (panic on a failed write)", "clippy", "R7 print"),
        ("7", "other std calls that panic out of their domain", "lexer", "R7 other panicking calls"),
        ("8", "macro_rules! definitions (C++: #define)", "lexer", "R8 macro_rules"),
        ("8", "conditional compilation, cfg outside tests (C++: #if…)", "lexer", "R8 cfg"),
        ("9", "unsafe", "lexer (and `unsafe_code = \"forbid\"`)", "R9 unsafe"),
        ("9", "dyn (C++: virtual)", "lexer", "R9 dyn"),
        ("9", "fn pointer types, raw pointers (C++: fn pointers, casts)", "lexer", "R9 fn/raw pointers"),
        ("10", "clippy pedantic (C++: g++ warnings beyond the Makefile's)", "clippy; g++", "R10 pedantic"),
        ("10", "clippy nursery (C++: the static analyser)", "clippy; g++ -fanalyzer", "R10 nursery"),
        ("JPL", "sockets", "lexer", "JPL sockets"),
        ("JPL", "file calls (fs::, File::, OpenOptions::)", "lexer", "JPL file calls"),
        ("JPL", "shared memory (mmap, shm_open, memfd)", "lexer", "JPL shared memory"),
        ("JPL", "processes spawned", "lexer", "JPL spawns"),
    ]
    out = ["| rule | measure | tool | production | " + " | ".join(SURVIVAL) + " | shc (own C++) | other production crates | tools |",
           "|---|---|---|---|" + "---|" * len(SURVIVAL) + "---|---|---|"]
    for rule, measure, tool, name in rows:
        i = col[name]
        if name == "R5 per fn":
            total_asserts = sum(r[col["R5 asserts"]] for r in prod_rows)
            total_fns = sum(r[col["fns"]] for r in prod_rows)
            total = f"{total_asserts / total_fns:.2f}" if total_fns else "–"
            others = ", ".join(f"{r[0]} {r[i]}" for r in prod_rows if r[0] not in SURVIVAL and r[col["R5 asserts"]])
            tools = "–"
        else:
            total = sum(r[i] for r in prod_rows)
            others = ", ".join(f"{r[0]} {r[i]}" for r in prod_rows if r[0] not in SURVIVAL and r[i]) or "0"
            tools = sum(r[i] for r in tool_rows)
        if not cpp:
            shc = "not measured"
        elif name in cpp_values:
            shc = cpp_values[name]()
        else:
            shc = "read (below)" if name.startswith(("R7", "JPL")) else "–"
        out.append(f"| {rule} | {measure} | {tool} | {total} | " + " | ".join(str(by_crate[c][i]) for c in SURVIVAL)
                   + f" | {shc} | {others} | {tools} |")
    return out


def loc_list(items, limit=None):
    items = sorted(items)
    return ", ".join(f"`{f}:{ln}`" for f, ln, *_ in items[:limit])


def main():
    OUT_DIR.mkdir(exist_ok=True)
    head = run(["git", "rev-parse", "HEAD"], cwd=REPO).stdout.strip()
    commit_date = run(["git", "log", "-1", "--format=%cs"], cwd=REPO).stdout.strip()
    dirty = run(["git", "status", "--porcelain", "--", "4_Firmware"], cwd=REPO).stdout.strip()
    dirty_lines = [ln for ln in dirty.splitlines() if "power-of-ten" not in ln]
    versions = {
        "rustc": run(["rustc", "--version"]).stdout.strip(),
        "clippy": run(["cargo", "clippy", "--version"]).stdout.strip(),
    }

    tgts = targets()
    file_cat = {}  # rel file -> (crate, cat); production wins over tool
    views = {}
    for crate, name, kind, root, cat in tgts:
        for path, view in module_files(root).items():
            f = rel(path)
            if f not in file_cat or cat == "prod":
                file_cat[f] = (crate, cat)
            views[path] = view
    lines_of = {rel(p): p.read_text(encoding="utf-8").splitlines() for p in views}

    sys.stderr.write("power-of-ten: clippy\n")
    groups = lint_groups()
    diags = clippy(file_cat)
    sys.stderr.write("power-of-ten: clippy, all targets\n")
    prod_keys = {(code, f, ln, col) for _, _, code, f, ln, col in diags}
    tests_count = collections.Counter(
        code for _, _, code, f, ln, col in clippy(file_cat, ("--all-targets",)) if (code, f, ln, col) not in prod_keys)
    sys.stderr.write("power-of-ten: clippy, all targets, with the allowances for tests\n")
    tests_allowed = collections.Counter(
        code for _, _, code, f, ln, col in clippy(file_cat, ("--all-targets",), CLIPPY_TOML + CLIPPY_TEST_ALLOWANCES)
        if (code, f, ln, col) not in prod_keys)
    sys.stderr.write("power-of-ten: the call graph of the LLVM IR\n")
    cycles, indirect, n_ir = ir_call_graph(file_cat, {name.replace("-", "_") for _, name, _, _, _ in tgts})
    sys.stderr.write("power-of-ten: the source\n")
    src = source_measures(views, lines_of)
    sys.stderr.write("power-of-ten: the hand controller's C++\n")
    cpp = cpp_measures()

    crates = PRODUCTION_CRATES + TOOL_CRATES
    per = {c: collections.Counter() for c in crates}
    per_tool_bins = collections.Counter()

    def bucket(crate, cat):
        if cat == "prod":
            return per[crate]
        if crate in TOOL_CRATES:
            return per[crate]
        return per_tool_bins

    lint_count = collections.defaultdict(collections.Counter)  # crate -> lint -> n (production only)
    survival_diags = collections.defaultdict(list)  # lint -> [(file, line, col)]
    for crate, cat, code, f, ln, col in diags:
        b = bucket(crate, cat)
        b[code] += 1
        if cat == "prod" or crate in TOOL_CRATES:
            lint_count[crate][code] += 1
        if cat == "prod" and crate in SURVIVAL:
            survival_diags[code].append((f, ln, col))
    src_per = collections.defaultdict(lambda: collections.defaultdict(list))
    for f, m in src.items():
        crate, cat = file_cat[f]
        key = crate if (cat == "prod" or crate in TOOL_CRATES) else "_toolbins"
        for k, v in m.items():
            if k == "code_lines":
                src_per[key]["code_lines"].append(v)
            else:
                src_per[key][k] += [(f, *x) for x in v]

    def total(crate, lints):
        return sum(lint_count[crate][x] for x in lints)

    pedantic = groups.get("clippy::pedantic", set())
    nursery = groups.get("clippy::nursery", set())

    def group_count(crate, grp):
        return sum(n for lint, n in lint_count[crate].items() if lint.removeprefix("clippy::") in grp and lint not in LINT_RULE)

    cyc_by_crate = collections.defaultdict(list)
    for members in cycles:
        for crate in {m[3] for m in members if m[3]}:
            cyc_by_crate[crate].append(members)

    def row(crate):
        s = src_per[crate]
        n_fns = len(s["fns"])
        n_asserts = len(s["asserts"])
        mutable_statics = [x for x in s["statics"] if x[3]]
        return [
            crate,
            sum(s["code_lines"]),
            n_fns,
            len(cyc_by_crate[crate]),
            len(s["loops"]),
            total(crate, ["clippy::infinite_loop", "clippy::maybe_infinite_iter"]),
            len(s["growth"]),
            total(crate, ["clippy::too_many_lines"]),
            n_asserts,
            f"{n_asserts / n_fns:.2f}" if n_fns else "–",
            len(mutable_statics),
            total(crate, RULE7_PANICS),
            lint_count[crate]["clippy::indexing_slicing"] + lint_count[crate]["clippy::string_slice"],
            lint_count[crate]["clippy::arithmetic_side_effects"],
            total(crate, RULE7_DISCARDS),
            total(crate, RULE7_IN_RESULT),
            total(crate, RULE7_PRINT),
            len(s["panicking"]),
            len(s["macros"]),
            len(s["cfg"]),
            len(s["unsafe"]),
            len(s["dyn"]),
            len(s["fn_pointers"]) + len(s["raw_pointers"]),
            group_count(crate, pedantic),
            group_count(crate, nursery),
            len(s["ipc_socket"]),
            len(s["ipc_file"]),
            len(s["ipc_shm"]),
            len(s["spawn"]),
        ]

    header = ["crate", "lines of code", "fns", "R1 cycles", "R2 loops", "R2 lint", "R3 growth calls",
              "R4 > 60 lines", "R5 asserts", "R5 per fn", "R6 mutable statics", "R7 unwrap/expect/panic…",
              "R7 indexing", "R7 arithmetic", "R7 results dropped", "R7 panic in Result fn", "R7 print", "R7 other panicking calls", "R8 macro_rules",
              "R8 cfg", "R9 unsafe", "R9 dyn", "R9 fn/raw pointers", "R10 pedantic", "R10 nursery",
              "JPL sockets", "JPL file calls", "JPL shared memory", "JPL spawns"]

    def table(rows):
        out = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
        for r in rows:
            out.append("| " + " | ".join(str(x) for x in r) + " |")
        return out

    prod_rows = [row(c) for c in PRODUCTION_CRATES]
    tool_rows = [row(c) for c in TOOL_CRATES] + [row("_toolbins")]
    tool_rows[-1][0] = "tool bins (spy, test child)"
    totals = ["**production**"] + [
        (sum(r[i] for r in prod_rows) if isinstance(prod_rows[0][i], int) else "") for i in range(1, len(header))
    ]
    totals[9] = f"{totals[8] / totals[2]:.2f}" if totals[2] else "–"

    md = []
    md.append("# Power of Ten — the measures")
    md.append("")
    md.append("**Date** : 2026-10-24")
    md.append(f"**Dernière révision** : {commit_date}")
    md.append(f"**Statut** : generated by `bash 4_Firmware/ci/power-of-ten.sh`, from the repository's root — do not edit; the map that reads it is `CARTE.md`")
    md.append(f"**Référencé par** : `4_Firmware/power-of-ten/CARTE.md`")
    md.append("")
    md.append("## What was measured")
    md.append("")
    md.append("| | |")
    md.append("|---|---|")
    md.append(f"| commit | `{head}`" + (" (with changes in 4_Firmware not committed: " + "; ".join(f"`{x.strip()}`" for x in dirty_lines[:10]) + ")" if dirty_lines else "") + " |")
    md.append(f"| command | `bash 4_Firmware/ci/power-of-ten.sh` |")
    md.append(f"| compiler | {versions['rustc']}; {versions['clippy']} |")
    md.append(f"| clippy | `cargo clippy --locked --workspace --lib --bins -- --force-warn <lint>…` with `{CLIPPY_TOML.strip()}` (CLIPPY_CONF_DIR); the lints: {', '.join(f'`{x}`' for x in LINT_RULE)}, and the groups {', '.join(f'`{g}`' for g in GROUPS)} |")
    md.append(f"| call graph | `RUSTFLAGS=--emit=llvm-ir,link cargo build --locked --workspace --lib --bins` (dev profile, no inlining), {n_ir} functions defined in the IR of the workspace's crates; the cycles of their direct calls |")
    if cpp:
        md.append(f"| C++ | {cpp['compiler']}; the Makefile's flags (`make print-CXXCOMMON`), `-O2 -g -D_FORTIFY_SOURCE=2 -fcallgraph-info` and {' '.join(CXX_EXTRA_WARNINGS)}; `-O0 -fanalyzer`; `nm -C --defined-only` |")
    md.append("")
    md.append("**Production** is what `cargo build --lib --bins` compiles of the crates "
              + ", ".join(f"`{c}`" for c in PRODUCTION_CRATES)
              + ", with the default features, without `cfg(test)`: the module tree of each target from its root, the `#[cfg(test)]` and `#[test]` items removed. "
              + "Not production, counted apart: the crates " + ", ".join(f"`{c}`" for c in TOOL_CRATES)
              + " and the binaries " + ", ".join(f"`{b}`" for b in sorted(TOOL_BINS)) + ". Not counted at all: the tests (`tests/`, `cfg(test)`), the build scripts, `vendor/`. "
              + "Not compiled, so not measured: `capture`'s binary (`src/main.rs`, `src/camera.rs`), which requires the feature `camera` and libcamera.")
    md.append("")
    md.append("## The table, crate by crate")
    md.append("")
    md.append("Each cell is a count in the production code of the crate (the source columns: the lexer; R1: the IR's call graph; the lint columns: clippy). "
              "R7 unwrap/expect/panic…: " + ", ".join(f"`{x}`" for x in RULE7_PANICS) + ". R7 indexing: `clippy::indexing_slicing`, `clippy::string_slice`. R7 arithmetic: `clippy::arithmetic_side_effects`. "
              "R7 results dropped: " + ", ".join(f"`{x}`" for x in RULE7_DISCARDS) + ". R7 panic in Result fn: " + ", ".join(f"`{x}`" for x in RULE7_IN_RESULT) + ". "
              "R7 print: " + ", ".join(f"`{x}`" for x in RULE7_PRINT) + " (they panic when the stream fails). R7 other panicking calls: the lexer's calls of " + ", ".join(f"`{x}`" for x in sorted(PANICKING_METHODS)) + " and `thread::spawn`, which panic out of their domain and which no lint flags. "
              "R10: the lints of the group not already counted for another rule.")
    md.append("")
    md += table(prod_rows + [totals])
    md.append("")
    md.append("Tools, counted apart:")
    md.append("")
    md += table(tool_rows)
    md.append("")
    md.append("## The lints, where they fire")
    md.append("")
    md.append("Every lint forced by the clippy run, by where it fires: production; tools (the lib and bins of the tool crates and binaries); "
              "tests (what `--all-targets` adds: `tests/`, `cfg(test)`, benches, examples); tests with allowances (the same, with "
              + ", ".join(f"`{x.split(' =')[0]}`" for x in CLIPPY_TEST_ALLOWANCES.strip().splitlines())
              + " in the clippy.toml). A lint at 0 in the production, tools and tests columns holds already, "
              "under `cargo clippy --workspace --all-targets`, the command of `ci/check.sh`.")
    md.append("")
    prod_n, tool_n = collections.Counter(), collections.Counter()
    for crate, cat, code, f, ln, col in diags:
        if cat == "prod":
            prod_n[code] += 1
        else:
            tool_n[code] += 1
    forced = list(dict.fromkeys(list(LINT_RULE) + sorted(f"clippy::{x}" for x in pedantic | nursery)))

    def where(lint):
        name = lint.removeprefix("clippy::")
        if lint in LINT_RULE:
            return f"rule {LINT_RULE[lint]}" + (" (pedantic)" if name in pedantic else "")
        return "pedantic" if name in pedantic else "nursery"

    fired = [x for x in dict.fromkeys(forced + sorted(set(prod_n) | set(tool_n) | set(tests_count))) if prod_n[x] or tool_n[x] or tests_count[x]]
    md.append("| lint | rule or group | production | tools | tests | tests with allowances | production crates |")
    md.append("|---|---|---|---|---|---|---|")
    for lint in sorted(fired, key=lambda x: (-prod_n[x], -tests_count[x] - tool_n[x], x)):
        cs = [c for c in PRODUCTION_CRATES if lint_count[c][lint]]
        md.append(f"| `{lint}` | {where(lint) if lint in forced else 'default'} | {prod_n[lint]} | {tool_n[lint]} | {tests_count[lint]} | {tests_allowed[lint]} | {', '.join(cs)} |")
    md.append("")
    zero = [x for x in forced if x not in fired]
    md.append(f"**At zero everywhere** ({len(zero)}): " + ", ".join(f"`{x}`" for x in zero) + ".")
    md.append("")
    surv_n = collections.Counter()
    for crate, cat, code, f, ln, col in diags:
        if cat == "prod" and crate in SURVIVAL:
            surv_n[code] += 1
    lints_block = lint_proposal(forced, zero, prod_n, tool_n, tests_count, tests_allowed, surv_n, where)

    md.append("## Rule 1: the cycles of the call graph")
    md.append("")
    if cycles:
        for members in cycles:
            own = [m for m in members if m[3]]
            lib = len(members) - len(own)
            md.append("- " + " → ".join(f"`{n}` (`{f}:{ln}`{', ' + cat if cat == 'tool' else ''})" for n, f, ln, _, cat in own)
                      + (f", through {lib} function(s) of the standard library (iterators, closures, derived traits)" if lib else "")
                      + (" — calls itself" if len(members) == 1 else ""))
    else:
        md.append("No cycle with a function of the workspace in it.")
    md.append("")
    ind_prod = {f: n for f, n in indirect.items() if f in file_cat and file_cat[f][1] == "prod"}
    md.append(f"Indirect calls (through `dyn`, a function pointer or a vtable: not followed by this graph), production: {sum(ind_prod.values())} in {len(ind_prod)} files; survival path: "
              + (", ".join(f"`{f}` {n}" for f, n in sorted(ind_prod.items()) if file_cat[f][0] in SURVIVAL) or "none") + ".")
    md.append("")

    md.append("## The survival path, deviation by deviation")
    md.append("")
    md.append("Each location is `file:line` (column where it helps), in the production code of " + ", ".join(f"`{c}`" for c in SURVIVAL) + "; the line of source follows, trimmed.")
    md.append("")

    def src_line(f, ln):
        lines = lines_of.get(f, [])
        text = lines[ln - 1].strip() if 0 < ln <= len(lines) else ""
        text = text.replace("|", "\\|").replace("`", "'")
        return text[:110]

    def section(title, items, show_kind=True):
        md.append(f"### {title} ({len(items)})")
        md.append("")
        if not items:
            md.append("None.")
            md.append("")
            return
        md.append("| where | what | line |")
        md.append("|---|---|---|")
        for f, ln, kind, *_ in sorted(items, key=lambda x: (x[0], x[1])):
            md.append(f"| `{f}:{ln}` | {kind if show_kind else ''} | `{src_line(f, ln)}` |")
        md.append("")

    for crate in SURVIVAL:
        md.append(f"## {crate}")
        md.append("")
        s = src_per[crate]
        md.append(f"Production files: " + ", ".join(f"`{f}`" for f in sorted(f for f, (c, cat) in file_cat.items() if c == crate and cat == "prod")) + ".")
        md.append("")
        cd = collections.defaultdict(list)
        for lint, items in survival_diags.items():
            for f, ln, col in items:
                if file_cat.get(f, ("", ""))[0] == crate:
                    cd[lint].append((f, ln, lint.removeprefix("clippy::"), col))
        section("R1 recursion", [(m[1], m[2], "cycle: " + " → ".join(x[0] for x in members if x[3])) for members in cyc_by_crate[crate] for m in members if m[3] == crate])
        section("R2 loops (to read)", [(f, ln, k) for f, ln, k in s["loops"]])
        section("R2 lints", cd["clippy::infinite_loop"] + cd["clippy::maybe_infinite_iter"])
        section("R3 growth calls (to read)", [(f, ln, k) for f, ln, k in s["growth"]])
        section("R4 functions over 60 lines", cd["clippy::too_many_lines"])
        section("R5 assertions", [(f, ln, k) for f, ln, k in s["asserts"]])
        section("R6 statics", [(f, ln, ("**mutable** " if mut else "") + d) for f, ln, d, mut in s["statics"]])
        section("R7 unwrap, expect, panic, unreachable, todo, unimplemented", [x for lint in RULE7_PANICS for x in cd[lint]])
        section("R7 indexing and slicing", cd["clippy::indexing_slicing"] + cd["clippy::string_slice"])
        section("R7 arithmetic that can overflow or divide by zero", cd["clippy::arithmetic_side_effects"])
        section("R7 results dropped", [x for lint in RULE7_DISCARDS for x in cd[lint]])
        section("R7 panics in a fn returning Result", [x for lint in RULE7_IN_RESULT for x in cd[lint]])
        section("R7 print and eprint", [x for lint in RULE7_PRINT for x in cd[lint]])
        section("R7 other panicking calls (to read)", [(f, ln, k) for f, ln, k in s["panicking"]])
        section("R8 macro_rules and cfg", [(f, ln, "macro_rules! " + k) for f, ln, k in s["macros"]] + [(f, ln, k) for f, ln, k in s["cfg"]])
        section("R9 unsafe, dyn, fn and raw pointers", [(f, ln, k) for key in ("unsafe", "dyn", "fn_pointers", "raw_pointers") for f, ln, k in s[key]])
        section("JPL sockets, files, shared memory, spawns", [(f, ln, k) for key in ("ipc_socket", "ipc_file", "ipc_shm", "spawn") for f, ln, k in s[key]])
        r10 = [x for lint, items in cd.items() if lint not in LINT_RULE for x in items]
        md.append(f"### R10 pedantic and nursery ({len(r10)})")
        md.append("")
        byl = collections.Counter(x[2] for x in r10)
        md.append(", ".join(f"`{k}` {v}" for k, v in sorted(byl.items(), key=lambda x: (-x[1], x[0]))) or "None.")
        md.append("")
        md.append("<details><summary>Their locations</summary>")
        md.append("")
        for lint, n in sorted(byl.items(), key=lambda x: (-x[1], x[0])):
            md.append(f"- `{lint}`: " + loc_list([(f, ln) for f, ln, k, col in r10 if k == lint]))
        md.append("")
        md.append("</details>")
        md.append("")

    if cpp:
        md.append("## The hand controller's own C++")
        md.append("")
        md.append("Own code: " + ", ".join(f"`shc_cyclops_teenastro/{f}`" for f in cpp["files"]) + ". Not counted: `upstream/` (TeenAstro's), `fonts/` (U8g2's fonts, data), `tests/`.")
        md.append("")
        lx = cpp["lexed"]
        all_f = [(f, *fn) for f, d in lx.items() for fn in d["functions"]]
        long_f = [x for x in all_f if x[4] > 60]
        n_funcs = len(all_f)
        n_assert = sum(len(d["asserts"]) for d in lx.values())
        md.append("| rule | measure | count | tool |")
        md.append("|---|---|---|---|")
        md.append(f"| | lines of code | {sum(d['code_lines'] for d in lx.values())} | lexer |")
        md.append(f"| 1 | functions on a cycle of the call graph | {len(cpp['cycles'])} | g++ -fcallgraph-info |")
        md.append(f"| 2 | loops (for, while, do) | {sum(len(d['loops']) for d in lx.values())} | lexer |")
        md.append(f"| 3 | allocation and growth calls (new, malloc, push_back…) | {sum(len(d['growth']) for d in lx.values())} | lexer |")
        md.append(f"| 4 | function bodies over 60 lines of code | {len(long_f)} of {n_funcs} | lexer |")
        md.append(f"| 5 | run-time assertions (assert); compile-time (static_assert) | {n_assert}, {n_assert / n_funcs:.2f} per function; {sum(len(d['static_asserts']) for d in lx.values())} | lexer |")
        md.append(f"| 6 | mutable data with static storage (.data, .bss; the guard variables of static locals left out) | {len(cpp['globals'])} | nm |")
        fortify = [w for w in cpp["warnings"] if w[2] == "-Wunused-result"]
        md.append(f"| 7 | results glibc marks warn_unused_result, ignored | {len(fortify)} | g++ -D_FORTIFY_SOURCE=2 |")
        md.append(f"| 8 | #define; #if, #ifdef, #ifndef, #elif | {sum(len(d['defines']) for d in lx.values())}; {sum(len(d['conditionals']) for d in lx.values())} | lexer |")
        md.append(f"| 9 | function pointer declarators; reinterpret_cast, const_cast; virtual | {sum(len(d['fn_pointers']) for d in lx.values())}; {sum(len(d['casts']) for d in lx.values())}; {sum(len(d['virtual']) for d in lx.values())}; indirect calls in the call graph: {cpp['indirect']} | lexer, g++ |")
        other_w = [w for w in cpp["warnings"] if w[2] != "-Wunused-result"]
        md.append(f"| 10 | warnings beyond the Makefile's -Wall -Wextra -Werror | {len(other_w)} | g++ |")
        md.append(f"| 10 | findings of the static analyser | {len(cpp['analyzer'])} | g++ -fanalyzer |")
        md.append("")
        md.append("### Its deviations")
        md.append("")
        md.append("- R1 cycles: " + (", ".join(f"`{n}` (`{loc}`)" for n, loc in cpp["cycles"]) or "none."))
        md.append("- R2 loops: " + (", ".join(f"`{f}:{ln}` {t}" for f, d in sorted(lx.items()) for ln, t in d["loops"]) or "none."))
        md.append("- R3 growth: " + (", ".join(f"`{f}:{ln}` {t}" for f, d in sorted(lx.items()) for ln, t in d["growth"]) or "none."))
        md.append("- R4 over 60 lines: " + (", ".join(f"`{f}:{a}` {name} ({n} lines)" for f, name, a, b, n in sorted(long_f)) or "none."))
        md.append("- R5 assertions: " + (", ".join(f"`{f}:{ln}` {t}" for f, d in sorted(lx.items()) for ln, t in d["asserts"] + d["static_asserts"]) or "none."))
        md.append("- R6 mutable static data: " + (", ".join(f"`{s}` {name} ({t})" for s, t, name in sorted(cpp["globals"])) or "none."))
        md.append("- R7 results ignored (glibc): " + (", ".join(f"`{f}:{ln}`" for f, ln, *_ in sorted(fortify)) or "none."))
        md.append("- R8 #define: " + (", ".join(f"`{f}:{ln}`" for f, d in sorted(lx.items()) for ln, t in d["defines"]) or "none.")
                  + "; conditionals: " + (", ".join(f"`{f}:{ln}` #{t}" for f, d in sorted(lx.items()) for ln, t in d["conditionals"]) or "none."))
        md.append("- R9 function pointers: " + (", ".join(f"`{f}:{ln}`" for f, d in sorted(lx.items()) for ln, t in d["fn_pointers"]) or "none.")
                  + "; casts: " + (", ".join(f"`{f}:{ln}` {t}" for f, d in sorted(lx.items()) for ln, t in d["casts"]) or "none.")
                  + "; virtual: " + (", ".join(f"`{f}:{ln}`" for f, d in sorted(lx.items()) for ln, t in d["virtual"]) or "none."))
        byw = collections.Counter(w[2] for w in other_w)
        md.append("- R10 warnings: " + (", ".join(f"`{k}` {v}" for k, v in sorted(byw.items(), key=lambda x: (-x[1], x[0]))) or "none."))
        for k in sorted(byw):
            md.append(f"  - `{k}`: " + ", ".join(f"`{f}:{ln}`" for f, ln, kk, _ in sorted(set(other_w)) if kk == k))
        md.append("- R10 analyser: " + (", ".join(f"`{f}:{ln}` {k}: {msg[:90]}" for f, ln, k, msg in sorted(set(cpp["analyzer"]))) or "none."))
        md.append("")
    else:
        md.append("## The hand controller's own C++")
        md.append("")
        md.append("Not measured: make or the C++ compiler was not found.")
        md.append("")

    MEASURES.write_text("\n".join(md) + "\n", encoding="utf-8")

    # The summary of CARTE.md, between its markers.
    if CARTE.exists():
        text = CARTE.read_text(encoding="utf-8")
        start, end = "<!-- power-of-ten:summary -->", "<!-- /power-of-ten:summary -->"
        if start in text and end in text:
            summary = [start, "", f"Measured at `{head}`" + (" (with uncommitted changes)" if dirty_lines else "") + " by `bash 4_Firmware/ci/power-of-ten.sh`; every cell: `measures.md`.", ""]
            summary += rule_table(header, prod_rows, tool_rows, cpp)
            summary += ["", end]
            a = text.index(start)
            b = text.index(end) + len(end)
            text = text[:a] + "\n".join(summary) + text[b:]
        start, end = "<!-- power-of-ten:lints -->", "<!-- /power-of-ten:lints -->"
        if start in text and end in text:
            a = text.index(start)
            b = text.index(end) + len(end)
            text = text[:a] + "\n".join([start, ""] + lints_block + ["", end]) + text[b:]
        CARTE.write_text(text, encoding="utf-8")
    sys.stderr.write(f"power-of-ten: {rel(MEASURES)} written\n")


if __name__ == "__main__":
    main()
