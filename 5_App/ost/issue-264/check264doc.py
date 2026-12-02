#!/usr/bin/env python3
"""The checks of OST #264's documentation patch (0002-*.patch): git and python3 alone, on the bundle
that upstream.txt names; nothing is built.

    check264doc.py --bundle FILE [--output FILE]

Applies the 0001 then the 0002 by `git am` on upstream.txt's commit and reads the pages of
documentation/content/dev/dev-module/ against the patched tree, then plays each check once on a
deliberately broken copy of the same pages (one family at a time, [selftest]): a check that does
not fail on what it is meant to catch is reported as a failure. Without --output, the output is
compared to the versioned check264doc-output.txt.

Exits 0 when everything passed, 1 otherwise. Standard library only.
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
OUTPUT = os.path.join(HERE, "check264doc-output.txt")
HUGO_OUTPUT = os.path.join(HERE, "check264doc-hugo.txt")
LANGS = ["fr", "en", "de", "es", "it"]
DOC_DIR = "documentation/content/dev/dev-module"
PLACEHOLDER = re.compile(r"mymodule", re.I)
FILE_EXT = (".cpp", ".h", ".json", ".qrc", ".txt", ".md", ".sh", ".py", ".so", ".ts", ".toml", ".html", ".js")
BASE_PROPERTIES = {"actions", "devices", "parms", "image", "imgparms", "signals", "server", "startup", "serveractions", "devicesactions"}
FORBIDDEN = re.compile(r"\b(cyclops|lots?|s[ée]ries?|serie|tickets?|lcars|fleet|workers?|isolation|survey|concepts\.md|section10|defects\.md|issue-264)\b", re.I)
# The word "lot" is common in prose in several languages' idioms; the forbidden list is about our
# project's words, so a wording that hits it is rewritten rather than whitelisted.

# Concept -> (page, its heading in the English version). Heading ranks are the same in every
# language (the structure check), so the section is found by its rank in each language.
CONCEPT_SECTIONS = {
    "Element types": ("properties", "Element types"),
    "permission": ("properties", "permission"),
    "directedit": ("properties", "directedit"),
    "autoupdate": ("properties", "autoupdate"),
    "Bool group rules": ("properties", "Bool group rules"),
    "LOV scopes": ("properties", "LOV scopes"),
    "Grids": ("data", "Grids"),
    "Profiles": ("data", "Profiles"),
    "Graphs": ("data", "Graphs"),
    "Inter-module communication": ("messages", "Inter-module communication"),
    "INDI specifics": ("indi", "INDI specifics"),
    "i18n logs": ("messages", "Translated logs"),
    "Module skeleton": ("skeleton", "The class and its entry point"),
    "Status and signals": ("skeleton", "Status and signals"),
    "Device and slave guards": ("indi", "Guards"),
    "Action buttons": ("events", "Action buttons"),
    "Images and previews": ("indi", "Images and previews"),
    "Life cycle": ("skeleton", "Life cycle"),
    "Dynamic properties": ("properties", "Dynamic properties"),
    "Enable and disable": ("properties", "Enable and disable"),
    "Progress": ("properties", "Progress"),
    "Icon clicks": ("events", "Icon clicks"),
    "Families": ("messages", "Families"),
}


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


def git(repo, *args):
    r = subprocess.run(["git", "-C", repo, *args], capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"git {' '.join(args)}: {r.stderr}")
    return r.stdout


# ---------------------------------------------------------------------------------------------
# The world a run reads: the pages, the patched tree, the commit of the 0002.

class World:
    def __init__(self):
        self.pages = {}       # (stem, lang) -> text
        self.tree = {}        # path -> text, every text file outside documentation/
        self.paths = []       # paths changed by the 0002
        self.body = ""        # commit message of the 0002
        self.words = set()    # identifiers found in the tree
        self.corpus = ""      # the text of the tree, for Class::function citations
        self.concepts = []    # (concept, [keys], [functions])
        self.dummy_json = {}
        self.dummy_cpp = ""
        self.dummy_h = ""
        self.all_paths = set()
        self.basenames = set()

    def clone(self):
        c = World()
        c.__dict__.update(self.__dict__)
        c.pages = dict(self.pages)
        c.paths = list(self.paths)
        return c


def load_tree(world, repo):
    files = git(repo, "ls-files").splitlines()
    world.all_paths = set(files)
    for p in files:
        world.basenames.add(os.path.basename(p))
        parts = p.split("/")
        for i in range(1, len(parts)):
            world.all_paths.add("/".join(parts[:i]) + "/")
    corpus = []
    for p in files:
        if p.startswith("documentation/"):
            continue
        try:
            with open(os.path.join(repo, p), encoding="utf-8") as f:
                text = f.read()
        except (UnicodeDecodeError, IsADirectoryError):
            continue
        world.tree[p] = text
        corpus.append(text)
    world.corpus = "\n".join(corpus)
    world.words = set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", world.corpus))
    world.dummy_json = json.loads(world.tree["src/modules/dummy/dummy.json"])
    world.dummy_cpp = world.tree["src/modules/dummy/dummy.cpp"]
    world.dummy_h = world.tree["src/modules/dummy/dummy.h"]
    for p in files:
        m = re.match(re.escape(DOC_DIR) + r"/(.+)\.(fr|en|de|es|it)\.md$", p)
        if m:
            with open(os.path.join(repo, p), encoding="utf-8") as f:
                world.pages[(m.group(1), m.group(2))] = f.read()


def load_concepts(world):
    table = open(os.path.join(HERE, "CONCEPTS.md"), encoding="utf-8").read()
    for row in table.splitlines():
        if row.startswith("| ") and not row.startswith("| Concept") and not row.startswith("|---"):
            cells = [c.strip() for c in row.strip().strip("|").split("|")]
            world.concepts.append((cells[0], re.findall(r"`([\w.]+)`", cells[1]), re.findall(r"`([\w:~]+)`", cells[2])))


# ---------------------------------------------------------------------------------------------
# Reading a page.

FENCE = re.compile(r"^```(\w*)\s*(\{[^}]*\})?\s*$")


def split_front(text):
    m = re.match(r"---\n(.*?)\n---\n", text, re.S)
    if not m:
        return {}, text
    front = {}
    for line in m.group(1).splitlines():
        if ":" in line:
            k, _, v = line.partition(":")
            front[k.strip()] = v.strip().strip('"')
    return front, text[m.end():]


def parse_body(body):
    """Ordered items of a page: ('h', rank, text), ('code', lang, attrs, lines), ('text', line)."""
    items = []
    lines = body.split("\n")
    i = 0
    while i < len(lines):
        line = lines[i]
        m = FENCE.match(line)
        if m:
            lang, attrs = m.group(1), m.group(2) or ""
            j = i + 1
            block = []
            while j < len(lines) and lines[j] != "```":
                block.append(lines[j])
                j += 1
            items.append(("code", lang, attrs, block))
            i = j + 1
            continue
        h = re.match(r"(#{1,6}) +(.*?)(?: +\{#[^}]*\})?\s*$", line)
        if h:
            items.append(("h", len(h.group(1)), h.group(2).strip()))
        else:
            items.append(("text", line))
        i += 1
    return items


def prose(items):
    return [it[1] for it in items if it[0] == "text" and it[1].strip()]


INLINE = re.compile(r"`([^`\n]+)`")


def spans(items):
    """Inline code spans of the page's text and headings, in order."""
    out = []
    for it in items:
        if it[0] == "text":
            out += INLINE.findall(it[1])
        elif it[0] == "h":
            out += INLINE.findall(it[2])
    return out


