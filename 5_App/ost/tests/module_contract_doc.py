#!/usr/bin/env python3
"""The contract of a module (the lot L5, L5.12), checked in OST's tree as the series leaves it: every public
or protected member of the four classes a module derives from - Basemodule and IndiModule, and the two
Basemodule derives from, DBManager and Datastore - classified on the contract's page, in each of the five
languages of OST's documentation; and the core and its tools named there (the lot L11, L11.10). Played by
bench.sh after the series is applied, before the build:

    python3 -I 5_App/ost/tests/module_contract_doc.py OST_TREE

The members are read from the four headers as the series leaves them (libs/datastore.h, libs/dbmanager.h,
libs/basemodule.h, libs/indimodule.h): a patch that adds one there and does not classify it turns this test
red. Each class gives at least its floor of members (FLOORS, its count as the series leaves it): a parser that
reads fewer, or none, turns it red too, instead of finding every member it read classified; a patch that
removes members from a header lowers the floor in the same change, on purpose. A member is its class and its name: the overloads of a name are one member, a constructor is the
class's name, a destructor `~` and the class's name, a Qt signal or slot a member as Qt declares it (public
or protected). What the classes inherit from libindi (INDI::BaseClient) and Qt (QObject) is not OST's and is
not classified; IndiModule's own overrides of BaseClient, declared in indimodule.h, are.

Of the documentation, it reads only the contract's page (documentation/content/dev/dev-module/contract.
<language>.md), not the guide beside it, which already names members of Basemodule. A member is classified
when it is named, as code (`name` or `name()`), in the first cell of a row of a table of that page whose
second cell names its class as code and whose third cell is a status of the page's language (API, or
internal). The page also links the envelope's page (dev-worker/), and names as code the core's two libraries
and the tools' (CORE_AND_TOOLS): what is the core, which library provides the tools and which one a module
links to call a tool itself (#604). Exit status: 0 every member classified on every page, 1 a page, a member,
a floor, the link or a library's name missing (each said), 2 a usage error or a header that cannot be read.
Standard library only.
"""

import os
import re
import sys

LANGUAGES = ("de", "en", "es", "fr", "it")
PAGE = os.path.join("documentation", "content", "dev", "dev-module", "contract.{}.md")
HEADERS = (("libs/datastore.h", "Datastore"), ("libs/dbmanager.h", "DBManager"),
           ("libs/basemodule.h", "Basemodule"), ("libs/indimodule.h", "IndiModule"))
# The two statuses, as each page writes them.
STATUSES = {
    "de": ("API", "intern"),
    "en": ("API", "internal"),
    "es": ("API", "interno"),
    "fr": ("API", "interne"),
    "it": ("API", "interno"),
}
# The envelope's page, which the contract links instead of repeating it (criterion 6 of #600).
WORKER_PAGE = "dev-worker/_index."
# The fewest members each class gives (O-094): its count as the series leaves it.
FLOORS = {"Datastore": 42, "DBManager": 23, "Basemodule": 60, "IndiModule": 87}
# The core's two libraries and the tools' (the lot L11, L11.8 to L11.10), each named as code on the page.
CORE_AND_TOOLS = ("libostbasemodule.so", "libostindimodule.so", "libosttools.so")

ACCESS = re.compile(r"\b(public|protected|private)\s*(?:slots|Q_SLOTS)?\s*:(?!:)|\b(signals|Q_SIGNALS)\s*:(?!:)")
IDENTIFIER = re.compile(r"~?[A-Za-z_][A-Za-z0-9_]*")


def strip_comments(text):
    """The text without its comments; string literals kept, each reduced to an empty one."""
    out = []
    i = 0
    while i < len(text):
        if text.startswith("//", i):
            end = text.find("\n", i)
            i = len(text) if end < 0 else end
        elif text.startswith("/*", i):
            end = text.find("*/", i + 2)
            i = len(text) if end < 0 else end + 2
            out.append(" ")
        elif text[i] in "\"'":
            quote = text[i]
            i += 1
            while i < len(text) and text[i] != quote:
                i += 2 if text[i] == "\\" else 1
            i += 1
            out.append(quote * 2)
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def matching(text, i, opening, closing):
    """The index just past the bracket that closes the one at i."""
    depth = 0
    while i < len(text):
        if text[i] == opening:
            depth += 1
        elif text[i] == closing:
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    raise ValueError(f"no closing {closing}")


