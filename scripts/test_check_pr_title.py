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
        errors, warnings = self.check("chore(nix,ci,docs,deps,claude,lab): x", ["Cargo.lock"])
        self.assertEqual((errors, warnings), ([], []))

    def test_an_unknown_scope_only_warns(self):
        errors, warnings = self.check("fix(scoot,looks): x", ["crates/scoot/src/main.rs"])
        self.assertEqual(errors, [])
        self.assertEqual(len(warnings), 1)
        self.assertIn("`looks` is neither", warnings[0])
        _, warnings = self.check("fix(scoot,looks,site): x", ["crates/scoot/src/main.rs"])
        self.assertIn("`looks`, `site` are neither", warnings[0])

    def test_no_changed_paths_checks_only_the_title(self):
        self.assertEqual(self.check("docs: x", []), ([], []))
        self.assertTrue(self.check("nope: x", [])[0])


class Command(unittest.TestCase):
    """The script as CI runs it: title in the environment, paths on stdin."""

    def run_script(self, title, paths, *args):
        env = {k: v for k, v in os.environ.items() if k not in ("TITLE", "PR_NUMBER")}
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


BRANCH, REPO = "fix-bar", "scoot-sh/scoot"


def run(run_id, conclusion, status="completed", started="2026-12-15T10:00:00Z", branch=BRANCH, repo=REPO):
    return {
        "id": run_id,
        "status": status,
        "conclusion": conclusion,
        "created_at": "2026-12-15T00:00:00Z",
        "run_started_at": started,
        "head_branch": branch,
        "head_repository": {"full_name": repo},
    }


def full(*extra):
    """The jobs of a full run: pr-edit-carry skipped."""
    return [job(mod.CARRY_JOB, "skipped"), *extra]


def edit(carried, *extra):
    """The jobs of a title or body edit run: pr-edit-carry ran."""
    return [job(mod.CARRY_JOB, carried), job("linux", "skipped"), *extra]


