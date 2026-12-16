#!/usr/bin/env python3
"""Tests for scripts/clippy-features.

`Matrix` runs the script against a stub `cargo` that answers `metadata`
from a fixture and logs every clippy call, to pin which feature sets run
and the exit codes. `PlantedFeature` runs it with the real `cargo
metadata` on a scratch workspace and plants a feature: the matrix must
pick it up with no other change.
"""
import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "clippy-features"

STUB_CARGO = """#!{python}
import json, os, sys
args = sys.argv[1:]
if args[:1] == ["metadata"]:
    if os.environ.get("STUB_METADATA_FAILS"):
        sys.stderr.write("error: failed to parse manifest\\n")
        sys.exit(101)
    sys.stdout.write(open(os.environ["STUB_METADATA"]).read())
    sys.exit(0)
with open(os.environ["STUB_LOG"], "a") as log:
    log.write(" ".join(args) + "\\n")
features = args[args.index("--features") + 1] if "--features" in args else ""
sys.exit(1 if features and features in os.environ.get("STUB_FAIL", "").split(";") else 0)
"""


def package(name, features, with_each=None):
    meta = {"clippy-features": {"with-each": with_each}} if with_each is not None else None
    return {"name": name, "features": features, "metadata": meta}


def clippy(name, *features):
    return " ".join(["clippy", "-p", name, "--all-targets", *features, "--", "-D", "warnings"])


def alone(name, feature):
    return clippy(name, "--no-default-features", "--features", feature)


