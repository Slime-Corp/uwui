"""Tests shown.py: python3 -I -B -m unittest discover --start-directory scripts --pattern "test_*.py"."""

import unittest

import shown

# What the core may show.
CORE = shown.STANDARD | {"uwui_types"}


def rustdoc(*inners):
    """rustdoc's JSON of a crate whose items are `inners`, which may name the types numbered 1 to 3."""
    return {
        "external_crates": {"1": {"name": "core"}, "2": {"name": "uwui_types"}, "3": {"name": "uwui_kdl"}},
        "paths": {
            "0": {"crate_id": 0, "path": ["uwui", "Ui"]},
            "1": {"crate_id": 1, "path": ["core", "option", "Option"]},
            "2": {"crate_id": 2, "path": ["uwui_types", "color", "Color"]},
            "3": {"crate_id": 3, "path": ["uwui_kdl", "Error"]},
        },
        "index": {
            str(number): {"crate_id": 0, "name": "a", "span": {"filename": "a.rs", "begin": [number, 1]}, "inner": inner}
            for number, inner in enumerate(inners)
        },
    }


def of(number, *arguments):
    """The type `number`, of generic `arguments`, as a field or a function holds it."""
    return {"resolved_path": {"id": number, "path": "a", "args": {"angle_bracketed": {"args": [{"type": one} for one in arguments]}}}}


class Shown(unittest.TestCase):
    def test_the_standard_librarys_and_uwui_types_pass(self):
        self.assertEqual(shown.foreign(rustdoc({"struct_field": of(1, of(2))}, {"struct_field": of(0)}), CORE), [])

    def test_uwui_types_are_found_when_asked_which_proves_the_reading(self):
        self.assertEqual(shown.foreign(rustdoc({"struct_field": of(2)}), {"core"}), [("a.rs:0", "uwui_types::color::Color")])

    def test_a_crate_named_passes_and_no_other_does(self):
        both = rustdoc({"struct_field": of(2)}, {"struct_field": of(3)})
        self.assertEqual(shown.foreign(both, CORE | {"uwui_kdl"}), [])
        self.assertEqual(shown.foreign(both, shown.STANDARD | {"uwui_kdl"}), [("a.rs:0", "uwui_types::color::Color")])

    def test_another_crates_is_found_however_deep(self):
        found = shown.foreign(rustdoc({"struct_field": of(0)}, {"function": {"sig": {"output": of(1, of(3))}}}), CORE)
        self.assertEqual(found, [("a.rs:1", "uwui_kdl::Error")])

    def test_another_crates_given_again_is_found(self):
        self.assertEqual(shown.foreign(rustdoc({"use": {"source": "uwui_kdl::Error", "name": "Error", "id": 3}}), CORE), [("a.rs:0", "uwui_kdl::Error")])

    def test_a_crate_given_whole_is_found(self):
        self.assertEqual(shown.foreign(rustdoc({"extern_crate": {"name": "uwui_kdl", "rename": None}}), CORE), [("a.rs:0", "uwui_kdl")])
        self.assertEqual(shown.foreign(rustdoc({"extern_crate": {"name": "uwui_types", "rename": None}}), CORE), [])
        # `pub extern crate uwui_kdl as uwui_types`.
        self.assertEqual(shown.foreign(rustdoc({"extern_crate": {"name": "uwui_types", "rename": "uwui_kdl"}}), CORE), [("a.rs:0", "uwui_kdl")])

    def test_what_the_compiler_implements_is_not_read(self):
        blanket = {"impl": {"is_synthetic": False, "blanket_impl": {"generic": "T"}, "trait": {"path": "Read", "id": 3}}}
        ours = {"impl": {"is_synthetic": False, "blanket_impl": None, "trait": {"path": "Read", "id": 3}}}
        self.assertEqual(shown.foreign(rustdoc(blanket, ours), CORE), [("a.rs:1", "uwui_kdl::Error")])


if __name__ == "__main__":
    unittest.main()
