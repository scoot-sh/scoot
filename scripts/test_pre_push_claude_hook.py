#!/usr/bin/env python3
"""Tests for scripts/pre-push-claude-hook, the Claude Code PreToolUse hook
that runs the pre-push gate before an agent's `git push`.

Each test feeds the hook the JSON Claude Code sends on stdin. The checkout
is a throwaway repository whose scripts/pre-push is a stub that logs its
arguments and directory and exits with a planted code, and `git` on PATH
is a stub that logs, so a test sees exactly what the hook ran.

Run: python3 scripts/test_pre_push_claude_hook.py
"""
import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HOOK = ROOT / "scripts" / "pre-push-claude-hook"

# The stub gate: logs "<cwd>|<args>" and exits with the code in gate.rc,
# after printing the text in gate.out and sleeping gate.sleep seconds.
STUB_GATE = """import os, sys, time
state = {state!r}
def read(name, default=""):
    try:
        return open(os.path.join(state, name)).read()
    except OSError:
        return default
open(os.path.join(state, "gate.log"), "a").write(os.getcwd() + "|" + " ".join(sys.argv[1:]) + "\\n")
time.sleep(float(read("gate.sleep", "0")))
sys.stdout.write(read("gate.out"))
sys.exit(int(read("gate.rc", "0")))
"""

GATE_FAILURE = """ok   repo rules (1.9s)
FAIL cargo fmt (scoot) (1.8s)
     Diff in crates/scoot/src/cli.rs
FAIL PR title (fix(scoot): x) (0.0s)
     the title does not name scootbar
pre-push: 2 changed file(s) since origin/main, 1.9s
pre-push: a check failed; fix it, or push with --no-verify to skip the hook
"""