def section_spans(items, heading_index):
    """Spans from heading number `heading_index` (among headings) to the next heading of same or
    higher rank."""
    h_positions = [i for i, it in enumerate(items) if it[0] == "h"]
    start = h_positions[heading_index]
    rank = items[start][1]
    end = len(items)
    for p in h_positions[heading_index + 1:]:
        if items[p][1] <= rank:
            end = p
            break
    return spans(items[start:end])


# ---------------------------------------------------------------------------------------------
# The checks. Each takes a World and returns (ok, detail).

def stems(world):
    return sorted({s for s, _ in world.pages})


def check_patch_paths(world):
    bad = [p for p in world.paths if not p.startswith(DOC_DIR + "/")]
    return world.paths and not bad, f"the 0002 only touches {DOC_DIR}/ ({len(world.paths)} files): {bad or 'none other'}"


def check_changelog(world):
    ok = bool(re.search(r"^Changelog: \w+", world.body, re.M))
    return ok, "the 0002 has a Changelog: trailer"


def check_notice(world):
    bad = [k for k, t in world.pages.items() if k[0] == "_index" and re.search(r"notice|obsol|Veraltete|obsolet", t, re.I)]
    return not bad, f"the notice is gone from the _index pages: {sorted(bad) or 'yes'}"


def check_languages(world):
    missing = [(s, l) for s in stems(world) for l in LANGS if (s, l) not in world.pages]
    return not missing and len(stems(world)) >= 2, f"each of the {len(stems(world))} pages exists in {', '.join(LANGS)}: missing {missing or 'none'}"


