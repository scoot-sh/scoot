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

    # A title with a type outside the list fails.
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

    def test_a_package_in_blood_with_changed_code_must_be_named(self):
        for name in ("scootbar", "scootkit"):
            (self.root / "blood" / name).mkdir(parents=True)
            (self.root / "blood" / name / "package.blood").write_text("")
        paths = ["blood/scootbar/bar.blood", "blood/scootkit/reach.blood"]
        errors, _ = self.check("fix(scootbar): x", paths)
        self.assertEqual(len(errors), 1)
        self.assertIn("`scootkit`", errors[0])
        self.assertNotIn("`scootbar`", errors[0])
        for title in ("fix(scootbar,scootkit): x", "fix(blood): x"):
            self.assertEqual(self.check(title, paths), ([], []), title)
        quiet = ["blood/scootkit/reach_tests.blood", "blood/scootkit/README.md", "blood/bench/good-programs.sh", "blood/PORT.md"]
        self.assertEqual(self.check("fix(scootbar): x", [paths[0], *quiet]), ([], []))
        self.assertTrue(self.check("fix: x", paths)[0])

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


class HeadCommit(unittest.TestCase):
    """In the merge queue the check reads the queued squash commit's own subject."""

    def test_the_pr_number_suffix_is_dropped(self):
        self.assertEqual(mod.squash_title("fix(scoot): x (#1276)\n"), "fix(scoot): x")
        self.assertEqual(mod.squash_title("fix(scoot): keep (#12) here"), "fix(scoot): keep (#12) here")
        self.assertEqual(mod.squash_title("fix(scoot): x"), "fix(scoot): x")

    def commit(self, subject, path):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = workspace(tmp.name, {"scoot": "scoot", "scootbar": "scootbar"})
        git = ["git", "-C", str(root), "-c", "user.name=t", "-c", "user.email=t@t"]
        subprocess.run([*git, "init", "-q"], check=True)
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text("x\n")
        subprocess.run([*git, "add", "-A"], check=True)
        subprocess.run([*git, "commit", "-q", "-m", subject, "-m", "* a squashed commit"], check=True)
        return root

    def run_head(self, root, paths, title_env="fix(scootbar): the PR title, never read"):
        env = {k: v for k, v in os.environ.items() if k not in ("PR_NUMBER",)}
        env["TITLE"] = title_env
        return subprocess.run(
            [str(SCRIPT), "--head-commit"], input="".join(p + "\n" for p in paths),
            capture_output=True, text=True, env=env, cwd=root,
        )

    def test_a_good_squash_subject_passes(self):
        root = self.commit("fix(scootbar): x (#7)", "crates/scootbar/src/a.rs")
        out = self.run_head(root, ["crates/scootbar/src/a.rs"])
        self.assertEqual(out.returncode, 0, out.stdout)
        self.assertIn("title: fix(scootbar): x\n", out.stdout)

    def test_a_bad_squash_subject_fails_and_says_how_to_fix_it(self):
        # The PR's title (TITLE) would pass; the commit that lands is what counts.
        root = self.commit("fix(scoot): x (#7)", "crates/scootbar/src/a.rs")
        out = self.run_head(root, ["crates/scootbar/src/a.rs"])
        self.assertEqual(out.returncode, 1)
        self.assertIn("`scootbar`", out.stdout)
        self.assertIn("retitle the PR", out.stdout)
        self.assertIn("queue it again", out.stdout)

    def test_the_hint_is_only_for_the_queue(self):
        env = {k: v for k, v in os.environ.items() if k != "PR_NUMBER"}
        env["TITLE"] = "fix(scoot): x"
        out = subprocess.run(
            [str(SCRIPT)], input="crates/scootbar/src/a.rs\n", capture_output=True, text=True, env=env, cwd=ROOT
        )
        self.assertEqual(out.returncode, 1)
        self.assertNotIn("queue it again", out.stdout)


