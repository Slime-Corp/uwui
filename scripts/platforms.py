#!/usr/bin/env python3
"""Checks docs/platforms.md, the page that says what works on each platform.

    scripts/platforms.py

Refused: a cell of its table that says another word than *Available*, *Experimental*, *Planned* and *Not
checked*, or a dash; a number that no note explains; an available cell for which "The tests" names no test,
or a test that no longer exists in the files that run on that platform. It cannot tell that CI runs a test,
nor that the test checks what the row says: the review does.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGE = "docs/platforms.md"
WORDS = {"Available", "Experimental", "Planned", "Not checked", "—"}
DESKTOP, LAYER = "crates/uwui-desktop/tests", "crates/uwui-windowing/tests"
# Its tests open no window: they run on every platform.
WINDOWLESS = f"{DESKTOP}/application.rs"
# Each column, the names that "The tests" gives it, and the files whose tests run there.
COLUMNS = {
    "Linux, Wayland": (("Linux", "Wayland"), [f"{DESKTOP}/rest.rs", WINDOWLESS]),
    "Linux, X11": (("Linux", "X11"), [f"{DESKTOP}/rest.rs", WINDOWLESS, f"{LAYER}/x11.rs", f"{LAYER}/x11_clipboard.rs"]),
    "Windows": (("Windows",), [f"{DESKTOP}/windows.rs", WINDOWLESS, f"{DESKTOP}/windows/preferences.rs",
                             f"{DESKTOP}/windows/screen_readers.rs", f"{DESKTOP}/windows/file_dialog.rs", f"{DESKTOP}/windows/once.rs",
                             f"{DESKTOP}/windows/notification.rs", f"{DESKTOP}/windows/tray.rs", f"{LAYER}/tsf.rs"]),
    "macOS": (("macOS",), [f"{DESKTOP}/macos.rs", WINDOWLESS]),
}
CELL = re.compile(r"^(.+?)(?: \((\d+)\))?$")


def section(text, title):
    """What the page says under `## title`, to the next title of that level."""
    found = re.search(rf"^## {re.escape(title)}\n(.*?)(?=^## |\Z)", text, re.S | re.M)
    return found.group(1) if found else ""


def table(text):
    """The rows of the page's table: a function, and its cell for each column."""
    lines = [line for line in section(text, "The table").splitlines() if line.startswith("|")]
    cells = [[cell.strip() for cell in line.strip().strip("|").split("|")] for line in lines]
    return {row[0]: dict(zip(cells[0][1:], row[1:])) for row in cells[2:]} if cells else {}


def tests(text):
    """What the page names for each function, under each name of a platform: tests, or a script."""
    named, function, platforms = {}, None, []
    for line in section(text, "The tests").splitlines():
        if title := re.match(r"- \*\*(.+)\*\*$", line):
            function, platforms = title.group(1), []
            named[function] = {}
            continue
        if function is None:
            continue
        if opens := re.match(r"  - ([\w, ]+): ", line):
            platforms = opens.group(1).split(", ")
        for platform in platforms:
            named[function].setdefault(platform, []).extend(re.findall(r"`([^`]+)`", line))
    return named


def exists(name, files, read):
    """Whether `name` is a test of one of `files`, or a script of the repository."""
    if "/" in name:
        return read(name) is not None
    return any(re.search(rf"#\[test\]\n(?:#\[.*\]\n)*fn {re.escape(name)}\(", read(file) or "") for file in files)


def problems_of(text, read):
    """What is wrong with the page `text`; `read` gives a file's text by its path, or None."""
    problems = []
    rows, named = table(text), tests(text)
    if not rows or not named:
        return ["its table or its tests are not found: it is not written as this script reads it"]
    notes = set(re.findall(r"^(\d+)\. ", section(text, "The table"), re.M))
    used = set()
    for function, cells in rows.items():
        if set(cells) != set(COLUMNS):
            problems.append(f"“{function}”: its columns are not {', '.join(COLUMNS)}")
            continue
        for column, cell in cells.items():
            word, note = CELL.match(cell).groups() if cell else ("", None)
            if note:
                used.add(note)
                if note not in notes:
                    problems.append(f"“{function}”, {column}: note {note} does not exist")
            if word not in WORDS:
                problems.append(f"“{function}”, {column}: “{word}” is none of the four words, nor a dash")
            if word in ("Experimental",) and not note:
                problems.append(f"“{function}”, {column}: no note says what is missing")
            if word != "Available":
                continue
            names, files = COLUMNS[column]
            cited = [test for name in names for test in named.get(function, {}).get(name, [])]
            if not cited:
                problems.append(f"“{function}”, {column}: available, and no test is named for it")
            problems.extend(
                f"“{function}”, {column}: `{test}` is no test of {', '.join(files)}, nor a script"
                for test in cited
                if not exists(test, files, read)
            )
    problems.extend(f"“{function}” is no row of the table" for function in named if function not in rows)
    known = {name for names, _ in COLUMNS.values() for name in names}
    problems.extend(
        f"“{function}”: “{platform}” is no platform of the table"
        for function, platforms in named.items()
        for platform in platforms
        if platform not in known
    )
    problems.extend(f"note {note} is of no cell" for note in sorted(notes - used, key=int))
    return problems


def read_file(path):
    file = ROOT / path
    return file.read_text(encoding="utf-8") if file.is_file() else None


def main():
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    problems = problems_of((ROOT / PAGE).read_text(encoding="utf-8"), read_file)
    for problem in problems:
        print(f"{PAGE}: {problem}")
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
