"""Tests of scripts/named_tests.py: python3 -m unittest discover --start-directory scripts --pattern "test_*.py"."""

import unittest

import named_tests
from named_tests import Asked

SCRIPT = """
# cargo test -- a_comment
run timeout 10 cargo test --locked -p uwui --test rest -- --nocapture --exact \\
    it_rests it_wakes \\
    2>"$report/a.log" | tee out ||
cargo test -p uwui-desktop --lib -- --nocapture --skip left_out --test-threads 1 gpu::metal
cargo test -p uwui-desktop --lib -- --exact "$clock_test" 2>&1 | tee log
cargo test --locked --no-run -p uwui
"""


class NamedTests(unittest.TestCase):
    def test_the_names_given_to_the_harness_are_read(self):
        rest = {"exact": True, "packages": ("uwui",), "files": ("rest",)}
        wanted = [Asked("it_rests", **rest), Asked("it_wakes", **rest), Asked("gpu::metal", packages=("uwui-desktop",))]
        self.assertEqual(named_tests.names(SCRIPT), wanted)

    def test_a_test_renamed_is_told(self):
        rust = """
        mod gpu;
        #[test]
        #[ignore = "by hand"]
        fn it_rests() {}
        fn it_wakes() {}
        """
        sources = [("crates/a/src/lib.rs", rust), ("crates/a/src/gpu/metal.rs", "")]
        wanted = [Asked(name) for name in ["it_rests", "it_re", "it_wakes", "gpu::metal", "cpu::metal"]]
        self.assertEqual(named_tests.missing(wanted, sources), ["it_wakes", "cpu::metal"])

    def test_a_test_asked_whole_is_told_once_longer_or_moved(self):
        rust = "#[test]\nfn it_rests_twice() {}\n#[test]\nfn it_wakes() {}\n"
        sources = [("crates/a/tests/rest.rs", rust), ("crates/b/src/lib.rs", "#[test]\nfn it_draws() {}")]
        asked = [
            Asked("it_rests", exact=True),
            Asked("it_wakes", exact=True, packages=("a",), files=("rest",)),
            Asked("it_wakes", files=("other",)),
            Asked("it_draws", packages=("a",)),
        ]
        self.assertEqual(named_tests.missing(asked, sources), ["it_rests", "it_wakes", "it_draws"])


if __name__ == "__main__":
    unittest.main()
