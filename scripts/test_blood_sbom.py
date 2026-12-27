#!/usr/bin/env python3
"""Tests for scripts/blood-sbom. Run: python3 scripts/test_blood_sbom.py"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts/blood-sbom"


class BloodSbomTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="blood-sbom-test-"))
        self.addCleanup(shutil.rmtree, self.root)
        for name in ("nix/blood.nix", "blood/package.lock"):
            (self.root / name).parent.mkdir(exist_ok=True)
            shutil.copy(ROOT / name, self.root / name)
        for command in (["init", "-q"], ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
                                        "commit", "-q", "--allow-empty", "-m", "x"]):
            subprocess.run(["git", *command], cwd=self.root, check=True)

    def make(self):
        return subprocess.run([sys.executable, str(SCRIPT), "1.2.3", "--root", str(self.root)],
                              capture_output=True, text=True)

    def change(self, name, old, new):
        file = self.root / name
        text = file.read_text()
        self.assertIn(old, text)
        file.write_text(text.replace(old, new, 1))

    def test_blood_and_every_locked_package_is_named_with_its_hash(self):
        made = self.make()
        self.assertEqual(made.returncode, 0, made.stderr)
        bom = json.loads(made.stdout)
        self.assertEqual((bom["bomFormat"], bom["metadata"]["component"]["version"]), ("CycloneDX", "1.2.3"))
        lock = (ROOT / "blood/package.lock").read_text()
        names = re.findall(r'^ +name: "(.*)"', lock, re.M)
        self.assertEqual(sorted(c["name"] for c in bom["components"]), sorted(["blood", *names]))
        said = made.stdout
        for digest in re.findall(r"blake3:([0-9a-f]+)", lock):
            self.assertIn(digest, said)
        pin = (ROOT / "nix/blood.nix").read_text()
        version = re.search(r'^  version = "(.*)";', pin, re.M)[1]
        blood = next(c for c in bom["components"] if c["name"] == "blood")
        self.assertEqual(blood["version"], version)
        self.assertEqual(len({r["hashes"][0]["content"] for r in blood["externalReferences"]}), 2)
        refs = [c["bom-ref"] for c in bom["components"]]
        self.assertEqual(len(refs), len(set(refs)))
        self.assertEqual(bom["dependencies"][0]["dependsOn"], refs)

    def test_the_same_commit_gives_the_same_file(self):
        self.assertEqual(self.make().stdout, self.make().stdout)
        time = subprocess.run(["git", "log", "-1", "--format=%cd", "--date=format-local:%Y-%m-%dT%H:%M:%SZ"], cwd=self.root,
                              env={**os.environ, "TZ": "UTC"}, capture_output=True, text=True, check=True).stdout.strip()
        self.assertEqual(json.loads(self.make().stdout)["metadata"]["timestamp"], time)

    def test_a_lock_it_cannot_read_is_refused(self):
        self.change("blood/package.lock", "\n    }", "\n  }")
        self.assertEqual(self.make().returncode, 1)

    def test_a_package_from_elsewhere_is_refused(self):
        self.change("blood/package.lock", "anomalyco/blood.git", "somebody/else.git")
        made = self.make()
        self.assertEqual(made.returncode, 1)
        self.assertIn("does not know", made.stderr)

    def test_another_kind_of_hash_is_refused(self):
        self.change("blood/package.lock", '"blake3:', '"sha1:')
        self.assertEqual(self.make().returncode, 1)

    def test_a_pin_it_cannot_read_is_refused(self):
        self.change("nix/blood.nix", 'host = "linux-arm64"', 'machine = "linux-arm64"')
        self.assertEqual(self.make().returncode, 1)


if __name__ == "__main__":
    unittest.main()
