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
        listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "NOTICE", "nix/blood-release.json", "nix/blood-portable-cc.nix",
                                 "package.lock", "src/*/package.blood", "src/licenses", "src/scoot-protocols/xml",
                                 "src/scoot-cursor/mocu/LICENSE.txt"],
                                cwd=ROOT, check=True, capture_output=True, text=True).stdout.split()
        for name in listed:
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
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

    def bom(self):
        made = self.make()
        self.assertEqual(made.returncode, 0, made.stderr)
        return json.loads(made.stdout)

    def test_every_license_is_named_and_not_only_ours(self):
        parts = {c["name"]: c for c in self.bom()["components"]}
        words = lambda c: "".join(str(v) for each in c["licenses"] for v in (each.get("expression"), *each.get("license", {}).values()) if v)
        borrowed = {c["name"]: words(c) for c in parts["blood"]["components"]}
        self.assertEqual(borrowed, {
            "Unicode License V3": "Unicode-3.0", "Zstandard": "BSD-3-Clause", "libdeflate": "MIT", "FDLIBM": "LicenseRef-FDLIBM",
            "image-rs": "MIT OR Apache-2.0", "Żmij": "MIT", "Dragonbox": "Apache-2.0 WITH LLVM-exception OR BSL-1.0"})
        self.assertEqual(words(parts["mocu-xcursor"]), "CC0-1.0")
        self.assertEqual(words(parts["libgcc-12-dev"]), "GPL-3.0-or-later WITH GCC-exception-3.1")
        self.assertIn("LGPL-2.1-or-later", words(parts["libc6-dev"]))
        self.assertEqual((words(parts["xdg-shell.xml"]), words(parts["ext-workspace-v1.xml"])), ("MIT", "HPND-sell-variant"))
        self.assertEqual({n for n in parts if n.endswith(".xml")}, {f.name for f in (ROOT / "src/scoot-protocols/xml").glob("*.xml")})

    def test_a_package_that_only_tests_ask_for_is_left_out_until_a_program_does(self):
        self.assertNotIn("verify", [c["name"] for c in self.bom()["components"]])
        self.change("src/scootkit/package.blood", "    deps: [", '    deps: [Dep { name: "verify", source: .Blood }, ')
        self.assertIn("verify", [c["name"] for c in self.bom()["components"]])

    def test_a_license_nobody_knows_is_refused(self):
        self.change("src/licenses/THIRD-PARTY-NOTICES.md", "## Zstandard — BSD License", "## Zstandard — Another License")
        self.assertIn("Another License", self.make().stderr)

    def test_a_protocol_under_another_license_is_refused(self):
        self.change("src/scoot-protocols/xml/viewporter.xml", "Permission is hereby granted", "Nothing is granted")
        self.assertIn("viewporter.xml", self.make().stderr)

    def test_what_the_linker_adds_and_the_cursors_are_in_the_licenses_too(self):
        said = (ROOT / "src/licenses/START-FILES.txt").read_text()
        self.assertIn("unlimited permission", said)
        self.assertIn("GCC Runtime Library Exception", said)
        self.assertIn('"START-FILES.txt"', (ROOT / "nix/blood-apps.nix").read_text())
        self.assertIn("Mocu", (ROOT / "NOTICE").read_text())

    def test_blood_and_every_package_of_a_program_is_named_with_its_hash(self):
        made = self.make()
        self.assertEqual(made.returncode, 0, made.stderr)
        bom = json.loads(made.stdout)
        self.assertEqual((bom["bomFormat"], bom["metadata"]["component"]["version"]), ("CycloneDX", "1.2.3"))
        lock = (ROOT / "package.lock").read_text()
        pins = dict(zip(re.findall(r'^ +name: "(.*)"', lock, re.M), re.findall(r"blake3:([0-9a-f]+)", lock)))
        named = {c["name"]: c["hashes"][0]["content"] for c in bom["components"] if c["bom-ref"].startswith("pkg:github/anomalyco") and "hashes" in c}
        self.assertEqual(named, {n: d for n, d in pins.items() if n != "verify"})
        version = json.loads((ROOT / "nix/blood-release.json").read_text())["version"]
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
        self.change("package.lock", "\n    }", "\n  }")
        self.assertEqual(self.make().returncode, 1)

    def test_a_package_from_elsewhere_is_refused(self):
        self.change("package.lock", "anomalyco/blood.git", "somebody/else.git")
        made = self.make()
        self.assertEqual(made.returncode, 1)
        self.assertIn("does not know", made.stderr)

    def test_another_kind_of_hash_is_refused(self):
        self.change("package.lock", '"blake3:', '"sha1:')
        self.assertEqual(self.make().returncode, 1)

    def test_a_pin_it_cannot_read_is_refused(self):
        for old, new in (('"host": "linux-arm64"', '"machine": "linux-arm64"'), ('"hash": "sha256-', '"hash": "sha256-AAAA'), ("{", "")):
            with self.subTest(new=new):
                kept = (self.root / "nix/blood-release.json").read_text()
                self.change("nix/blood-release.json", old, new)
                made = self.make()
                self.assertEqual(made.returncode, 1)
                self.assertIn("does not pin Blood", made.stderr)
                (self.root / "nix/blood-release.json").write_text(kept)


if __name__ == "__main__":
    unittest.main()