def check_front(world):
    bad = []
    for (s, l), t in world.pages.items():
        front, _ = split_front(t)
        if not front.get("title") or not front.get("weight") or not front.get("description"):
            bad.append(("no title/weight/description", s, l))
    for s in stems(world):
        weights = {split_front(world.pages[(s, l)])[0].get("weight") for l in LANGS if (s, l) in world.pages}
        if len(weights) > 1:
            bad.append(("weights differ", s, sorted(map(str, weights))))
    return not bad, f"front matter title/weight/description, same weight across languages: {bad or 'yes'}"


def skeleton(items):
    return [("h", it[1]) if it[0] == "h" else "code" for it in items if it[0] in ("h", "code")]


def check_structure(world):
    bad = []
    for s in stems(world):
        ref = skeleton(parse_body(split_front(world.pages[(s, "en")])[1])) if (s, "en") in world.pages else None
        if ref is None:
            continue
        for l in LANGS:
            if (s, l) not in world.pages:
                continue
            sk = skeleton(parse_body(split_front(world.pages[(s, l)])[1]))
            if sk != ref:
                bad.append((s, l, f"{len(sk)} items vs {len(ref)}"))
    return not bad, f"each page has the same headings at the same levels and the same code blocks at the same rank in every language: {bad or 'yes'}"


def code_blocks(text):
    return [it for it in parse_body(split_front(text)[1]) if it[0] == "code"]


def check_code_identical(world):
    bad = []
    for s in stems(world):
        if (s, "en") not in world.pages:
            continue
        ref = code_blocks(world.pages[(s, "en")])
        for l in LANGS:
            if (s, l) not in world.pages:
                continue
            if code_blocks(world.pages[(s, l)]) != ref:
                bad.append((s, l))
    return not bad, f"the code blocks are identical in every language: {bad or 'yes'}"


def check_translated(world):
    bad = []
    for s in stems(world):
        if (s, "en") not in world.pages:
            continue
        ref = prose(parse_body(split_front(world.pages[(s, "en")])[1]))
        for l in LANGS:
            if l == "en" or (s, l) not in world.pages:
                continue
            other = prose(parse_body(split_front(world.pages[(s, l)])[1]))
            same = sum(1 for a, b in zip(ref, other) if a == b)
            n = max(len(ref), len(other), 1)
            # Lines that are only inline code and punctuation, and list markers (table separators,
            # shortcode lines) may repeat from English: they carry nothing to translate.
            trivial = sum(1 for a in ref if not re.sub(r"`[^`]*`|[|\-:\s{}%<>./]|\{\{.*?\}\}", "", a))
            if same - trivial > max(1, 0.1 * n):
                bad.append((s, l, f"{same}/{n} lines identical to English"))
    return not bad, f"no version is a copy of the English one: {bad or 'yes'}"