class OneCommitPullRequest(unittest.TestCase):
    """A one-commit PR is squashed under its commit's subject, so that is checked too."""

    PATHS = ["crates/scootbar/src/a.rs"]
    GOOD, BAD = "fix(scootbar): x", "fix(scoot): x"

    def merge_commit(self, subject):
        """A repository whose HEAD merges one commit, as a PR's checkout is."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = workspace(tmp.name, {"scoot": "scoot", "scootbar": "scootbar"})
        git = ["git", "-C", str(root), "-c", "user.name=t", "-c", "user.email=t@t"]
        for cmd in (
            ["init", "-q", "-b", "main"],
            ["commit", "-q", "--allow-empty", "-m", "chore: base"],
            ["checkout", "-q", "-b", "topic"],
            ["commit", "-q", "--allow-empty", "-m", subject],
            ["checkout", "-q", "main"],
            ["merge", "-q", "--no-ff", "-m", "Merge topic into main", "topic"],
        ):
            subprocess.run([*git, *cmd], check=True)
        return root

    def run_pr(self, root, title, commits):
        env = {k: v for k, v in os.environ.items() if k not in ("PR_NUMBER", "PR_COMMITS")}
        env["TITLE"] = title
        if commits is not None:
            env["PR_COMMITS"] = commits
        return subprocess.run(
            [str(SCRIPT)], input="".join(p + "\n" for p in self.PATHS),
            capture_output=True, text=True, env=env, cwd=root,
        )

    def test_the_subject_counts_only_when_the_pr_has_one_commit(self):
        for title in (self.GOOD, self.BAD):
            for subject in (self.GOOD, self.BAD):
                root = self.merge_commit(subject)
                for commits in ("1", "2", "11", "", None):
                    with self.subTest(title=title, subject=subject, commits=commits):
                        out = self.run_pr(root, title, commits)
                        bad = title == self.BAD or (commits == "1" and subject == self.BAD)
                        self.assertEqual(out.returncode, int(bad), out.stdout + out.stderr)

    def test_a_bad_subject_says_the_commit_is_what_lands(self):
        out = self.run_pr(self.merge_commit(self.BAD), self.GOOD, "1")
        self.assertIn(f"title: {self.BAD}\n", out.stdout)
        self.assertIn("one commit", out.stdout)
        self.assertNotIn("queue it again", out.stdout)

    def test_a_subject_that_is_the_title_is_checked_once(self):
        out = self.run_pr(self.merge_commit(self.BAD), self.BAD, "1")
        self.assertEqual(out.stdout.count("title: "), 1, out.stdout)
        self.assertNotIn("one commit", out.stdout)


class Workflow(unittest.TestCase):
    """How ci.yml wires the check: the title stays out of `run:`, and ci-ok needs the job."""

    def setUp(self):
        self.text = (ROOT / ".github/workflows/ci.yml").read_text()

    def job_block(self, key):
        match = re.search(rf"^  {re.escape(key)}:\n(.*?)(?=^  [\w-]+:\n|\Z)", self.text, re.DOTALL | re.MULTILINE)
        self.assertIsNotNone(match, key)
        return match.group(1)

    def test_the_title_reaches_the_script_through_env_only(self):
        block = self.job_block("pr-title")
        for run_line in re.findall(r"run: (.*)", block):
            self.assertNotIn("${{", run_line)
        for step in re.split(r"(?m)^      - ", block):
            self.assertNotRegex(step, r"run: \|[\s\S]*\$\{\{")
        self.assertIn("TITLE: ${{ github.event.pull_request.title }}", block)

    def test_it_runs_on_pull_requests_and_in_the_queue_and_ci_ok_needs_it(self):
        block = self.job_block("pr-title")
        self.assertIn("if: github.event_name == 'pull_request' || github.event_name == 'merge_group'\n", block)
        self.assertIn("- pr-title\n", self.job_block("ci-ok"))

    def test_it_is_not_gated_on_the_changed_paths(self):
        # Like repo-rules: a docs-only queue entry still checks its title.
        self.assertNotIn("needs:", self.job_block("pr-title"))

    def test_the_queue_checks_the_squash_commit(self):
        block = self.job_block("pr-title")
        self.assertIn('if [ "$GITHUB_EVENT_NAME" = merge_group ]; then', block)
        self.assertIn("scripts/check-pr-title --head-commit", block)
        self.assertIn("fetch-depth: 2", block)

    def test_no_edit_runs(self):
        # Retitles are caught in the queue; an edit run would hold a runner.
        self.assertNotRegex(self.text, r"\bedited\b")
        self.assertRegex(self.text, r"(?m)^  pull_request:\n(?!    types:)")

    def test_the_title_job_can_read_the_current_title(self):
        block = self.job_block("pr-title")
        self.assertIn("pull-requests: read", block)
        self.assertIn("PR_NUMBER: ${{ github.event.pull_request.number }}", block)

    def test_the_title_step_knows_how_many_commits_the_pr_has(self):
        block = self.job_block("pr-title")
        step = block[block.index("- name: Check the title"):]
        self.assertIn("PR_COMMITS: ${{ github.event.pull_request.commits }}", step)

    def test_the_title_step_fails_when_git_diff_fails(self):
        block = self.job_block("pr-title")
        step = block[block.index("- name: Check the title"):]
        self.assertIn("shell: bash", step)


if __name__ == "__main__":
    unittest.main()
