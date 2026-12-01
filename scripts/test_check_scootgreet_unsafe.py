#!/usr/bin/env python3
"""Mutation tests for scripts/check-scootgreet-unsafe: each way of slipping
in a second unsafe allowance must be refused, and the real tree passes.

Run: python3 scripts/test_check_scootgreet_unsafe.py
"""
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "check-scootgreet-unsafe"
CRATE = ROOT / "crates" / "scootgreet"


def check(crate):
    return subprocess.run([str(SCRIPT), str(crate)], capture_output=True, text=True).returncode


class Gate(unittest.TestCase):
    def mutated(self, edit):
        tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, tmp)
        shutil.copytree(CRATE / "src", tmp / "src")
        shutil.copy(CRATE / "Cargo.toml", tmp / "Cargo.toml")
        edit(tmp)
        return check(tmp)

    def test_the_tree_passes(self):
        self.assertEqual(check(CRATE), 0)

    def append(self, rel, text):
        return lambda d: (d / rel).write_text((d / rel).read_text() + text)

    def test_mutations_are_refused(self):
        def combined(d):
            p = d / "src/fd.rs"
            p.write_text(p.read_text().replace("#[allow(unsafe_code)]", "#[allow(unsafe_code, dead_code)]"))

        def inner(d):
            p = d / "src/session.rs"
            p.write_text("#![allow(unsafe_code)]\n" + p.read_text())

        def inner_cfg(d):
            p = d / "src/answers.rs"
            p.write_text("#![cfg_attr(all(), allow(unsafe_code))]\n" + p.read_text())

        def manifest(d):
            p = d / "Cargo.toml"
            p.write_text(p.read_text().replace('unsafe_code = "deny"', 'unsafe_code = "warn"'))

        for name, edit in [
            ("allow with another lint", combined),
            ("expect", self.append("src/cli.rs", "\n#[expect(unsafe_code)]\nfn x() {}\n")),
            ("warn", self.append("src/cli.rs", "\n#[warn(unsafe_code)]\nfn x() {}\n")),
            ("cfg_attr allow", self.append("src/cli.rs", "\n#[cfg_attr(test, allow(unsafe_code))]\nfn x() {}\n")),
            ("cfg_attr inner allow", inner_cfg),
            ("an allow split across lines", self.append(
                "src/cli.rs", "\n#[rustfmt::skip]\n#[allow(\n    unsafe_code\n)]\nfn x() {}\n")),
            ("an unsafe block split across lines", self.append(
                "src/session.rs", "\n#[rustfmt::skip]\nfn y() { unsafe\n{ } }\n")),
            ("an inner allow split across lines", self.append(
                "src/answers.rs", "\nmod m {\n#![allow(\n unsafe_code)]\n}\n")),
            ("inner allow", inner),
            ("a third unsafe block", self.append("src/fd.rs", "\nfn y() { unsafe {} }\n")),
            ("an unsafe fn", self.append("src/session.rs", "\nunsafe fn z() {}\n")),
            ("the manifest's deny", manifest),
        ]:
            with self.subTest(name):
                self.assertNotEqual(self.mutated(edit), 0, name)


if __name__ == "__main__":
    unittest.main()
