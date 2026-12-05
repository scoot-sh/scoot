#!/usr/bin/env python3
"""Tests for scripts/check-repo-rules: each rule passes a clean tree and fails a real break."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check-repo-rules")
REV = "78cc855faf4382e44b781c23bf9f456b924ef0e2"
OTHER = "0" * 40

CI = """name: CI
jobs:
  changes:
    runs-on: ubuntu-latest
  linux:
    needs: changes
  ci-ok:
    if: always()
    needs:
      - changes
      - linux
    runs-on: ubuntu-latest
"""


def lock(rev):
    return json.dumps({"nodes": {"nixpkgs": {"locked": {"rev": rev}}}})


class Repo:
    def __init__(self, tmp):
        self.root = Path(tmp)
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        self.write("devenv.yaml", f"inputs:\n  nixpkgs:\n    url: git+https://github.com/NixOS/nixpkgs?rev={REV}&shallow=1\n")
        self.write("flake.nix", f'{{ inputs.nixpkgs.url = "github:NixOS/nixpkgs/{REV}"; }}\n')
        self.write("flake.lock", lock(REV))
        self.write("vm/flake.lock", lock(REV))
        self.write("devenv.nix", "{ ... }: {\n  # claude.code.enable = true would overwrite settings\n}\n")
        self.write(".github/workflows/ci.yml", CI)
        self.write("crates/scoot/src/lib.rs", "/// Paint the color.\nfn paint_color() {}\n")

    def write(self, path, text):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
        subprocess.run(["git", "add", path], cwd=self.root, check=True)

    def check(self):
        return subprocess.run(
            [str(SCRIPT), str(self.root)], capture_output=True, text=True
        )


class RepoRules(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def assert_fails(self, needle):
        result = self.repo.check()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn(needle, result.stdout)

    def test_a_clean_tree_passes(self):
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_british_spelling_in_code_fails(self):
        self.repo.write("crates/scoot/src/paint.rs", "// the background colour\n")
        self.assert_fails("crates/scoot/src/paint.rs:1")

    def test_british_spelling_in_a_test_is_allowed(self):
        self.repo.write("crates/scoot/src/paint/tests.rs", 'parse("colour = 1");\n')
        self.repo.write("crates/scoot/tests/config.rs", 'parse("colour = 1");\n')
        self.assertEqual(self.repo.check().returncode, 0)

    def test_a_file_named_after_a_pr_fails(self):
        self.repo.write("crates/scootbg/fuzz/regressions/whole/pr317-row-fit", "x")
        self.assert_fails("pr317-row-fit")

    def test_a_function_named_after_an_issue_fails(self):
        self.repo.write("crates/scoot/src/a.rs", "#[test]\nfn yac_885_timeline_leak() {}\n")
        self.assert_fails("yac_885_timeline_leak")

    def test_a_number_that_is_not_an_issue_is_allowed(self):
        self.repo.write("crates/scoot/src/a.rs", "fn a_hard_limit_of_1024_changes_nothing() {}\nfn approve_2() {}\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_a_drifted_nixpkgs_pin_fails(self):
        self.repo.write("vm/flake.lock", lock(OTHER))
        self.assert_fails("nixpkgs is pinned to different revisions")

    def test_devenv_claude_code_on_fails(self):
        self.repo.write("devenv.nix", "{ ... }: {\n  claude.code.enable = true;\n}\n")
        self.assert_fails("devenv.nix:2")

    def test_a_job_missing_from_ci_ok_fails(self):
        self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", "  lint:\n    needs: changes\n  ci-ok:"))
        self.assert_fails("add `lint` to ci-ok's needs")


if __name__ == "__main__":
    unittest.main()
