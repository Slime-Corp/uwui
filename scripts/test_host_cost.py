"""Tests of scripts/host-cost.py that need no compositor: that it loads, and its percentile."""

import importlib.util
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "host-cost.py"


def load():
    spec = importlib.util.spec_from_file_location("host_cost", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class HostCost(unittest.TestCase):
    def test_percentile_is_the_nearest_rank(self):
        percentile = load().percentile
        self.assertEqual(percentile(list(range(1, 101)), 0.99), 99)
        self.assertEqual(percentile([1, 2, 3], 0.99), 3)
        self.assertEqual(percentile([1, 2, 3, 4, 5], 0.25), 2)
        self.assertEqual(percentile([7], 0.5), 7)


if __name__ == "__main__":
    unittest.main()
