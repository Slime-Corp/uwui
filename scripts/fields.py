#!/usr/bin/env python3
"""Refuses a new field in `Ui` or `Node`, the core's two shared structures, without its reason written.

    scripts/fields.py    compare the fields of both, in crates/uwui/src/tree.rs, with scripts/fields.txt

Every part of the interface reaches these two, so each took a field for what it alone reads, until nobody could hold them in their head.
What a part keeps goes in a structure of its own, or in the part. A field that must stand here has a line of its own in the list,
`Ui.name: why it is here and nowhere else`, which the review reads. Those of when the list came have no reason, and their number, which
the list says, may only fall. A field taken out has its line taken out too.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = Path("crates/uwui/src/tree.rs")
LISTED = Path("scripts/fields.txt")
STRUCTURES = ["Ui", "Node"]
# As rustfmt writes them, which scripts/check.sh holds: a field starts its line after four spaces, its type's next lines deeper.
FIELD = re.compile(r"^    (?:pub(?:\([^)]*\))? )?(?:r#)?(\w+): ", re.M)
COUNT = re.compile(r"^without a reason: (\d+)$")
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


def problems(found, listed):
    """What is wrong between the fields `found` in the code and the text of the list."""
    most, reasons = None, {}
    for line in listed.splitlines():
        if not line or line.startswith("#"):
            continue
        if count := COUNT.match(line):
            most = int(count[1])
        elif not (entry := LINE.match(line)):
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
    bare = sum(not reason for reason in reasons.values())
    if most is None:
        yield f"{LISTED} does not say how many fields are `without a reason: `"
    elif bare > most:
        yield f"{bare} fields of {LISTED} have no reason, more than {most}: write the new one's"
    elif bare < most:
        yield f"{bare} fields of {LISTED} have no reason, fewer than {most}: lower that number"


def main():
    if sys.argv[1:]:
        sys.exit(__doc__)
    said = list(problems(fields((ROOT / SOURCE).read_text(encoding="utf-8")), (ROOT / LISTED).read_text(encoding="utf-8")))
    if said:
        sys.exit("\n".join(said))


if __name__ == "__main__":
    main()
