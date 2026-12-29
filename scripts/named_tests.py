#!/usr/bin/env python3
"""Checks that every test which the scripts and the workflows ask for by name still exists.

cargo test passes when its filter matches no test: a test renamed would stop running, and its check
would pass for ever. Reads each `cargo test ... -- ... <name>` of scripts/*.sh and of
.github/workflows/*.yml, and looks for each name in the packages and the file of tests that the command
names, or in every crate: a function marked as a test, whose name starts so, or is so with `--exact`, or
a module. A name held by a variable is not read: what gives it checks that it ran.

    scripts/named_tests.py
"""

import re
import sys
from pathlib import Path
from typing import NamedTuple

# cargo's and the test harness's options that take a value of their own.
WITH_VALUE = {"--skip", "--test-threads", "--color", "--format"}
NAME = re.compile(r"[a-z_][a-z0-9_]*(::[a-z0-9_]+)*")
TEST = re.compile(r"#\[(?:\w+::)*(?:wasm_bindgen_)?test[^\]]*\](?:\s*(?:#\[[^\]]*\]|//[^\n]*))*\s*(?:async\s+)?fn\s+(\w+)")


class Asked(NamedTuple):
    """A name given to cargo test: whole or the beginning of one, and where cargo looks for it."""

    name: str
    exact: bool = False
    packages: tuple = ()
    files: tuple = ()

    def holds(self, path):
        """Whether cargo looks for it in the source at `path`, `crates/<package>/...`."""
        parts = Path(path).parts
        package, inside = parts[1], parts[2:]
        if self.packages and package not in self.packages:
            return False
        return not self.files or (inside[0] == "tests" and Path(inside[1]).stem in self.files)


def values(words, options):
    """What follows each of `options` in `words`."""
    return tuple(value for option, value in zip(words, words[1:]) if option in options)


def names(text):
    """Each name of a test that `text`, a script or a workflow, gives to cargo test."""
    found = []
    for line in text.replace("\\\n", " ").splitlines():
        if line.lstrip().startswith("#"):
            continue
        for command in line.split("cargo test")[1:]:
            options, separator, given = command.partition(" -- ")
            if not separator:
                continue
            words = options.split()
            packages, files = values(words, ("-p", "--package")), values(words, ("--test",))
            # A variable may name any package.
            if any("$" in word for word in words):
                packages = ()
            exact = "--exact" in given.split()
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
                    found.append(Asked(word, exact, packages, files))
                else:
                    # A redirection, a pipe or a variable: the harness's arguments end there.
                    if not word.startswith("$"):
                        break
    return found


def missing(wanted, sources):
    """The names of `wanted` that no test nor module of `sources`, paths with their texts, answers."""
    held = []
    for path, text in sources:
        modules = {*re.findall(r"\bmod\s+(\w+)", text), Path(path).stem}
        held.append((path, TEST.findall(text), modules))
    gone = []
    for asked in wanted:
        looked = [(tests, modules) for path, tests, modules in held if asked.holds(path)]
        tests = {test for each, _ in looked for test in each}
        modules = {module for _, each in looked for module in each}
        *folders, last = asked.name.split("::")
        if asked.exact:
            found = last in tests
        else:
            found = last in modules or any(test.startswith(last) for test in tests)
        if not found or any(each not in modules for each in folders):
            gone.append(asked.name)
    return gone


def main():
    root = Path(__file__).resolve().parent.parent
    sources = [(path.relative_to(root), path.read_text()) for path in sorted(root.glob("crates/**/*.rs"))]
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
