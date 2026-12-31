#!/usr/bin/env python3
"""Unit tests for the conservative advisory range evaluator."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("audit", Path(__file__).with_name("audit-rustsec.py"))
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class RangeTests(unittest.TestCase):
    def test_caret_and_comparisons(self):
        self.assertTrue(audit.matches_requirement((0, 6, 14), ">= 0.6.14, < 1.0.0"))
        self.assertFalse(audit.matches_requirement((1, 0, 0), ">= 0.6.14, < 1.0.0"))
        self.assertTrue(audit.matches_requirement((0, 3, 9), "^0.3.4"))
        self.assertFalse(audit.matches_requirement((0, 4, 0), "^0.3.4"))
        self.assertTrue(audit.matches_requirement((1, 4, 0), "1.2.3"))
        self.assertFalse(audit.matches_requirement((2, 0, 0), "1.2.3"))

    def test_unsupported_is_manual_review(self):
        self.assertIsNone(audit.version("1.2.3-beta.1"))
        self.assertIsNone(audit.matches_requirement((1, 2, 3), "~1.2"))
        self.assertIsNone(audit.matches_requirement((1, 2, 3), ">= 1.0"))
        self.assertEqual(audit.version("1.2.3+build.4"), (1, 2, 3))


if __name__ == "__main__":
    unittest.main()