class Carry(unittest.TestCase):
    """A title or body edit reruns only the title check and carries the newest full run's other results."""

    def verdict(self, runs, jobs, current=99):
        return mod.carry_verdict(runs, current, lambda run_id: jobs[run_id], BRANCH, REPO)

    def test_a_full_run_that_failed_only_on_the_title_carries_as_passed(self):
        runs = [run(1, "failure")]
        jobs = {1: full(job("changes", "success"), job(mod.TITLE_JOB, "failure"), job("ci-ok", "failure"), job("linux", "skipped"))}
        self.assertIsNone(self.verdict(runs, jobs))

    def test_a_run_from_before_the_carry_job_counts_as_full(self):
        self.assertIsNone(self.verdict([run(1, "success")], {1: [job("linux", "success")]}))

    def test_a_full_run_with_another_failed_job_fails(self):
        runs = [run(1, "failure")]
        jobs = {1: full(job(mod.TITLE_JOB, "success"), job("linux", "failure"), job("ci-ok", "failure"))}
        self.assertIn("linux", self.verdict(runs, jobs))
        jobs = {1: full(job(mod.TITLE_JOB, "success"), job("linux", "timed_out"), job("ci-ok", "failure"))}
        self.assertIn("linux", self.verdict(runs, jobs))

    def test_edit_runs_are_passed_over_for_the_newest_full_run(self):
        runs = [run(2, "success", started="2026-12-15T11:00:00Z"), run(1, "failure")]
        jobs = {2: edit("success"), 1: full(job("linux", "failure"))}
        self.assertIn("linux", self.verdict(runs, jobs))
        jobs = {2: edit("failure"), 1: full(job("linux", "success"))}
        self.assertIsNone(self.verdict(runs, jobs))

    def test_a_flake_re_run_to_green_unsticks_later_edits(self):
        # A fails on a flake, edit E1 carries the red, A is re-run green
        # (run_started_at moves), then edit E2 runs. E2 and a re-run of E1
        # must both carry A's green, never each other's red.
        a = run(1, "success", started="2026-12-15T12:00:00Z")
        e1 = run(2, "failure", started="2026-12-15T11:00:00Z")
        e2 = run(3, "success", started="2026-12-15T13:00:00Z")
        jobs = {1: full(job("linux", "success")), 2: edit("failure"), 3: edit("success")}
        self.assertIsNone(self.verdict([a, e1], jobs, current=3))
        e2_red = run(3, "failure", started="2026-12-15T13:00:00Z")
        jobs[3] = edit("failure")
        self.assertIsNone(self.verdict([a, e2_red], jobs, current=2))
        self.assertIsNone(self.verdict([a, e1, e2_red], jobs, current=4))

    def test_the_newest_run_is_judged_by_its_latest_start(self):
        runs = [run(1, "success", started="2026-12-15T12:00:00Z"), run(2, "failure", started="2026-12-15T11:00:00Z")]
        jobs = {1: full(job("linux", "success")), 2: full(job("linux", "failure"))}
        self.assertIsNone(self.verdict(runs, jobs))

    def test_a_cancelled_full_run_never_yields_to_an_older_pass(self):
        runs = [run(2, "cancelled", started="2026-12-15T11:00:00Z"), run(1, "success")]
        jobs = {2: full(job("linux", "cancelled")), 1: full(job("linux", "success"))}
        self.assertIn("cancelled", self.verdict(runs, jobs))

    def test_a_run_cancelled_before_any_job_is_passed_over(self):
        runs = [run(2, "cancelled", started="2026-12-15T11:00:00Z"), run(1, "success")]
        jobs = {2: [], 1: full(job("linux", "success"))}
        self.assertIsNone(self.verdict(runs, jobs))

    def test_runs_of_another_branch_or_fork_with_the_same_commit_are_ignored(self):
        runs = [
            run(3, "success", started="2026-12-15T12:00:00Z", branch="other"),
            run(2, "success", started="2026-12-15T12:00:00Z", repo="someone/scoot"),
            run(1, "failure"),
        ]
        jobs = {3: full(), 2: full(), 1: full(job("linux", "failure"))}
        self.assertIn("linux", self.verdict(runs, jobs))
        self.assertIn("no earlier", self.verdict(runs[:2], jobs))

    def test_an_earlier_run_still_going_fails(self):
        for status in ("in_progress", "queued"):
            self.assertIn("still", self.verdict([run(1, None, status=status)], {1: full()}))

    def test_a_job_still_going_in_a_finished_run_fails(self):
        runs = [run(1, "failure")]
        jobs = {1: full(job("linux", None, status="in_progress"))}
        self.assertIn("linux", self.verdict(runs, jobs))

    def test_a_full_run_that_never_ran_fails(self):
        for conclusion in ("action_required", "startup_failure", "timed_out", "stale", "neutral", "skipped"):
            self.assertIn(conclusion, self.verdict([run(1, conclusion)], {1: []}), conclusion)
        self.assertIn("no jobs", self.verdict([run(1, "success")], {1: []}))

    def test_no_earlier_full_run_fails(self):
        self.assertIn("no earlier", self.verdict([], {}))
        runs = [run(99, None, status="in_progress"), run(1, "cancelled"), run(2, "success")]
        self.assertIn("no earlier", self.verdict(runs, {1: [], 2: edit("success")}))


