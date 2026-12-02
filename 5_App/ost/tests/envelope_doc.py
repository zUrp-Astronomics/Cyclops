#!/usr/bin/env python3
"""The documentation of the envelope between ostserver and its workers (the lot L5, L5.10, L5.11; the lot L6, L6.14), checked in
OST's tree as the series leaves it: each of the envelope's types of messages named, as code (`name`), on
the page that describes the envelope, in each of the five languages of OST's documentation; and the client's
`MR` with the table it reads again (upstream's !286, #257, in the base since d2a08f4b), on the page of the client's messages. Played by
bench.sh after the series is applied, before the build:

    python3 -I 5_App/ost/tests/envelope_doc.py OST_TREE

It reads only the envelope's pages (documentation/content/dev/dev-worker/_index.<language>.md), not the
whole of documentation/content/dev/, where `log` and `rest` already stand. The module event and the
order (an OST::ExtEvent) have no name of their own on the wire: each stands for its own field, `clientJson`
and `prpkey`. Exit status: 0 every type on every page, 1 a page or a type missing (each said), 2 a usage
error. Standard library only.
"""

import os
import sys

LANGUAGES = ("de", "en", "es", "fr", "it")
PAGE = os.path.join("documentation", "content", "dev", "dev-worker", "_index.{}.md")
# Criterion 1 of #531: the messages, the two fields of register it names, the module event, the order; the
# probe of a library (#533, L5.4, L5.11): its argument and its message; and the worker's heartbeat (#599, L6.8,
# L6.14): its message and the argument that gives its period.
TYPES = ("terminate", "rest", "restAnswer", "ready", "register", "listens", "reports", "log", "interModuleRequest",
         "requestDump", "dumpAnswer", "globalDatastoreGridQuery", "globalDatastoreGridAnswer", "otherModuleEvent",
         "clientJson", "prpkey", "--module-worker-probe", "description", "beat", "--module-worker-beat")
# The client's messages (upstream's !286, #257, in the base since d2a08f4b): MR, and the table whose descriptions it reads again.
CLIENT_PAGE = os.path.join("documentation", "content", "dev", "dev-client", "client-messages.{}.md")
CLIENT_NAMES = ("MR", "MODULELIBS")


def main(argv):
    if len(argv) != 2 or not os.path.isdir(argv[1]):
        print("usage: envelope_doc.py OST_TREE", file=sys.stderr)
        return 2
    missing = []
    for language in LANGUAGES:
        for page, names in ((PAGE, TYPES), (CLIENT_PAGE, CLIENT_NAMES)):
            path = os.path.join(argv[1], page.format(language))
            try:
                with open(path, encoding="utf-8") as f:
                    text = f.read()
            except OSError:
                missing.append(f"{page.format(language)}: no page")
                continue
            absent = [name for name in names if f"`{name}`" not in text]
            if absent:
                missing.append(f"{page.format(language)}: {', '.join(absent)} not named")
    for line in missing:
        print(f"envelope_doc: {line}", file=sys.stderr)
    if missing:
        return 1
    print(f"envelope_doc: the {len(TYPES)} types of the envelope named on its page, and {', '.join(CLIENT_NAMES)} on the "
          f"client's messages, in {', '.join(LANGUAGES)}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