def check_extracts(world):
    bad = []
    count = 0
    for (s, l), t in world.pages.items():
        for it in parse_body(split_front(t)[1]):
            if it[0] != "code":
                continue
            m = re.search(r'title="([^"]+)"', it[2])
            if not m:
                continue
            count += 1
            path = m.group(1)
            if path not in world.tree:
                bad.append((s, l, path, "no such file"))
                continue
            source = [line.strip() for line in world.tree[path].split("\n")]
            block = [line.strip() for line in it[3]]
            if not any(source[i:i + len(block)] == block for i in range(len(source) - len(block) + 1)):
                bad.append((s, l, path, block[0][:40]))
    return not bad and count > 0, f"each titled code block ({count} across languages) is found as is, modulo the lines' indentation, in the file it names: {bad or 'all'}"


def names(world, kind):
    """Returns the invented names of a kind, over every span of every page, and how many were read."""
    bad = []
    seen = 0
    props = world.dummy_json["p"]
    for (s, l), t in world.pages.items():
        items = parse_body(split_front(t)[1])
        tokens = list(spans(items))
        for it in items:
            if it[0] == "code" and not re.search(r'title="', it[2]) and it[1] in ("cpp", "cmake", "json"):
                tokens += [w for w in re.findall(r"[A-Za-z_][A-Za-z0-9_]*", "\n".join(it[3]))]
        for tok in tokens:
            if "<" in tok or ">" in tok or PLACEHOLDER.search(tok):
                continue
            if tok.startswith("{"):
                continue
            is_path = "/" in tok and not re.search(r"\s", tok)
            is_file = re.match(r"^[\w.+-]+$", tok) and tok.endswith(FILE_EXT) and not tok.startswith(".")
            is_prop = re.match(r"^[A-Za-z_]\w*\.[A-Za-z_]\w*$", tok) and not tok.endswith(FILE_EXT)
            is_cls = "::" in tok and re.match(r"^~?\w+::~?\w+$", tok)
            if kind == "paths":
                if is_path:
                    seen += 1
                    if tok not in world.all_paths and tok.rstrip("/") + "/" not in world.all_paths:
                        bad.append(tok)
                elif is_file:
                    seen += 1
                    if tok not in world.basenames:
                        bad.append(tok)
            elif kind == "properties" and is_prop:
                prop, _, elt = tok.partition(".")
                if prop in props:
                    seen += 1
                    if elt not in props[prop]["e"]:
                        bad.append(tok)
                elif prop in BASE_PROPERTIES:
                    seen += 1
                    if elt not in world.words:
                        bad.append(tok)
            elif kind == "functions" and is_cls:
                cls, _, fn = tok.partition("::")
                seen += 1
                if cls == "Dummy" or cls == "~Dummy":
                    if not re.search(r"\bDummy::" + re.escape(fn) + r"\s*\(", world.dummy_cpp) and not re.search(r"\b" + re.escape(fn.lstrip("~")) + r"\s*\(", world.dummy_h):
                        bad.append(tok)
                elif tok not in world.corpus:
                    bad.append(tok)
            elif kind == "words" and is_prop and tok.partition(".")[0] not in props and tok.partition(".")[0] not in BASE_PROPERTIES:
                for w in tok.split("."):
                    seen += 1
                    if w not in world.words:
                        bad.append(w)
            elif kind == "words" and not is_path and not is_file and not is_prop and not is_cls:
                if re.match(r"^[0-9a-f]{8,}$", tok):  # a commit id
                    continue
                for w in re.findall(r"[A-Za-z_][A-Za-z0-9_]*", tok):
                    if len(w) < 2:
                        continue
                    seen += 1
                    if tok.endswith("*") and tok.rstrip("*").endswith(w):
                        if not any(x.startswith(w) for x in world.words):
                            bad.append(tok)
                    elif w not in world.words:
                        bad.append(w)
    return sorted(set(bad)), seen


def check_names(kind):
    def run(world):
        bad, seen = names(world, kind)
        ok = not bad and seen > 0
        return ok, f"every {dict(properties='property or element', functions='function', paths='path', words='other name')[kind]} cited in the pages exists in the patched tree ({seen} citations): {bad or 'all'}"
    return run


