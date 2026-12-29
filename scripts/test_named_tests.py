"""Tests of scripts/named_tests.py: python3 -m unittest discover --start-directory scripts --pattern "test_*.py"."""

import unittest

import named_tests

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
        self.assertEqual(named_tests.names(SCRIPT), ["it_rests", "it_wakes", "gpu::metal"])

    def test_a_test_renamed_is_told(self):
        rust = """
        mod gpu;
        #[test]
        #[ignore = "by hand"]
        fn it_rests() {}
        fn it_wakes() {}
        """
        sources = [("crates/a/src/lib.rs", rust), ("crates/a/src/gpu/metal.rs", "")]
        wanted = ["it_rests", "it_re", "it_wakes", "gpu::metal", "cpu::metal"]
        self.assertEqual(named_tests.missing(wanted, sources), ["it_wakes", "cpu::metal"])


if __name__ == "__main__":
    unittest.main()
