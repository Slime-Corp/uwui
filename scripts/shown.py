#!/usr/bin/env python3
"""Refuses a type of another crate in what a crate shows to programs, but the standard library's and those of the crates named; uwui's own derives pass.

    RUSTC_BOOTSTRAP=1 cargo rustdoc -p uwui --lib -- -Zunstable-options --output-format json
    scripts/shown.py target/doc/uwui.json uwui_types

What the core shows, its 1.0 promises: a type of its reader of KDL, of its text's or of its layout's library would tie its versions to that
crate's. What `uwui-accesskit` shows of AccessKit's, a program would break on as uwui's own bridge to screen readers takes its place. rustdoc lists what is public, and its JSON, which stable Rust does not promise, names each type with its crate. The features left
off, what `unstable-agents` shows is not read (docs/rules/public.md).
"""

import json
import sys
from pathlib import Path

STANDARD = {"alloc", "core", "std"}

# The crate of uwui's own derives. Rust has them written in a crate apart; what they are named and how they are written is the
# contract of the crate that gives them again, whose own items alone their code names. Its derives pass, and nothing else of it.
DERIVES = "uwui_macros"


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


def foreign(shown, allowed):
    """The types of other crates than those `allowed`, `(where, the type)`, in rustdoc's JSON `shown`."""
    crates = {int(number): crate["name"] for number, crate in shown["external_crates"].items()}
    found = set()
    for item in shown["index"].values():
        if item["crate_id"] != 0 or not written(item):
            continue
        place = item["span"] and f"{item['span']['filename']}:{item['span']['begin'][0]}"
        # `pub extern crate`, which names a crate without a number: it gives all that the crate shows. Under
        # another name, that one is `name`, and the crate's `rename`.
        if given := item["inner"].get("extern_crate"):
            crate = given["rename"] or given["name"]
            if crate not in allowed:
                found.add((place or item["name"] or "an item", crate))
        for number in named(item["inner"]):
            path = shown["paths"].get(str(number))
            if not path or path["crate_id"] == 0:
                continue
            crate = crates[path["crate_id"]]
            if crate not in allowed and not (crate == DERIVES and path["kind"] == "proc_derive"):
                found.add((place or item["name"] or "an item", "::".join(path["path"])))
    return sorted(found)


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    named_crates = sys.argv[2:]
    shown = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    # The crate shows types of each crate named: a JSON read wrongly would show none, and pass.
    for crate in named_crates:
        if not any(path.startswith(f"{crate}::") for _, path in foreign(shown, STANDARD)):
            sys.exit(f"{sys.argv[1]} shows no type of {crate}: it is not read as this script reads it")
    if said := [f"{place} shows `{path}`" for place, path in foreign(shown, STANDARD | set(named_crates))]:
        sys.exit("\n".join(said) + f"\nit may show types of {', '.join(named_crates)} alone: keep these private, or give types of its own")


if __name__ == "__main__":
    main()