def check_concepts(world):
    bad = []
    missing_rows = [c for c in CONCEPT_SECTIONS if c not in {r[0] for r in world.concepts}]
    for concept, keys, funcs in world.concepts:
        if concept not in CONCEPT_SECTIONS:
            bad.append((concept, "no section mapped"))
            continue
        page, heading = CONCEPT_SECTIONS[concept]
        en_items = parse_body(split_front(world.pages[(page, "en")])[1])
        hs = [it for it in en_items if it[0] == "h"]
        rank = next((i for i, h in enumerate(hs) if h[2].strip("`") == heading or h[2] == heading), None)
        if rank is None:
            bad.append((concept, "no heading " + heading))
            continue
        for lang in LANGS:
            if (page, lang) not in world.pages:
                continue
            items = parse_body(split_front(world.pages[(page, lang)])[1])
            if rank >= len([it for it in items if it[0] == "h"]):
                bad.append((concept, lang, "headings"))
                continue
            found = set(section_spans(items, rank))
            for key in keys + funcs:
                if key not in found:
                    bad.append((concept, lang, key))
    return not bad and not missing_rows, f"each of the {len(world.concepts)} concepts of CONCEPTS.md has its section with its keys and functions cited, in every language: {bad[:5] or 'all'}{' ...' if len(bad) > 5 else ''}"


def check_vocabulary(world):
    bad = []
    for (s, l), t in world.pages.items():
        without_code = re.sub(r"```.*?```", "", t, flags=re.S)
        for m in FORBIDDEN.finditer(without_code):
            bad.append((s, l, m.group(0)))
    bad += [("commit message", m.group(0)) for m in FORBIDDEN.finditer(world.body)]
    return not bad, f"no vocabulary of our project, no file of issue-264, no workers: {bad or 'none'}"


def check_criterion_sections(world):
    """The points the brief wants said (criteria 6 and 8), as a presence check: the rest is reading."""
    bad = []
    want = {
        "new-module": ["add_library", "target_link_libraries", "target_compile_definitions", "OST_RUNTIME_TARGETS"],
        "pitfalls": ["onExternalEvent", "getProperty", "setStateEvent", "signals"],
    }
    for page, tokens in want.items():
        for lang in LANGS:
            if (page, lang) not in world.pages:
                continue
            found = set(spans(parse_body(split_front(world.pages[(page, lang)])[1])))
            bad += [(page, lang, t) for t in tokens if t not in found]
    return not bad, f"the new-module and pitfalls pages name what they must: {bad or 'all'}"


def check_hugo(text, sha, n_pages):
    ok = f"sha256={sha}" in text and re.search(r"^# hugo: hugo v", text, re.M) and re.search(r"^# run: \d+", text, re.M) \
        and all(re.search(rf"^# dev-module pages {l}: {n_pages}$", text, re.M) for l in LANGS)
    return bool(ok), f"check264doc-hugo.txt names the 0002's fingerprint, a runner run, and {n_pages} pages of dev-module per language"


def corrupted_patch(path, out):
    """A copy of the patch with one removed line altered: git am must refuse it."""
    lines = open(path, encoding="utf-8").read().split("\n")
    i = next(n for n, l in enumerate(lines) if l.startswith("-") and not l.startswith("---"))
    lines[i] += "x"
    with open(out, "w", encoding="utf-8") as f:
        f.write("\n".join(lines))


CHECKS = [
    ("patch-paths", check_patch_paths),
    ("changelog", check_changelog),
    ("notice", check_notice),
    ("languages", check_languages),
    ("front-matter", check_front),
    ("structure", check_structure),
    ("code-identical", check_code_identical),
    ("translated", check_translated),
    ("extracts", check_extracts),
    ("properties", check_names("properties")),
    ("functions", check_names("functions")),
    ("paths", check_names("paths")),
    ("words", check_names("words")),
    ("concepts", check_concepts),
    ("vocabulary", check_vocabulary),
    ("mentions", check_criterion_sections),
]


