#!/usr/bin/env python3
"""Tests for scripts/update-blood, on releases in a throwaway folder."""
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
HOSTS = ["linux-arm64", "linux-x86_64", "macos-arm64"]


class UpdateBlood(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "repo"
        (self.root / "scripts").mkdir(parents=True)
        (self.root / "nix").mkdir()
        shutil.copy(HERE / "update-blood", self.root / "scripts")
        self.pin = self.root / "nix" / "blood.nix"
        shutil.copy(HERE.parent / "nix" / "blood.nix", self.pin)
        self.before = self.pin.read_text()
        self.releases = Path(tmp.name) / "releases"

    def release(self, version, hosts=HOSTS, digit="a"):
        folder = self.releases / "download" / f"v{version}"
        folder.mkdir(parents=True)
        sums = [f"{str(i) + digit * 63}  blood-{version}-{h}.tar.gz\n" for i, h in enumerate(hosts)]
        (folder / "SHA256SUMS.txt").write_text("".join(sums) + "f" * 64 + "  UPGRADE.md\n")

    def run_it(self, *args):
        return subprocess.run(
            ["sh", str(self.root / "scripts" / "update-blood"), "--pin-only", *args],
            env={**os.environ, "BLOOD_RELEASES": self.releases.as_uri()},
            capture_output=True,
            text=True,
        )

    def test_writes_the_version_and_each_hash_beside_its_host(self):
        self.release("9.8.7")
        done = self.run_it("9.8.7")
        self.assertEqual(done.returncode, 0, done.stderr)
        lines = self.pin.read_text().splitlines()
        self.assertIn('  version = "9.8.7";', lines)
        for i, host in enumerate(HOSTS):
            at = next(n for n, l in enumerate(lines) if f'host = "{host}";' in l)
            self.assertIn(f'sha256 = "{i}{"a" * 63}";', lines[at + 1])
        # Nothing else moved.
        changed = [1 for a, b in zip(self.before.splitlines(), lines) if a != b]
        self.assertEqual((len(changed), len(lines)), (1 + len(HOSTS), len(self.before.splitlines())))

    def test_takes_a_tag_and_says_when_there_is_nothing_to_do(self):
        self.release("9.8.7")
        self.assertEqual(self.run_it("v9.8.7").returncode, 0)
        again = self.run_it("9.8.7")
        self.assertIn("already", again.stdout)

    def test_a_release_that_lacks_a_system_changes_nothing(self):
        self.release("9.8.7", HOSTS[:2])
        done = self.run_it("9.8.7")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("macos-arm64", done.stderr)
        self.assertEqual(self.pin.read_text(), self.before)

    def test_no_such_release_and_no_such_version_change_nothing(self):
        for version in ["1.2.3", "main", '1.0"; evil = "', "../9.8.7", ""]:
            done = self.run_it(version)
            self.assertNotEqual(done.returncode, 0, version)
            self.assertEqual(self.pin.read_text(), self.before)

    def test_a_release_with_an_odd_name_is_refused_though_it_is_there(self):
        # It would go into Nix code as it is.
        for version in ["1.0-x", "1"]:
            self.release(version)
            done = self.run_it(version)
            self.assertIn("not a version", done.stderr)
            self.assertEqual(self.pin.read_text(), self.before)


if __name__ == "__main__":
    unittest.main()
