#!/usr/bin/env python3
"""Refuses a type of another crate in what `uwui` shows to programs, but the standard library's and those of `uwui-types`.

    RUSTC_BOOTSTRAP=1 cargo rustdoc -p uwui --lib -- -Zunstable-options --output-format json
    scripts/shown.py target/doc/uwui.json

What the core shows, its 1.0 promises: a type of its reader of KDL, of its text's or of its layout's library would tie its versions to that
crate's. rustdoc lists what is public, and its JSON, which stable Rust does not promise, names each type with its crate. The features left
off, what `unstable-agents` shows is not read (docs/rules/public.md).
"""

import json
import sys
from pathlib import Path

ALLOWED = {"alloc", "core", "std", "uwui_types"}


def named(part):
    """The numbers of the types and traits that a part of an item names: its own `id` beside a `path`, or a `source` for a `use`."""
    if isinstance(part, dict):
        if part.get("id") is not None and ("path" in part or "source" in part):
            yield part["id"]
        for value in part.values():
            yield from named(value)
    elif isinstance(part, list):
        for value in part:
            yield from named(value)


def written(item):
    """Whether a person wrote `item`: not what the compiler implements for every type, `Send` or `From<T> for T`."""
    how = item["inner"].get("impl")
    return not (how and (how["is_synthetic"] or how["blanket_impl"]))


def foreign(shown, allowed=ALLOWED):
    """The types of other crates than those `allowed`, `(where, the type)`, in rustdoc's JSON `shown`."""
    crates = {int(number): crate["name"] for number, crate in shown["external_crates"].items()}
    found = set()
    for item in shown["index"].values():
        if item["crate_id"] != 0 or not written(item):
            continue
        for number in named(item["inner"]):
            path = shown["paths"].get(str(number))
            if path and path["crate_id"] != 0 and crates[path["crate_id"]] not in allowed:
                place = item["span"] and f"{item['span']['filename']}:{item['span']['begin'][0]}"
                found.add((place or item["name"] or "an item", "::".join(path["path"])))
    return sorted(found)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    shown = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    # The core shows types of `uwui-types`: a JSON read wrongly would show none, and pass.
    if not foreign(shown, ALLOWED - {"uwui_types"}):
        sys.exit(f"{sys.argv[1]} shows no type of uwui-types: it is not read as this script reads it")
    if said := [f"{place} shows `{path}`" for place, path in foreign(shown)]:
        sys.exit("\n".join(said) + "\nthe core shows no type of another crate but uwui-types: keep it private, or give a type of its own")


if __name__ == "__main__":
    main()