class CurrentTitle(unittest.TestCase):
    """A re-run replays its event's title, so the check asks the API for the current one."""

    def test_the_api_title_wins_over_the_event_title(self):
        env = {"PR_NUMBER": "7", "GITHUB_REPOSITORY": "scoot-sh/scoot", "TITLE": "fix: old"}
        seen = []
        title = mod.current_title(env, lambda repo, n: seen.append((repo, n)) or "fix(scoot): new")
        self.assertEqual(title, "fix(scoot): new")
        self.assertEqual(seen, [("scoot-sh/scoot", "7")])

    def test_the_event_title_is_the_fallback(self):
        def broken(repo, n):
            raise subprocess.CalledProcessError(1, "gh", stderr="HTTP 403")
        env = {"PR_NUMBER": "7", "GITHUB_REPOSITORY": "scoot-sh/scoot", "TITLE": "fix: old"}
        self.assertEqual(mod.current_title(env, broken), "fix: old")
        self.assertEqual(mod.current_title({"TITLE": "fix: old"}, broken), "fix: old")
        self.assertEqual(mod.current_title({"PR_NUMBER": "7; rm", "TITLE": "x"}, broken), "x")


class CarryWaits(unittest.TestCase):
    """An edit run waits for a full run still going, so its ci-ok lands after that run's."""

    def test_the_carry_waits_for_the_full_run_then_judges_it(self):
        states = iter(["in_progress", "in_progress", "completed"])
        sleeps = []

        def gh_json(path):
            if path.endswith("/runs/99"):
                return [{"workflow_id": 5}]
            if "/workflows/5/runs" in path:
                state = next(states)
                return [{"workflow_runs": [run(1, "success" if state == "completed" else None, status=state)]}]
            if path.startswith("repos/scoot-sh/scoot/actions/runs/1/jobs"):
                return [{"jobs": full(job("linux", "success"))}]
            raise AssertionError(path)

        env = {"GITHUB_REPOSITORY": REPO, "GITHUB_RUN_ID": "99", "HEAD_SHA": "a" * 40, "HEAD_REF": BRANCH, "HEAD_REPO": REPO}
        saved = (mod.gh_json, mod.time.sleep, dict(os.environ))
        try:
            mod.gh_json, mod.time.sleep = gh_json, sleeps.append
            os.environ.update(env)
            self.assertEqual(mod.carry(), 0)
        finally:
            mod.gh_json, mod.time.sleep = saved[0], saved[1]
            os.environ.clear()
            os.environ.update(saved[2])
        self.assertEqual(sleeps, [mod.CARRY_POLL_SECONDS] * 2)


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

    def test_an_edit_has_its_own_concurrency_group(self):
        group = re.search(r"^  group: (.*)$", self.text, re.MULTILINE).group(1)
        self.assertIn("${{ github.event.action == 'edited' && !github.event.changes.base && '-edit' || '' }}", group)
        self.assertRegex(self.text, r"(?m)^  cancel-in-progress: \$\{\{ github\.ref != 'refs/heads/main' \}\}$")
        # The same edit-only condition everywhere it is used.
        self.assertIn("github.event.action == 'edited' && !github.event.changes.base }}", self.job_block("pr-edit-carry"))
        self.assertIn("EDIT_ONLY: ${{ github.event.action == 'edited' && !github.event.changes.base }}", self.text)

    def test_the_carry_job_outlasts_its_wait(self):
        minutes = int(re.search(r"timeout-minutes: (\d+)", self.job_block("pr-edit-carry")).group(1))
        self.assertGreater(minutes * 60, mod.CARRY_WAIT_SECONDS + 5 * 60)

    def test_the_title_job_can_read_the_current_title(self):
        block = self.job_block("pr-title")
        self.assertIn("pull-requests: read", block)
        self.assertIn("PR_NUMBER: ${{ github.event.pull_request.number }}", block)

    def test_the_title_step_fails_when_git_diff_fails(self):
        block = self.job_block("pr-title")
        step = block[block.index("- name: Check the title"):]
        self.assertIn("shell: bash", step)

    def test_the_carry_knows_this_pull_request(self):
        block = self.job_block("pr-edit-carry")
        self.assertIn("HEAD_REF: ${{ github.event.pull_request.head.ref }}", block)
        self.assertIn("HEAD_REPO: ${{ github.event.pull_request.head.repo.full_name }}", block)


if __name__ == "__main__":
    unittest.main()
