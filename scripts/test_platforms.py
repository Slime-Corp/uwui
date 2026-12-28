"""Tests platforms.py: python3 -m unittest discover --start-directory scripts --pattern "test_*.py"."""

import unittest

import platforms

PAGE = """# What works

## The table

| Function | Linux, Wayland | Linux, X11 | Windows | macOS |
|---|---|---|---|---|
| A window | Available | Available | Available | Experimental (1) |
| Touch | Planned | — | Not checked | — |
| Screen readers | Available | Planned | Planned | Planned |

1. No test holds it.

## The tests

- **A window**
  - Linux: `it_opens`
  - Windows: `it_opens`, and for its end
    `it_closes`
- **Screen readers**
  - Wayland: `scripts/readers.sh`, no test of those files

## Versions
"""
FILES = {
    "crates/uwui-desktop/tests/rest.rs": "#[test]\nfn it_opens() {\n",
    "crates/uwui-desktop/tests/windows.rs": "#[test]\nfn it_opens() {\n}\n#[test]\n#[ignore]\nfn it_closes() {\n",
    "scripts/readers.sh": "",
}


class Platforms(unittest.TestCase):
    def problems(self, page=PAGE, files=FILES):
        return platforms.problems_of(page, files.get)

    def refused(self, saying, page=PAGE, files=FILES):
        problems = self.problems(page, files)
        self.assertEqual(len([problem for problem in problems if saying in problem]), 1, problems)

    def test_a_right_page_has_no_problem(self):
        self.assertEqual(self.problems(), [])

    def test_a_fifth_word_is_refused(self):
        self.refused("“Partly” is none of the four words", PAGE.replace("Not checked", "Partly"))

    def test_an_available_cell_without_a_test_is_refused(self):
        self.refused("no test is named", PAGE.replace("| Touch | Planned", "| Touch | Available"))

    def test_a_test_that_is_gone_is_refused_and_a_function_that_is_no_test_too(self):
        gone = FILES | {"crates/uwui-desktop/tests/windows.rs": "#[test]\nfn it_opens() {\n}\nfn it_closes() {\n"}
        self.refused("`it_closes` is no test", files=gone)
        self.refused("`scripts/readers.sh` is no test", files={k: v for k, v in FILES.items() if "scripts" not in k})

    def test_a_note_that_is_missing_or_of_no_cell_is_refused(self):
        self.refused("note 2 does not exist", PAGE.replace("Experimental (1)", "Experimental (2)"))
        self.refused("note 1 is of no cell", PAGE.replace("Experimental (1)", "Planned"))
        self.refused("no note says what is missing", PAGE.replace("Experimental (1)", "Experimental"))

    def test_a_function_or_a_platform_that_the_table_lacks_is_refused(self):
        self.refused("“A dialog” is no row", PAGE.replace("- **A window**", "- **A dialog**\n- **A window**"))
        self.refused("“Plan 9” is no platform", PAGE.replace("  - Wayland:", "  - Plan 9: `it`\n  - Wayland:"))

    def test_a_page_written_otherwise_is_refused(self):
        self.refused("not written as this script reads it", "# Nothing\n")


if __name__ == "__main__":
    unittest.main()