class Matrix(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.log = base / "calls"
        self.log.touch()
        cargo = base / "bin" / "cargo"
        cargo.parent.mkdir()
        cargo.write_text(STUB_CARGO.format(python=sys.executable))
        cargo.chmod(cargo.stat().st_mode | stat.S_IXUSR)
        self.metadata = base / "metadata.json"
        self.env = dict(os.environ)
        self.env.update(PATH=f"{cargo.parent}{os.pathsep}{self.env.get('PATH', '')}",
                        STUB_LOG=str(self.log), STUB_METADATA=str(self.metadata))
        self.workspace([
            package("bar", {"default": ["clock", "popup", "tray"], "clock": [], "popup": [],
                            "tray": ["dep:png", "ui/tray"]}, with_each=["popup"]),
            package("ui", {"default": ["widgets", "tray"], "widgets": [], "tray": []}),
            package("mem", {"locked": ["wipe"], "wipe": []}),
            package("plain", {}),
        ])

    def tearDown(self):
        self.tmp.cleanup()

    def workspace(self, packages):
        self.metadata.write_text(json.dumps({"packages": packages}))

    def run_script(self, *args, **env):
        return subprocess.run([sys.executable, str(SCRIPT), "--root", str(ROOT), *args],
                              capture_output=True, text=True, env={**self.env, **env})

    def calls(self):
        return self.log.read_text().splitlines()

    def test_the_matrix_is_defaults_then_none_then_each_feature_alone(self):
        result = self.run_script("ui")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.calls(), [
            clippy("ui"),
            clippy("ui", "--no-default-features"),
            alone("ui", "tray"),
            alone("ui", "widgets"),
        ])

    def test_a_companion_is_built_beside_every_other_feature(self):
        result = self.run_script("bar")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.calls(), [
            clippy("bar"),
            clippy("bar", "--no-default-features"),
            alone("bar", "clock"),
            alone("bar", "popup"),
            alone("bar", "tray"),
            alone("bar", "popup,clock"),
            alone("bar", "popup,tray"),
        ])

    def test_a_package_without_defaults_is_not_built_twice_with_no_features(self):
        result = self.run_script("mem")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.calls(), [clippy("mem"), alone("mem", "locked"), alone("mem", "wipe")])

    def test_a_set_that_resolves_to_the_defaults_is_not_built_again(self):
        self.workspace([package("one", {"default": ["a"], "a": ["b"], "b": [], "c": []})])
        result = self.run_script("one")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.calls(), [
            clippy("one"),
            clippy("one", "--no-default-features"),
            alone("one", "b"),
            alone("one", "c"),
        ])

    def test_a_package_without_features_gets_one_build(self):
        result = self.run_script("plain")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.calls(), [clippy("plain")])

    def test_packages_run_in_the_order_given_and_a_repeat_runs_once(self):
        self.run_script("mem", "plain", "mem")
        self.assertEqual([c.split()[2] for c in self.calls()], ["mem", "mem", "mem", "plain"])

    def test_every_set_runs_after_a_failure_and_the_failures_are_listed(self):
        result = self.run_script("ui", "mem", STUB_FAIL="tray;locked")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertEqual(len(self.calls()), 7)
        self.assertIn("2 of 7 feature sets failed", result.stdout)
        self.assertIn("ui: tray alone: cargo " + alone("ui", "tray"), result.stdout)
        self.assertIn("mem: locked alone: cargo " + alone("mem", "locked"), result.stdout)

    def test_list_prints_the_commands_and_runs_nothing(self):
        result = self.run_script("--list", "mem")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [])
        self.assertEqual(result.stdout.splitlines(), [
            "cargo " + clippy("mem"), "cargo " + alone("mem", "locked"),
            "cargo " + alone("mem", "wipe")])

    def test_names_prints_each_packages_features_and_runs_nothing(self):
        result = self.run_script("--names", "ui", "plain", "bar")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [])
        self.assertEqual(result.stdout.split("\n"), ["tray widgets", "", "clock popup tray", ""])

    def test_names_refuses_an_unknown_package(self):
        result = self.run_script("--names", "nope")
        self.assertEqual(result.returncode, 2)
        self.assertEqual(result.stdout, "")

    def test_an_unknown_package_is_refused_before_anything_runs(self):
        result = self.run_script("ui", "nope")
        self.assertEqual(result.returncode, 2)
        self.assertIn("not a workspace package: nope", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_a_companion_that_is_not_a_feature_is_refused(self):
        self.workspace([package("bar", {"clock": []}, with_each=["popup"])])
        result = self.run_script("bar")
        self.assertEqual(result.returncode, 2)
        self.assertIn("with-each names popup", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_a_cargo_metadata_failure_is_a_loud_refusal(self):
        result = self.run_script("ui", STUB_METADATA_FAILS="1")
        self.assertEqual(result.returncode, 2)
        self.assertIn("cargo metadata failed", result.stderr)
        self.assertIn("failed to parse manifest", result.stderr)

    def test_no_package_is_a_usage_error(self):
        self.assertEqual(self.run_script().returncode, 2)


@unittest.skipIf(shutil.which("cargo") is None, "needs cargo for a real `cargo metadata`")
class PlantedFeature(unittest.TestCase):
    """The real `cargo metadata` on a scratch workspace: a feature added to
    a manifest joins the matrix, and so does a companion pair for it."""

    MANIFEST = """[package]
name = "scratch"
version = "0.1.0"
edition = "2021"

[package.metadata.clippy-features]
with-each = ["popup"]

[features]
default = ["clock"]
clock = []
popup = []
{planted}
"""

    def test_a_planted_feature_joins_the_matrix_with_no_other_change(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "src").mkdir()
            (root / "src" / "lib.rs").write_text("")
            manifest = root / "Cargo.toml"

            def listed(*mode):
                mode = mode or ("--list",)
                result = subprocess.run(
                    [sys.executable, str(SCRIPT), "--root", str(root), *mode, "scratch"],
                    capture_output=True, text=True, env={**os.environ, "CARGO_NET_OFFLINE": "true"})
                self.assertEqual(result.returncode, 0, result.stderr)
                return result.stdout

            manifest.write_text(self.MANIFEST.format(planted=""))
            self.assertNotIn("frost", listed())
            manifest.write_text(self.MANIFEST.format(planted="frost = []"))
            after = listed()
            self.assertIn("cargo " + alone("scratch", "frost"), after)
            self.assertIn("cargo " + alone("scratch", "popup,frost"), after)
            self.assertEqual(listed("--names").split(), ["clock", "frost", "popup"])

    def test_an_implicit_feature_of_an_optional_dependency_joins_the_matrix(self):
        """`cargo metadata` lists `leaf`, which has no `[features]` entry."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for crate in (root, root / "leaf"):
                (crate / "src").mkdir(parents=True)
                (crate / "src" / "lib.rs").write_text("")
            (root / "leaf" / "Cargo.toml").write_text('[package]\nname = "leaf"\nversion = "0.1.0"\n')
            (root / "Cargo.toml").write_text(
                '[package]\nname = "scratch"\nversion = "0.1.0"\n\n'
                '[dependencies]\nleaf = { path = "leaf", optional = true }\n')
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--root", str(root), "--list", "scratch"],
                capture_output=True, text=True, env={**os.environ, "CARGO_NET_OFFLINE": "true"})
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("cargo " + alone("scratch", "leaf"), result.stdout)


@unittest.skipIf(shutil.which("cargo") is None, "needs cargo for a real `cargo metadata`")
class ScootsSets(unittest.TestCase):
    """ci.yml does not call the script on scoot: each set rebuilds Smithay,
    so three jobs share the sets out, one clippy command each. A feature
    added to scoot must join them."""

    def test_ci_lints_every_feature_set_of_scoot(self):
        plan = subprocess.run([sys.executable, str(SCRIPT), "--list", "scoot"],
                              capture_output=True, text=True)
        self.assertEqual(plan.returncode, 0, plan.stderr)
        default, *others = plan.stdout.splitlines()
        self.assertEqual(default, "cargo " + clippy("scoot"))
        runs = {line.strip() for line in
                (ROOT / ".github" / "workflows" / "ci.yml").read_text().splitlines()}
        # The defaults are the workspace lint's.
        for command in ("cargo clippy --workspace --all-targets -- -D warnings", *others):
            with self.subTest(command=command):
                self.assertTrue(command in runs, f"no step of ci.yml runs `{command}`")


if __name__ == "__main__":
    unittest.main()
