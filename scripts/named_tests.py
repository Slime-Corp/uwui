#!/usr/bin/env python3
"""Checks that every test which the scripts and the workflows ask for by name still exists.

cargo test passes when its filter matches no test: a test renamed would stop running, and its check
would pass for ever. Reads each `cargo test ... -- ... <name>` of scripts/*.sh and of
.github/workflows/*.yml, and looks for each name in the crates: a function marked as a test, whose name
starts so, or a module. A name held by a variable is not read: what gives it checks that it ran.

    scripts/named_tests.py
"""

import re
import sys
from pathlib import Path

# cargo's and the test harness's options that take a value of their own.
WITH_VALUE = {"--skip", "--test-threads", "--color", "--format"}
NAME = re.compile(r"[a-z_][a-z0-9_]*(::[a-z0-9_]+)*")
TEST = re.compile(r"#\[(?:\w+::)*(?:wasm_bindgen_)?test[^\]]*\](?:\s*(?:#\[[^\]]*\]|//[^\n]*))*\s*(?:async\s+)?fn\s+(\w+)")


def names(text):
    """The names of tests that `text`, a script or a workflow, gives to cargo test."""
    found = []
    for line in text.replace("\\\n", " ").splitlines():
        if line.lstrip().startswith("#"):
            continue
        for command in line.split("cargo test")[1:]:
            _, separator, given = command.partition(" -- ")
            if not separator:
                continue
            value = False
            for word in given.split():
                word = word.strip("\"'")
                if value:
                    value = False
                elif word in WITH_VALUE:
                    value = True
                elif word.startswith("-"):
                    continue
                elif NAME.fullmatch(word):
                    found.append(word)
                else:
                    # A redirection, a pipe or a variable: the harness's arguments end there.
                    if not word.startswith("$"):
                        break
    return found


def missing(wanted, sources):
    """Those of `wanted` that no test nor module of `sources`, paths with their texts, answers."""
    tests, modules = set(), set()
    for path, text in sources:
        tests.update(TEST.findall(text))
        modules.update(re.findall(r"\bmod\s+(\w+)", text))
        modules.add(Path(path).stem)
    gone = []
    for name in wanted:
        *folders, last = name.split("::")
        is_test = any(test.startswith(last) for test in tests)
        if not (is_test or last in modules) or any(each not in modules for each in folders):
            gone.append(name)
    return gone


def main():
    root = Path(__file__).resolve().parent.parent
    sources = [(path, path.read_text()) for path in sorted(root.glob("crates/**/*.rs"))]
    asked = [*sorted(root.glob("scripts/*.sh")), *sorted(root.glob(".github/workflows/*.yml"))]
    count = 0
    failed = False
    for path in asked:
        wanted = names(path.read_text())
        count += len(wanted)
        for name in missing(wanted, sources):
            print(f"{path.relative_to(root)} asks for the test `{name}`, which no crate has")
            failed = True
    if not count:
        print("no script nor workflow asks for a test by its name: is this script still right?")
        failed = True
    sys.exit(failed)


if __name__ == "__main__":
    main()