# ---------------------------------------------------------------------------------------------
# Self-test: one deliberate fault per family; each must make its check fail.

def edit(world, page, lang, old, new):
    t = world.pages[(page, lang)]
    assert old in t, (page, lang, old)
    world.pages[(page, lang)] = t.replace(old, new, 1)


MUTATIONS = {
    "patch-paths": lambda w: w.paths.append("src/modules/dummy/dummy.cpp"),
    "changelog": lambda w: setattr(w, "body", "No trailer here."),
    "notice": lambda w: w.pages.__setitem__(("_index", "de"), w.pages[("_index", "de")] + "\n{{% notice style=\"warning\" %}}Veraltet{{% /notice %}}\n"),
    "languages": lambda w: w.pages.pop(("data", "fr")),
    "front-matter": lambda w: w.pages.__setitem__(("data", "it"), re.sub(r"\nweight: .*?\n", "\n", w.pages[("data", "it")], count=1)),
    "structure": lambda w: w.pages.__setitem__(("data", "de"), w.pages[("data", "de")] + "\n## Ein neuer Titel\n"),
    "code-identical": lambda w: edit(w, "events", "es", "recordThread(\"event\");", "recordThread(\"evento\");"),
    "translated": lambda w: w.pages.__setitem__(("indi", "it"), w.pages[("indi", "en")]),
    "extracts": lambda w: [w.pages.__setitem__(k, w.pages[k].replace("getEltInt(\"directresult\", \"alone\")->setValue(getInt(\"direct\", \"alone\"), false);", "getEltInt(\"directresult\", \"alone\")->setValue(getInt(\"direct\", \"alone\"), true);")) for k in list(w.pages) if k[0] == "properties"],
    "properties": lambda w: edit(w, "properties", "en", "`permwo`", "`permrw.nosuchelement`"),
    "functions": [lambda w: edit(w, "events", "en", "`Dummy::startJob`", "`Dummy::startJobNope`"),
                  lambda w: edit(w, "events", "en", "`Dummy::startJob`", "`Basemodule::startJob`")],
    "paths": lambda w: edit(w, "new-module", "en", "`src/modules/dummy/`", "`src/modules/nosuchmodule/`"),
    "words": [lambda w: edit(w, "events", "en", "`onExternalEvent`", "`onExternalEventNope`"),
              lambda w: edit(w, "events", "en", "`onExternalEvent`", "`nosuchprop.elt`")],
    "concepts": lambda w: edit(w, "data", "en", "`graphsxy`", "`graphsxz`"),
    "vocabulary": [lambda w: edit(w, "indi", "es", "INDI", "cyclops INDI"),
                   lambda w: edit(w, "indi", "en", "INDI", "workers INDI")],
    "mentions": lambda w: w.pages.__setitem__(("pitfalls", "en"), w.pages[("pitfalls", "en")].replace("`setStateEvent`", "a function")),
}


def selftest(world):
    """Prints one line per family; returns the number of families that did not bite."""
    failed = 0
    checks = dict(CHECKS)
    for family, check in CHECKS:
        if family not in MUTATIONS:
            print_line(f"[selftest] FAILED {family}: no mutation written")
            failed += 1
            continue
        mutations = MUTATIONS[family] if isinstance(MUTATIONS[family], list) else [MUTATIONS[family]]
        for n, mutate in enumerate(mutations, 1):
            w = world.clone()
            mutate(w)
            ok, detail = check(w)
            name = family if len(mutations) == 1 else f"{family}#{n}"
            if ok:
                print_line(f"[selftest] FAILED {name}: the broken copy passes: {detail}")
                failed += 1
            else:
                print_line(f"[selftest] ok {name}: fails on its broken copy")
    return failed


# ---------------------------------------------------------------------------------------------

LINES = []