def executable(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


class Hook(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name).resolve()
        self.state, self.bin = base / "state", base / "bin"
        self.state.mkdir()
        self.repo = self.checkout(base / "repo")
        self.other = self.checkout(base / "worktree")
        (self.repo / "sub" / "dir").mkdir(parents=True)
        self.plain = base / "plain"  # a git checkout that is not scoot
        (self.plain / ".git").mkdir(parents=True)
        executable(self.bin / "git", f'#!/bin/sh\necho "git $*" >>"{self.state}/git.log"\n')
        self.env = dict(os.environ)
        self.env["PATH"] = f"{self.bin}{os.pathsep}{self.env.get('PATH', '')}"
        self.env.pop("SCOOT_PR_TITLE", None)
        self.env.pop("SCOOT_PRE_PUSH_HOOK_TIMEOUT", None)

    def tearDown(self):
        self.tmp.cleanup()

    def checkout(self, path):
        """A scoot checkout: a .git (a file, as in a worktree, for variety
        does not matter to the hook) and a stub scripts/pre-push."""
        (path / ".git").mkdir(parents=True)
        executable(path / "scripts" / "pre-push", STUB_GATE.format(state=str(self.state)))
        return path

    def plant(self, rc=0, out="", sleep=None):
        (self.state / "gate.rc").write_text(str(rc))
        (self.state / "gate.out").write_text(out)
        if sleep is not None:
            (self.state / "gate.sleep").write_text(str(sleep))

    def hook(self, command=None, cwd=None, payload=None, raw=None, env=None):
        if raw is None:
            if payload is None:
                payload = {
                    "session_id": "s", "hook_event_name": "PreToolUse", "tool_name": "Bash",
                    "cwd": str(cwd or self.repo),
                    "tool_input": {"command": command, "description": "run it"},
                }
            raw = json.dumps(payload)
        return subprocess.run([str(HOOK)], input=raw, capture_output=True, text=True,
                              env=env or self.env, timeout=60)

    def gate_runs(self):
        log = self.state / "gate.log"
        return log.read_text().splitlines() if log.exists() else []

    def git_calls(self):
        log = self.state / "git.log"
        return log.read_text().splitlines() if log.exists() else []

    def assert_gated(self, command, where=None, cwd=None):
        result = self.hook(command, cwd=cwd)
        self.assertEqual(result.returncode, 0, result.stderr)
        runs = self.gate_runs()
        self.assertEqual(len(runs), 1, f"{command!r}: gate runs {runs}")
        self.assertEqual(runs[0].split("|")[0], str(where or self.repo), command)
        self.assertIn("--quick", runs[0].split("|")[1].split(), command)
        (self.state / "gate.log").unlink()

    def assert_passed_through(self, command, cwd=None):
        result = self.hook(command, cwd=cwd)
        self.assertEqual(result.returncode, 0, f"{command!r}: {result.stderr}")
        self.assertEqual(self.gate_runs(), [], command)

    # -- a push runs the gate first ------------------------------------------

    def test_a_git_push_runs_the_quick_gate_in_the_commands_checkout(self):
        self.assert_gated("git push")
        self.assert_gated("git push -u origin HEAD")

    def test_every_way_of_chaining_a_push_runs_the_gate(self):
        for command in (
            "cargo fmt && git push",
            "cargo fmt; git push origin topic",
            "false || git push",
            "git status | cat && git push",
            "git add -A\ngit push",
            "SCOOT_KACHE=1 git push",
            "env FOO=1 git push",
            "command git push",
            "timeout 60 git push",
            "(git push)",
            "git --no-pager push",
            "git -c push.default=current push",
            "echo a#b && git push",
            "git push # comment",
            "git push --dry-run",
            "bash -c 'git push'",
            "sh -c \"cd sub && git push\"",
        ):
            with self.subTest(command=command):
                self.assert_gated(command)

    def test_the_gate_runs_in_the_checkout_cd_or_dash_c_names(self):
        self.assert_gated(f"cd {self.other} && git push", where=self.other)
        self.assert_gated(f"git -C {self.other} push", where=self.other)
        self.assert_gated("git -C sub/dir push", where=self.repo)
        self.assert_gated("cd sub && cd dir && git push", where=self.repo)
        self.assert_gated(f"cd {self.other}; git push", where=self.other)
        self.assert_gated("git push", where=self.other, cwd=self.other / "scripts")
        self.env["SCOOT_TEST_WORKTREE"] = str(self.other)
        self.assert_gated('cd "$SCOOT_TEST_WORKTREE" && git push', where=self.other)

    def test_pushes_in_two_checkouts_run_both_gates(self):
        result = self.hook(f"git push && git -C {self.other} push")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(sorted(r.split("|")[0] for r in self.gate_runs()),
                         sorted([str(self.repo), str(self.other)]))

    # -- the gate's verdict ---------------------------------------------------

    def test_a_failing_gate_blocks_the_push_and_names_the_failed_checks(self):
        self.plant(rc=1, out=GATE_FAILURE)
        result = self.hook("git push")
        self.assertEqual(result.returncode, 2, result.stderr)
        first = result.stderr.splitlines()[0]
        self.assertIn("cargo fmt (scoot)", first)
        self.assertIn("PR title", first)
        self.assertIn("Diff in crates/scoot/src/cli.rs", result.stderr)
        self.assertIn("the title does not name scootbar", result.stderr)
        self.assertEqual(result.stdout, "")

    def test_a_failure_in_one_of_two_checkouts_blocks(self):
        self.plant(rc=1, out=GATE_FAILURE)
        result = self.hook(f"git push && git -C {self.other} push")
        self.assertEqual(result.returncode, 2, result.stderr)

    def test_a_passing_skipping_or_warning_gate_lets_the_push_go(self):
        for rc, out in ((0, "ok   repo rules (1.9s)\n"),
                        (3, "skip cargo fmt (scoot) (0.0s)\n     rustfmt not found on PATH\n"),
                        (0, "warn feature matrix (scootbar) (0.0s)\n     run it\n")):
            with self.subTest(rc=rc, out=out):
                self.plant(rc=rc, out=out)
                result = self.hook("git push")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stdout, "")

    # -- everything else passes at once --------------------------------------

    def test_commands_without_push_pass_before_python_git_or_the_gate_start(self):
        # Most Bash commands: the shell front end answers alone. A python3
        # on PATH that logs proves Python never starts.
        quiet = Path(self.tmp.name) / "quiet-bin"
        executable(quiet / "python3", f'#!/bin/sh\necho "python3 $*" >>"{self.state}/python.log"\n')
        env = dict(self.env, PATH=f"{quiet}{os.pathsep}{self.env['PATH']}")
        for command in ("cargo build --workspace", "git status", "ls -la", "", "git commit -m 'Push'"):
            with self.subTest(command=command):
                result = self.hook(command, env=env)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stdout + result.stderr, "")
        self.assertFalse((self.state / "python.log").exists())
        self.assertEqual(self.gate_runs(), [])
        self.assertEqual(self.git_calls(), [])
        # The same python3 stub does see a command that holds "push".
        self.hook("git push", env=env)
        self.assertTrue((self.state / "python.log").exists())

    def test_commands_that_only_mention_push_pass_without_the_gate(self):
        for command in (
            'echo "git push"',
            "echo git push",
            "git log --grep push",
            "grep -rn 'git push' dev/",
            'git commit -m "docs: say when to git push"',
            "git stash push -m wip",
            "printf '%s\\n' 'cd x && git push'",
            "cat <<'EOF'\ngit push\nEOF",
            "rg push",
            "pushd /tmp",
            "# git push once this passes\ncargo test",
        ):
            with self.subTest(command=command):
                self.assert_passed_through(command)
        self.assertEqual(self.git_calls(), [])

    def test_no_verify_bypasses_the_gate_like_the_git_hook(self):
        self.assert_passed_through("git push --no-verify")
        self.assert_passed_through("git push origin HEAD --no-verify")

    def test_a_push_outside_a_scoot_checkout_passes_through(self):
        self.assert_passed_through("git push", cwd=self.plain)
        self.assert_passed_through(f"cd {self.plain} && git push")
        self.assert_passed_through("git push", cwd=Path(self.tmp.name))

    def test_a_tool_other_than_bash_passes_through(self):
        result = self.hook(payload={"tool_name": "Write", "cwd": str(self.repo),
                                    "tool_input": {"content": "git push"}})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.gate_runs(), [])

    # -- bad input never blocks ----------------------------------------------

    def assert_fails_open(self, result, why):
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("not checked", result.stderr)
        self.assertIn(why, result.stderr)

    def test_malformed_json_fails_open_and_says_so(self):
        self.assert_fails_open(self.hook(raw="{not json git push"), "input")
        self.assert_fails_open(self.hook(raw='["git push"]'), "input")
        self.assert_fails_open(
            self.hook(payload={"tool_name": "Bash", "cwd": str(self.repo),
                               "tool_input": {"command": ["git", "push"]}}), "input")
        self.assertEqual(self.gate_runs(), [])

    def test_an_unparseable_command_with_a_push_still_runs_the_gate(self):
        # When in doubt, check: an unbalanced quote is not a reason to skip.
        self.assert_gated("git push 'unterminated")

    def test_a_missing_working_directory_fails_open(self):
        self.assert_fails_open(self.hook("git push", cwd=Path(self.tmp.name) / "gone"),
                               "directory")
        self.assert_fails_open(
            self.hook(payload={"tool_name": "Bash", "tool_input": {"command": "git push"}}),
            "directory")
        self.assertEqual(self.gate_runs(), [])

    def test_a_gate_that_cannot_run_fails_open(self):
        self.plant(rc=2, out="pre-push: no merge base with origin/main\n")
        self.assert_fails_open(self.hook("git push"), "no merge base")

    def test_a_gate_that_crashes_fails_open(self):
        # A traceback exits 1 too, but names no failed check: not a verdict.
        self.plant(rc=1, out="Traceback (most recent call last):\nboom\n")
        self.assert_fails_open(self.hook("git push"), "boom")
        self.plant(rc=7, out="what\n")
        self.assert_fails_open(self.hook("git push"), "exit 7")

    def test_a_gate_that_hangs_is_stopped_and_fails_open(self):
        self.plant(rc=1, out=GATE_FAILURE, sleep=30)
        self.env["SCOOT_PRE_PUSH_HOOK_TIMEOUT"] = "1"
        self.assert_fails_open(self.hook("git push"), "1 s")

    def test_a_gate_that_is_not_executable_still_runs(self):
        (self.repo / "scripts" / "pre-push").chmod(0o644)
        self.assert_gated("git push")

    # -- the commit made in the same command ----------------------------------

    def test_a_commit_in_the_same_command_gives_the_gate_its_subject(self):
        cases = {
            'git commit -m "fix(scoot): x" && git push': ["--next-subject", "fix(scoot): x"],
            "git commit -am 'feat(scootbar): y\n\nbody' && git push":
                ["--next-subject", "feat(scootbar): y"],
            "git commit --message='docs: z' && git push": ["--next-subject", "docs: z"],
            "git add -A && git commit -q -m \"$(cat <<'EOF'\nci(ci): heredoc\n\nbody\nEOF\n)\" && git push":
                ["--next-subject", "ci(ci): heredoc"],
            'git commit --amend -m "fix(scoot): amended" && git push':
                ["--amended-subject", "fix(scoot): amended"],
            'git commit -m "fix(scoot): here" && git -C sub/dir push':
                ["--next-subject", "fix(scoot): here"],
        }
        for command, expected in cases.items():
            with self.subTest(command=command):
                self.hook(command)
                runs = self.gate_runs()
                self.assertEqual(len(runs), 1, runs)
                self.assertIn(" ".join(expected), runs[0])
                (self.state / "gate.log").unlink()

    def test_a_commit_after_the_push_or_without_a_message_is_not_passed(self):
        for command in ('git push && git commit -m "fix: later"', "git commit && git push",
                        f'git -C {self.other} commit -m "fix: elsewhere" && git push',
                        "git commit --amend --no-edit && git push"):
            with self.subTest(command=command):
                self.hook(command)
                runs = self.gate_runs()
                self.assertEqual(len(runs), 1, runs)
                self.assertNotIn("subject", runs[0])
                (self.state / "gate.log").unlink()

    def test_a_title_set_on_the_push_goes_to_the_gate(self):
        self.hook("SCOOT_PR_TITLE='fix(scoot): the title' git push")
        self.assertIn("--title fix(scoot): the title", self.gate_runs()[0])

    # -- the front end never blocks by accident -----------------------------

    def test_a_missing_python_body_fails_open_not_blocked(self):
        # python3 exits 2 on a missing script, and 2 would block: the front
        # end checks first.
        front = Path(self.tmp.name) / "lonely" / "pre-push-claude-hook"
        executable(front, HOOK.read_text())
        result = subprocess.run([str(front)], input=json.dumps(
            {"tool_name": "Bash", "cwd": str(self.repo), "tool_input": {"command": "git push"}}),
            capture_output=True, text=True, env=self.env, timeout=60)
        self.assert_fails_open(result, "pre-push-claude-hook.py")

    def test_a_python_that_dies_fails_open(self):
        broken = Path(self.tmp.name) / "broken-bin"
        executable(broken / "python3", "#!/bin/sh\nkill -9 $$\n")
        env = dict(self.env, PATH=f"{broken}{os.pathsep}{self.env['PATH']}")
        self.assert_fails_open(self.hook("git push", env=env), "python3 exited 137")


if __name__ == "__main__":
    unittest.main()
