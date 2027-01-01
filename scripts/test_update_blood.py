#!/usr/bin/env python3
"""Tests for scripts/update-blood, on a blood-nix in a throwaway folder."""
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
SYSTEMS = {"x86_64-linux": "linux-x86_64", "aarch64-linux": "linux-arm64", "aarch64-darwin": "macos-arm64"}
WRITTEN = ("flake.nix", "devenv.yaml", "nix/blood-release.json")


class UpdateBlood(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "repo"
        for name in ("scripts/update-blood", *WRITTEN):
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(HERE.parent / name, self.root / name)
        self.before = self.texts()
        self.theirs = Path(tmp.name) / "blood-nix"
        (self.theirs / "nix").mkdir(parents=True)
        self.git("init", "-q", "-b", "main")

    def texts(self):
        return {name: (self.root / name).read_text() for name in WRITTEN}

    def git(self, *args):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", *args],
                       cwd=self.theirs, check=True, capture_output=True)

    def release(self, version, systems=SYSTEMS, tag=None):
        said = {"version": version, "assets": {s: {"host": SYSTEMS[s], "hash": f"sha256-{str(i) * 43}="} for i, s in enumerate(systems)}}
        text = json.dumps(said, indent=2) + "\n"
        (self.theirs / "nix/blood-release.json").write_text(text)
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", version)
        self.git("tag", tag or f"v{version}")
        return text

    def commit_of(self, name):
        return subprocess.run(["git", "rev-parse", f"{name}^{{commit}}"], cwd=self.theirs, check=True, capture_output=True, text=True).stdout.strip()

    def assert_pinned(self, commit):
        now = self.texts()
        self.assertIn(f'    url = "github:steveyackey/blood-nix/{commit}";\n', now["flake.nix"])
        self.assertIn(f"/blood-nix?rev={commit}&shallow=1\n", now["devenv.yaml"])

    def run_it(self, *args):
        return subprocess.run(
            ["sh", str(self.root / "scripts" / "update-blood"), "--pin-only", *args],
            env={**os.environ, "BLOOD_NIX": self.theirs.as_uri()},
            capture_output=True,
            text=True,
        )

    def refused(self, version, why):
        done = self.run_it(version)
        self.assertNotEqual(done.returncode, 0, version)
        self.assertIn(why, done.stderr)
        self.assertEqual(self.texts(), self.before)

    def test_writes_the_commit_and_what_blood_nix_says_of_the_archives(self):
        said = self.release("9.8.7")
        self.release("9.8.8")
        done = self.run_it("9.8.7")
        self.assertEqual(done.returncode, 0, done.stderr)
        now = self.texts()
        self.assertEqual(now["nix/blood-release.json"], said)
        self.assert_pinned(self.commit_of("v9.8.7"))
        # Nothing else moved.
        for name in ("flake.nix", "devenv.yaml"):
            old, new = self.before[name].splitlines(), now[name].splitlines()
            self.assertEqual(len(old), len(new))
            self.assertEqual(sum(a != b for a, b in zip(old, new)), 1, name)

    def test_what_was_mended_after_a_release_comes_along(self):
        self.release("9.8.7")
        self.git("commit", "-q", "--allow-empty", "-m", "mend the package")
        self.assertNotEqual(self.commit_of("main"), self.commit_of("v9.8.7"))
        for args in ((), ("9.8.7",)):
            done = self.run_it(*args)
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assert_pinned(self.commit_of("main"))

    def test_the_newest_is_what_main_has(self):
        for version in ("9.8.9", "9.8.10"):
            self.release(version)
        done = self.run_it()
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("-> 9.8.10", done.stdout)
        self.assert_pinned(self.commit_of("main"))

    def test_takes_a_tag_and_says_when_there_is_nothing_to_do(self):
        self.release("9.8.7")
        self.assertEqual(self.run_it("v9.8.7").returncode, 0)
        again = self.run_it("9.8.7")
        self.assertIn("already", again.stdout)

    def test_a_release_that_lacks_a_system_changes_nothing(self):
        self.release("9.8.7", ["x86_64-linux", "aarch64-linux"])
        self.refused("9.8.7", "aarch64-darwin")

    def test_a_tag_that_has_another_blood_changes_nothing(self):
        self.release("9.8.7", tag="v9.8.8")
        self.refused("9.8.8", "has Blood 9.8.7")

    def test_no_such_release_and_no_such_version_change_nothing(self):
        self.release("9.8.7")
        self.refused("1.2.3", "has no Blood 1.2.3")
        for version in ["main", '1.0"; evil = "', "../9.8.7", "", "1.0-x", "1"]:
            self.refused(version, "not a version")


if __name__ == "__main__":
    unittest.main()