def print_line(line):
    print(line)
    LINES.append(line)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bundle", required=True)
    parser.add_argument("--output")
    args = parser.parse_args()

    commit = pin("commit")
    p1 = next(os.path.join(HERE, f) for f in sorted(os.listdir(HERE)) if re.match(r"0001-.*\.patch$", f))
    p2 = next(os.path.join(HERE, f) for f in sorted(os.listdir(HERE)) if re.match(r"0002-.*\.patch$", f))
    failed = 0
    print_line(f"# patch {os.path.basename(p1)}: sha256={sha256(p1)}")
    print_line(f"# patch {os.path.basename(p2)}: sha256={sha256(p2)}")

    with tempfile.TemporaryDirectory() as tmp:
        repo = os.path.join(tmp, "ost")
        os.makedirs(repo)
        git(repo, "init", "-q")
        git(repo, "fetch", "-q", args.bundle, commit)
        if sha256(args.bundle) != pin("bundle_sha256"):
            print_line(f"[doc] FAILED the bundle's SHA-256 is not upstream.txt's")
            failed += 1
        git(repo, "checkout", "-q", "--detach", commit)
        env = dict(os.environ, GIT_AUTHOR_NAME="c", GIT_AUTHOR_EMAIL="c@l", GIT_COMMITTER_NAME="c", GIT_COMMITTER_EMAIL="c@l")
        r = subprocess.run(["git", "-C", repo, "am", "-q", p1, p2], capture_output=True, text=True, env=env)
        print_line(f"[doc] {'ok' if r.returncode == 0 else 'FAILED'} application: 0001 then 0002 apply by git am on {commit[:8]}")
        if r.returncode != 0:
            print(r.stderr)
            return 1
        # The application check, on a broken copy of the 0002.
        bad_patch = os.path.join(tmp, "broken.patch")
        corrupted_patch(p2, bad_patch)
        git(repo, "checkout", "-q", "--detach", commit)
        r_bad = subprocess.run(["git", "-C", repo, "am", "-q", p1, bad_patch], capture_output=True, text=True, env=env)
        subprocess.run(["git", "-C", repo, "am", "--abort"], capture_output=True, text=True, env=env)
        git(repo, "reset", "-q", "--hard", commit)
        r = subprocess.run(["git", "-C", repo, "am", "-q", p1, p2], capture_output=True, text=True, env=env)
        if r.returncode != 0:
            print(r.stderr)
            return 1
        world = World()
        load_tree(world, repo)
        load_concepts(world)
        world.paths = git(repo, "diff", "--name-only", "HEAD^", "HEAD").splitlines()
        world.body = git(repo, "log", "-1", "--format=%B")

    for family, check in CHECKS:
        ok, detail = check(world)
        print_line(f"[doc] {'ok' if ok else 'FAILED'} {family}: {detail}")
        failed += 0 if ok else 1

    failed += selftest(world)
    if r_bad.returncode != 0:
        print_line("[selftest] ok application: git am refuses a broken copy of the 0002")
    else:
        print_line("[selftest] FAILED application: a broken copy of the 0002 applies")
        failed += 1

    if os.path.exists(HUGO_OUTPUT):
        hugo = open(HUGO_OUTPUT, encoding="utf-8").read()
        ok, detail = check_hugo(hugo, sha256(p2), len(stems(world)))
        print_line(f"[doc] {'ok' if ok else 'FAILED'} hugo-output: {detail}")
        failed += 0 if ok else 1
        broken, _ = check_hugo(hugo.replace(sha256(p2), "0" * 64), sha256(p2), len(stems(world)))
        if broken:
            print_line("[selftest] FAILED hugo-output: another patch's fingerprint passes")
            failed += 1
        else:
            print_line("[selftest] ok hugo-output: fails on another patch's fingerprint")
    else:
        print_line("[doc] FAILED hugo-output: check264doc-hugo.txt is not in the delivery")
        failed += 1

    print_line("[doc] every check passed" if not failed else f"[doc] {failed} check(s) FAILED")

    text = "\n".join(LINES) + "\n"
    if args.output:
        with open(args.output, "w", encoding="utf-8") as f:
            f.write(text)
    elif os.path.exists(OUTPUT):
        versioned = open(OUTPUT, encoding="utf-8").read()
        if versioned != text:
            print("[doc] FAILED the output differs from the versioned check264doc-output.txt")
            return 1
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
