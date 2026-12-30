#!/usr/bin/env python3
"""Tests of scripts/parallel_tests.py: it says so when a test fails, and when one did not run."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
FILE = """import os, sys, unittest
sys.path.insert(0, {here!r})
import parallel_tests

{body}

if __name__ == "__main__":
    sys.exit(parallel_tests.main(__file__))
"""
GOOD = """class Good(unittest.TestCase):
    def test_one(self): pass
    def test_two(self): pass
"""


def run(body, *args):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "test_planted.py"
        path.write_text(FILE.format(here=str(HERE), body=body))
        done = subprocess.run([sys.executable, str(path), *args], capture_output=True, text=True,
                              stdin=subprocess.DEVNULL, timeout=60)
        return done.returncode, done.stdout + done.stderr


class ParallelTests(unittest.TestCase):
    def test_all_that_pass_are_counted(self):
        code, said = run(GOOD + """
class Shared(unittest.TestCase):
    @classmethod
    def setUpClass(cls): cls.made = os.getpid()
    def test_a(self): self.assertEqual(self.made, os.getpid())
    def test_b(self): self.assertEqual(self.made, os.getpid())
    @unittest.skip("no")
    def test_c(self): pass
""")
        self.assertEqual(code, 0, said)
        self.assertRegex(said, r"Ran 5 tests in .*: OK, 1 skipped")

    def test_whatever_goes_wrong_is_a_failure(self):
        for what, body in {
            "a failure": "    def test_x(self): self.fail('planted')",
            "an error": "    def test_x(self): raise ValueError('planted')",
            "a subtest": "    def test_x(self):\n        with self.subTest(n=1): self.fail('planted')",
            "an end with 0": "    def test_x(self): sys.exit(0)",
            "a worker that dies": "    def test_x(self): os._exit(0)",
            "a pass that should fail": "    @unittest.expectedFailure\n    def test_x(self): pass",
            "a setUpClass": "    @classmethod\n    def setUpClass(cls): raise ValueError('planted')\n    def test_x(self): pass",
        }.items():
            with self.subTest(what):
                code, said = run(f"{GOOD}\nclass Bad(unittest.TestCase):\n{body}\n")
                self.assertNotEqual(code, 0, said)

    def test_a_file_without_tests_is_no_pass(self):
        code, said = run("")
        self.assertEqual(code, 1, said)

    def test_a_name_runs_that_test_alone(self):
        code, said = run(GOOD, "Good.test_one")
        self.assertEqual(code, 0, said)
        self.assertIn("Ran 1 test", said)


if __name__ == "__main__":
    unittest.main()
