#!/usr/bin/env python3
"""Tests for scripts/check-pr-title: the title's type and scope against the changed paths.

Run: python3 scripts/test_check_pr_title.py
"""
import importlib.machinery
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check-pr-title")
ROOT = SCRIPT.resolve().parents[1]
mod = importlib.machinery.SourceFileLoader("check_pr_title", str(SCRIPT)).load_module()


def workspace(tmp, crates):
    """A repo root whose crates/<dir>/Cargo.toml name the given packages."""
    root = Path(tmp)
    for directory, name in crates.items():
        (root / "crates" / directory).mkdir(parents=True)
        (root / "crates" / directory / "Cargo.toml").write_text(
            f'[package]\nname = "{name}"\nversion.workspace = true\n'
        )
    return root


class Check(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = workspace(
            self.tmp.name,
            {"scoot": "scoot", "scootbar": "scootbar", "scootui": "scootui", "bar-dir": "scoot-bar-pkg"},
        )

    def tearDown(self):
        self.tmp.cleanup()

    def check(self, title, paths):
        return mod.check(title, paths, self.root)

    # A title with a type outside CLAUDE.md's list fails.
    def test_a_type_outside_the_list_fails(self):
        for bad in ("feature(scoot): x", "revert(scoot): x", "Fix(scoot): x", 'Revert "fix(scoot): x"'):
            errors, _ = self.check(bad, ["crates/scoot/src/main.rs"])
            self.assertTrue(errors, bad)

    def test_every_listed_type_passes(self):
        for kind in ("feat", "fix", "perf", "refactor", "docs", "test", "build", "ci", "chore"):
            errors, _ = self.check(f"{kind}(scoot): x", ["crates/scoot/src/main.rs"])
            self.assertEqual(errors, [], kind)

    def test_a_title_that_is_not_a_conventional_commit_fails(self):
        for bad in ("fix scoot crash", "fix(scoot) x", "fix(scoot):", "fix(): x", "fix(scoot,): x", "fix(scoot):x"):
            errors, _ = self.check(bad, ["README.md"])
            self.assertTrue(errors, bad)

    # A changed crate's non-test code must be named in the scope.
    def test_a_crate_with_changed_code_missing_from_the_scope_fails(self):
        errors, _ = self.check(
            "fix(scoot): x",
            ["crates/scoot/src/main.rs", "crates/scootbar/src/bar.rs", "crates/scootui/Cargo.toml"],
        )
        self.assertEqual(len(errors), 1)
        self.assertIn("scootbar", errors[0])
        self.assertIn("scootui", errors[0])
        self.assertNotIn("`scoot`", errors[0])

    def test_no_scope_with_a_changed_crate_fails(self):
        errors, _ = self.check("chore: x", ["crates/scoot/src/main.rs"])
        self.assertTrue(errors)

    def test_every_changed_crate_in_the_scope_passes(self):
        errors, warnings = self.check(
            "fix(scoot, scootbar,scootui)!: x",
            ["crates/scoot/src/main.rs", "crates/scootbar/src/bar.rs", "crates/scootui/Cargo.toml"],
        )
        self.assertEqual((errors, warnings), ([], []))

    # The scope names the package from Cargo.toml, not the directory.
    def test_the_scope_takes_the_package_name_not_the_directory(self):
        errors, _ = self.check("fix(bar-dir): x", ["crates/bar-dir/src/lib.rs"])
        self.assertTrue(errors)
        self.assertIn("scoot-bar-pkg", errors[0])
        errors, warnings = self.check("fix(scoot-bar-pkg): x", ["crates/bar-dir/src/lib.rs"])
        self.assertEqual((errors, warnings), ([], []))

    def test_a_removed_crate_falls_back_to_its_directory(self):
        errors, _ = self.check("chore(scoot): x", ["crates/gone/src/lib.rs"])
        self.assertTrue(errors)
        self.assertIn("gone", errors[0])

    # A crate touched only by its tests may be left out.
    def test_a_crate_touched_only_by_tests_may_be_left_out(self):
        test_paths = [
            "crates/scootbar/tests/clock.rs",
            "crates/scootbar/tests/fixtures/a.png",
            "crates/scootbar/src/modules/tests/volume.rs",
            "crates/scootbar/src/modules/tests.rs",
            "crates/scootbar/src/modules/clock_tests.rs",
            "crates/scootbar/benches/draw.rs",
            "crates/scootbar/fuzz/fuzz_targets/payload.rs",
        ]
        for path in test_paths:
            errors, warnings = self.check("test(scoot): x", ["crates/scoot/src/main.rs", path])
            self.assertEqual((errors, warnings), ([], []), path)

    def test_test_code_beside_changed_code_still_needs_the_crate(self):
        errors, _ = self.check(
            "fix(scoot): x", ["crates/scoot/src/main.rs", "crates/scootbar/src/bar.rs", "crates/scootbar/tests/a.rs"]
        )
        self.assertTrue(errors)

    def test_code_that_only_looks_like_a_test_needs_the_crate(self):
        for path in (
            "crates/scootbar/src/testing.rs",
            "crates/scootbar/src/test_support.rs",
            "crates/scootbar/src/modules/clock/fuzz/mod.rs",
            "crates/scootbar/TESTING.md",
        ):
            errors, _ = self.check("fix(scoot): x", ["crates/scoot/src/main.rs", path])
            self.assertTrue(errors, path)

    # Areas that are not crates only warn.
    def test_an_area_missing_from_the_scope_only_warns(self):
        cases = {
            "nix/dev-shell.nix": "nix",
            "flake.nix": "nix",
            "flake.lock": "nix",
            ".github/workflows/ci.yml": "ci",
            "site/src/content/docs/index.mdx": "docs",
            "docs/versioning.md": "docs",
            ".claude/agents/scoot-reviewer.md": "claude",
        }
        for path, scope in cases.items():
            errors, warnings = self.check("fix(scoot): x", ["crates/scoot/src/main.rs", path])
            self.assertEqual(errors, [], path)
            self.assertEqual(len(warnings), 1, path)
            self.assertIn(f"`{scope}`", warnings[0], path)
            errors, warnings = self.check(f"fix(scoot,{scope}): x", ["crates/scoot/src/main.rs", path])
            self.assertEqual((errors, warnings), ([], []), path)

    def test_paths_outside_every_area_ask_for_nothing(self):
        errors, warnings = self.check(
            "chore: x", ["Cargo.lock", "Cargo.toml", "README.md", "scripts/x", "lab/src/a.ts", "crates/README.md"]
        )
        self.assertEqual((errors, warnings), ([], []))

    def test_the_extra_scopes_are_known(self):
        errors, warnings = self.check("chore(nix,ci,docs,deps,claude): x", ["Cargo.lock"])
        self.assertEqual((errors, warnings), ([], []))

    def test_an_unknown_scope_only_warns(self):
        errors, warnings = self.check("fix(scoot,lab): x", ["crates/scoot/src/main.rs"])
        self.assertEqual(errors, [])
        self.assertEqual(len(warnings), 1)
        self.assertIn("`lab`", warnings[0])

    def test_no_changed_paths_checks_only_the_title(self):
        self.assertEqual(self.check("docs: x", []), ([], []))
        self.assertTrue(self.check("nope: x", [])[0])


class Command(unittest.TestCase):
    """The script as CI runs it: title in the environment, paths on stdin."""

    def run_script(self, title, paths, *args):
        env = {k: v for k, v in os.environ.items() if k != "TITLE"}
        if title is not None:
            env["TITLE"] = title
        return subprocess.run(
            [str(SCRIPT), *args],
            input="".join(p + "\n" for p in paths),
            capture_output=True,
            text=True,
            env=env,
            cwd=ROOT,
        )

    def test_a_good_title_exits_zero_and_a_bad_one_annotates_and_fails(self):
        ok = self.run_script("fix(scoot): x", ["crates/scoot/src/main.rs"])
        self.assertEqual(ok.returncode, 0, ok.stdout + ok.stderr)
        bad = self.run_script("fix(scoot): x", ["crates/scootbar/src/main.rs"])
        self.assertEqual(bad.returncode, 1)
        self.assertIn("::error", bad.stdout)

    def test_a_warning_alone_exits_zero(self):
        out = self.run_script("fix(scoot): x", ["crates/scoot/src/main.rs", "flake.lock"])
        self.assertEqual(out.returncode, 0)
        self.assertIn("::warning", out.stdout)

    def test_the_title_is_data_never_shell(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "ran"
            title = f'fix(scoot): $(touch {marker}) `touch {marker}` ";touch {marker}"\n::error::x'
            out = self.run_script(title, ["crates/scoot/src/main.rs"])
            self.assertFalse(marker.exists())
            self.assertEqual(out.returncode, 1)  # a newline makes it malformed
            # The title is echoed with workflow-command characters escaped.
            self.assertNotIn("\n::error::x", out.stdout)

    def test_a_missing_title_fails(self):
        out = self.run_script(None, ["crates/scoot/src/main.rs"])
        self.assertNotEqual(out.returncode, 0)

    def test_the_real_workspace_package_names_are_scopes(self):
        names = mod.package_names(ROOT)
        self.assertIn("scoot", names.values())
        self.assertIn("scoot-ipc", names.values())
        out = self.run_script(
            "fix(scoot-ipc,scootbar): x", ["crates/scoot-ipc/src/lib.rs", "crates/scootbar/src/main.rs"]
        )
        self.assertEqual(out.returncode, 0, out.stdout)
        self.assertNotIn("::warning", out.stdout)


def job(name, conclusion, status="completed"):
    return {"name": name, "status": status, "conclusion": conclusion}


def run(run_id, conclusion, status="completed", created="2026-12-15T10:00:00Z"):
    return {"id": run_id, "status": status, "conclusion": conclusion, "created_at": created}


class Carry(unittest.TestCase):
    """A title or body edit reruns only the title check and carries the earlier run's other results."""

    def verdict(self, runs, jobs, current=99):
        return mod.carry_verdict(runs, current, lambda run_id: jobs[run_id])

    def test_an_earlier_run_that_failed_only_on_the_title_carries_as_passed(self):
        runs = [run(1, "failure")]
        jobs = {1: [job("changes", "success"), job(mod.TITLE_JOB, "failure"), job("ci-ok", "failure"), job("linux", "skipped")]}
        self.assertIsNone(self.verdict(runs, jobs))

    def test_an_earlier_run_with_another_failed_job_fails(self):
        runs = [run(1, "failure")]
        jobs = {1: [job(mod.TITLE_JOB, "success"), job("linux", "failure"), job("ci-ok", "failure")]}
        self.assertIn("linux", self.verdict(runs, jobs))
        jobs = {1: [job(mod.TITLE_JOB, "success"), job("linux", "timed_out"), job("ci-ok", "failure")]}
        self.assertIn("linux", self.verdict(runs, jobs))

    def test_an_earlier_edit_whose_carry_failed_still_fails(self):
        runs = [run(2, "failure", created="2026-12-15T11:00:00Z"), run(1, "success")]
        jobs = {
            2: [job(mod.TITLE_JOB, "success"), job(mod.CARRY_JOB, "failure"), job("linux", "skipped"), job("ci-ok", "failure")],
            1: [job("linux", "success")],
        }
        self.assertIn(mod.CARRY_JOB, self.verdict(runs, jobs))

    def test_the_newest_earlier_run_decides_and_cancelled_runs_are_passed_over(self):
        runs = [
            run(1, "failure", created="2026-12-15T09:00:00Z"),
            run(3, "cancelled", created="2026-12-15T12:00:00Z"),
            run(2, "success", created="2026-12-15T11:00:00Z"),
            run(99, None, status="in_progress", created="2026-12-15T13:00:00Z"),
        ]
        jobs = {2: [job("linux", "success"), job("ci-ok", "success")], 1: [job("linux", "failure")]}
        self.assertIsNone(self.verdict(runs, jobs))

    def test_an_earlier_run_still_going_fails(self):
        runs = [run(1, None, status="in_progress")]
        self.assertIn("still", self.verdict(runs, {}))
        runs = [run(1, None, status="queued")]
        self.assertIn("still", self.verdict(runs, {}))

    def test_a_job_still_going_in_a_finished_run_fails(self):
        runs = [run(1, "failure")]
        jobs = {1: [job("linux", None, status="in_progress")]}
        self.assertIn("linux", self.verdict(runs, jobs))

    def test_an_earlier_run_that_never_ran_fails(self):
        for conclusion in ("action_required", "startup_failure", "timed_out", "stale", "neutral", "skipped"):
            runs = [run(1, conclusion)]
            self.assertIn(conclusion, self.verdict(runs, {1: []}), conclusion)
        self.assertIn("no jobs", self.verdict([run(1, "success")], {1: []}))

    def test_no_earlier_run_fails(self):
        self.assertIn("no earlier", self.verdict([], {}))
        self.assertIn("no earlier", self.verdict([run(99, None, status="in_progress"), run(1, "cancelled")], {}))


class Workflow(unittest.TestCase):
    """How ci.yml wires the check: the title stays out of `run:`, and ci-ok waits on both jobs."""

    def setUp(self):
        self.text = (ROOT / ".github/workflows/ci.yml").read_text()

    def job_block(self, key):
        match = re.search(rf"^  {re.escape(key)}:\n(.*?)(?=^  [\w-]+:\n|\Z)", self.text, re.DOTALL | re.MULTILINE)
        self.assertIsNotNone(match, key)
        return match.group(1)

    def test_an_edited_pull_request_starts_the_workflow(self):
        trigger = re.search(r"^  pull_request:\n((?:    .*\n|\s*#.*\n)*)", self.text, re.MULTILINE).group(1)
        types = re.search(r"types:\s*\[([^\]]*)\]", trigger).group(1)
        self.assertEqual(
            {t.strip() for t in types.split(",")}, {"opened", "edited", "synchronize", "reopened"}
        )

    def test_the_title_reaches_the_script_through_env_only(self):
        for key in ("pr-title", "pr-edit-carry"):
            block = self.job_block(key)
            for run_line in re.findall(r"run: (.*)", block):
                self.assertNotIn("${{", run_line, key)
            self.assertNotRegex(block, r"run: \|[\s\S]*\$\{\{", key)
        self.assertIn("TITLE: ${{ github.event.pull_request.title }}", self.job_block("pr-title"))

    def test_both_jobs_run_on_pull_requests_only_and_ci_ok_needs_them(self):
        self.assertIn("github.event_name == 'pull_request'", self.job_block("pr-title"))
        self.assertIn("github.event.action == 'edited'", self.job_block("pr-edit-carry"))
        needs = self.job_block("ci-ok")
        self.assertIn("- pr-title\n", needs)
        self.assertIn("- pr-edit-carry\n", needs)

    def test_the_job_names_match_the_script(self):
        self.assertIn(f"name: {mod.TITLE_JOB}\n", self.job_block("pr-title"))
        self.assertIn(f"name: {mod.CARRY_JOB}\n", self.job_block("pr-edit-carry"))

    def test_an_edit_never_cancels_a_full_run(self):
        self.assertRegex(self.text, r"cancel-in-progress: \$\{\{[^}]*github\.event\.action != 'edited'")


if __name__ == "__main__":
    unittest.main()
