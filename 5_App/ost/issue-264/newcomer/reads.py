#!/usr/bin/env python3
"""The files a newcomer agent read, from its trace (the stream-json of run-tour.sh): every Read, Grep
and Glob with its path, every Bash command verbatim. A path outside the tree the agent was given
(/home/dev/ost) is reported and makes the exit status 1; a Bash command naming a path outside it,
too. Standard library only.

    reads.py --tree DIR TRACE.jsonl [TRACE2.jsonl ...]

DIR is a copy of the tree the agent was given: the files its Bash commands name (cat, sed, grep on a
file, a for loop over names) are listed by checking each word of a command against DIR, relative to
the tree's root and to the directories the commands `cd` into. Best effort: a glob or a name made by
the shell is not resolved; the commands are listed verbatim beside it.
"""

import argparse
import json
import os
import re
import sys

TREE = "/home/dev/ost"
# The directories that are not "reading elsewhere": the system's own, for tools the agent runs.
ALLOWED_PREFIX = (TREE,)
SYSTEM = ("/usr/", "/bin/", "/lib", "/dev/null", "/proc/self", "/tmp/")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tree", required=True)
    parser.add_argument("traces", nargs="+")
    args = parser.parse_args()
    reads, greps, globs, bashes, bad = [], [], [], [], []
    bash_files = set()
    cwds = [""]
    for path in args.traces:
        with open(path, encoding="utf-8") as f:
            for line in f:
                try:
                    event = json.loads(line)
                except ValueError:
                    continue
                if event.get("type") != "assistant":
                    continue
                for block in event.get("message", {}).get("content") or []:
                    if block.get("type") != "tool_use":
                        continue
                    name, inp = block.get("name"), block.get("input") or {}
                    if name == "Read":
                        p = inp.get("file_path", "")
                        reads.append(p)
                        if not p.startswith(ALLOWED_PREFIX):
                            bad.append(f"Read {p}")
                    elif name == "Grep":
                        p = inp.get("path") or "."
                        greps.append(f"{inp.get('pattern')!r} in {p} ({inp.get('glob') or '*'})")
                        if p.startswith("/") and not p.startswith(ALLOWED_PREFIX):
                            bad.append(f"Grep {p}")
                    elif name == "Glob":
                        p = inp.get("path") or "."
                        globs.append(f"{inp.get('pattern')!r} in {p}")
                        if p.startswith("/") and not p.startswith(ALLOWED_PREFIX):
                            bad.append(f"Glob {p}")
                    elif name == "Bash":
                        c = inp.get("command", "")
                        bashes.append(c.replace("\n", "\\n"))
                        for d in re.findall(r"\bcd\s+([^\s;&|]+)", c):
                            if d.startswith(TREE):
                                d = d[len(TREE):].lstrip("/")
                            elif d.startswith("/"):
                                continue
                            if d not in cwds:
                                cwds.append(d)
                        for word in re.split(r"[\s;&|()<>=\"']+", c):
                            if word.startswith(TREE):
                                word = word[len(TREE):].lstrip("/")
                            if not word or word.startswith(("-", "$", "/")):
                                continue
                            for cwd in cwds:
                                rel_path = os.path.normpath(os.path.join(cwd, word))
                                if os.path.isfile(os.path.join(args.tree, rel_path)):
                                    bash_files.add(rel_path)
                                    break
                        # Quoted text is mostly grep and awk patterns: only a path under a real
                        # root counts there. Unquoted, any absolute path counts.
                        # A here-document is what the agent wrote, not something read.
                        no_heredoc = re.sub(r"<<-?\s*['\"]?(\w+)['\"]?.*?\n\1\b", " ", c, flags=re.S)
                        bare = re.sub(r"'[^']*'|\"[^\"]*\"", " ", no_heredoc)
                        paths = re.findall(r"(?<![\w.$-])/[A-Za-z0-9_.][A-Za-z0-9_./-]*", bare)
                        paths += [m for m in re.findall(r"/(?:home|root|etc|opt|mnt|srv|var)(?:/[A-Za-z0-9_.-]+)+", c)]
                        for m in paths:
                            if not m.startswith(ALLOWED_PREFIX) and not m.startswith(SYSTEM):
                                bad.append(f"Bash path {m}: {c[:100]}")

    def rel(p):
        return p[len(TREE) + 1:] if p.startswith(TREE + "/") else p

    print(f"# files read ({len(sorted(set(reads)))} distinct, {len(reads)} Read calls)")
    for p in sorted({rel(p) for p in reads}):
        print(p)
    print(f"# files named in Bash commands ({len(bash_files)})")
    for p in sorted(bash_files):
        print(p)
    print(f"# greps ({len(greps)})")
    for g in sorted(set(greps)):
        print(g)
    print(f"# globs ({len(globs)})")
    for g in sorted(set(globs)):
        print(g)
    print(f"# bash commands ({len(bashes)})")
    for b in bashes:
        print(b)
    print(f"# outside the tree ({len(bad)}):")
    for b in bad:
        print(b)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