def declared_name(declaration):
    """The name a declaration of a class's body declares, or None (a friend, a typedef, nothing)."""
    declaration = re.sub(r"\bQ_OBJECT\b", " ", declaration).strip()
    if not declaration or re.match(r"(friend|typedef|using|enum|struct|class)\b", declaration):
        return None
    paren = declaration.find("(")
    head = declaration[:paren] if paren >= 0 else re.split(r"[=\[]", declaration)[0]
    names = IDENTIFIER.findall(head)
    return names[-1] if names else None


def members(path, cls):
    """The names of the public and protected members of the class `cls`, as its header declares them."""
    with open(path, encoding="utf-8") as f:
        text = strip_comments(f.read())
    start = re.search(r"\bclass\s+" + cls + r"\b[^;{]*\{", text)
    if not start:
        raise ValueError(f"{path}: no class {cls}")
    body = text[start.end() - 1:matching(text, start.end() - 1, "{", "}")][1:-1]
    found = set()
    access = "private"
    declaration = ""
    i = 0
    while i < len(body):
        label = ACCESS.match(body, i)
        if label and not declaration.strip():
            access = "public" if label.group(2) else label.group(1)
            i = label.end()
            continue
        c = body[i]
        if c == "{":
            end = matching(body, i, "{", "}")
            if "(" in declaration:
                # A function's body: the declaration ends with it.
                name = declared_name(declaration)
                if name and access != "private":
                    found.add(name)
                declaration = ""
            else:
                declaration += body[i:end]
            i = end
            continue
        if c == "(":
            end = matching(body, i, "(", ")")
            declaration += body[i:end]
            i = end
            continue
        if c == ";":
            name = declared_name(declaration)
            if name and access != "private":
                found.add(name)
            declaration = ""
            i += 1
            continue
        if c.isalpha() or c == "_":
            word = IDENTIFIER.match(body, i)
            if word.group(0) == "Q_OBJECT" and not declaration.strip():
                i = word.end()
                continue
            declaration += word.group(0)
            i = word.end()
            continue
        declaration += c
        i += 1
    return found


def classified(text, statuses):
    """The (class, name) pairs a page classifies: the rows of its tables whose third cell is a status."""
    pairs = set()
    for line in text.splitlines():
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if not line.lstrip().startswith("|") or len(cells) < 3:
            continue
        status = cells[2].strip("* ")
        if status not in statuses:
            continue
        names = [n[:-2] if n.endswith("()") else n for n in re.findall(r"`([^`]+)`", cells[0])]
        classes = re.findall(r"`([^`]+)`", cells[1])
        pairs.update((cls, name) for cls in classes for name in names)
    return pairs


def main(argv):
    if len(argv) != 2 or not os.path.isdir(argv[1]):
        print("usage: module_contract_doc.py OST_TREE", file=sys.stderr)
        return 2
    expected = set()
    missing = []
    for header, cls in HEADERS:
        try:
            found = members(os.path.join(argv[1], header), cls)
        except (OSError, ValueError) as error:
            print(f"module_contract_doc: {header}: {error}", file=sys.stderr)
            return 2
        if len(found) < FLOORS[cls]:
            missing.append(f"{header}: {len(found)} members of {cls} read, fewer than its floor, {FLOORS[cls]}")
        expected.update((cls, name) for name in found)
    for language in LANGUAGES:
        path = os.path.join(argv[1], PAGE.format(language))
        try:
            with open(path, encoding="utf-8") as f:
                text = f.read()
        except OSError:
            missing.append(f"{PAGE.format(language)}: no page")
            continue
        absent = sorted(expected - classified(text, STATUSES[language]))
        if absent:
            missing.append(f"{PAGE.format(language)}: not classified: "
                           + ", ".join(f"{cls}::{name}" for cls, name in absent))
        if WORKER_PAGE not in text:
            missing.append(f"{PAGE.format(language)}: no link to the envelope's page (dev-worker/)")
        absent = [name for name in CORE_AND_TOOLS if f"`{name}`" not in text]
        if absent:
            missing.append(f"{PAGE.format(language)}: {', '.join(absent)} not named")
    for line in missing:
        print(f"module_contract_doc: {line}", file=sys.stderr)
    if missing:
        return 1
    print(f"module_contract_doc: the {len(expected)} public and protected members of "
          f"{', '.join(cls for _, cls in HEADERS)} classified on the contract's page, and "
          f"{', '.join(CORE_AND_TOOLS)} named there, in {', '.join(LANGUAGES)}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
