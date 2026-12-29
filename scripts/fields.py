#!/usr/bin/env python3
"""Refuses a new field in `Ui` or `Node`, the core's two shared structures, without its reason written.

    scripts/fields.py <commit>    compare the fields of both, in crates/uwui/src/tree.rs, with scripts/fields.txt,
                                  and that list with what it was at <commit>, before the change

Every part of the interface reaches these two, so each took a field for what it alone reads, until nobody could hold them in their head.
What a part keeps goes in a structure of its own, or in the part. A field that must stand here has a line of its own in the list,
`Ui.name: why it is here and nowhere else`, which the review reads. Those of when the list came have no reason, and no
other may join them, a field renamed included. A field taken out has its line taken out too.
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = Path("crates/uwui/src/tree.rs")
LISTED = Path("scripts/fields.txt")
STRUCTURES = ["Ui", "Node"]
# As rustfmt writes them, which scripts/check.sh holds: a field starts its line after four spaces, its type's next lines deeper,
# all of it when it is long.
FIELD = re.compile(r"^    (?:pub(?:\([^)]*\))? )?(?:r#)?(\w+):\s", re.M)
LINE = re.compile(r"^(\w+\.\w+)(?:: *(.*))?$")


def fields(text):
    """The fields of each structure in the Rust source `text`, `Ui.name`, in their order."""
    found = []
    for structure in STRUCTURES:
        body = re.search(rf"^(?:pub(?:\([^)]*\))? )?struct {structure} \{{\n(.*?)^\}}", text, re.M | re.S)
        if not body or not FIELD.search(body[1]):
            sys.exit(f"the structure `{structure}` and its fields are not found in {SOURCE}: say in scripts/fields.py where they went")
        found += [f"{structure}.{name}" for name in FIELD.findall(body[1])]
    return found


def problems(found, listed, before):
    """What is wrong between the fields `found` in the code and the text of the list, which was `before`: None where it was not yet."""
    reasons = {}
    for line in listed.splitlines():
        if not line or line.startswith("#"):
            continue
        if not (entry := LINE.match(line)):
            yield f"{LISTED} has a line that is not `Ui.name: reason`: {line}"
        elif entry[1] in reasons:
            yield f"{LISTED} names `{entry[1]}` twice"
        else:
            reasons[entry[1]] = (entry[2] or "").strip()
    for name in found:
        if name not in reasons:
            yield (f"`{name}` is a new field of a structure that every part of the interface reaches: keep it in a structure of its part's own, "
                   f"or write in {LISTED} `{name}: why it is here and nowhere else`")
    for name in reasons:
        if name not in found:
            yield f"`{name}` is no field any more: take its line out of {LISTED}"
    if before is not None:
        for name, reason in reasons.items():
            if not reason and name not in before.splitlines():
                yield f"`{name}` has no reason in {LISTED}, and is not one of those that had none before: write why it is here and nowhere else"


def listed_at(commit):
    """The list as it was at `commit`; None where it was not yet."""
    def git(*arguments):
        return subprocess.run(["git", "-C", ROOT, *arguments], check=True, capture_output=True, encoding="utf-8").stdout
    if not git("ls-tree", commit, "--", LISTED.as_posix()):
        return None
    return git("show", f"{commit}:{LISTED.as_posix()}")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    listed = (ROOT / LISTED).read_text(encoding="utf-8")
    said = list(problems(fields((ROOT / SOURCE).read_text(encoding="utf-8")), listed, listed_at(sys.argv[1])))
    if said:
        sys.exit("\n".join(said))


if __name__ == "__main__":
    main()
