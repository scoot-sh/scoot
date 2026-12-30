#!/usr/bin/env python3
"""Tests for scripts/pre-push-claude-hook, the Claude Code PreToolUse hook
that runs the pre-push gate before an agent's `git push`.

Each test feeds the hook the JSON Claude Code sends on stdin. The checkout
is a throwaway repository whose scripts/pre-push is a stub that logs its
arguments and directory and exits with a planted code, and `git` on PATH
logs its arguments before it runs, so a test sees what the hook ran.

Run: python3 scripts/test_pre_push_claude_hook.py
"""
import json
import os
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

import parallel_tests

ROOT = Path(__file__).resolve().parent.parent
HOOK = ROOT / "scripts" / "pre-push-claude-hook"

# The stub gate: logs "<cwd>|<args>", prints the text in gate.out and exits
# with the code in gate.rc. With gate.sleep it first starts a check that
# holds its output open, logs the check's pid, and waits that many seconds.
# A file in the checkout's own directory of the state wins.
STUB_GATE = """import os, subprocess, sys, time
state = {state!r}
def read(name, default=""):
    for path in (os.path.join(state, os.path.basename(os.getcwd()), name), os.path.join(state, name)):
        if os.path.exists(path):
            return open(path).read()
    return default
open(os.path.join(state, "gate.log"), "a").write(os.getcwd() + "|" + " ".join(sys.argv[1:]) + "\\n")
open(os.path.join(state, "gate.env"), "w").write(os.environ.get("SCOOT_PRE_PUSH_TRACKED", ""))
if seconds := read("gate.sleep"):
    check = subprocess.Popen(["sleep", seconds])
    open(os.path.join(state, "check.pid"), "w").write(str(check.pid))
    time.sleep(float(seconds))
sys.stdout.write(read("gate.out"))
sys.exit(int(read("gate.rc", "0")))
"""

GATE_FAILURE = """ok   repo rules (1.9s)
FAIL nix fmt (1 file(s)) (1.8s)
     Diff in blood/scoot/help.blood
FAIL PR title (fix(scoot): x) (0.0s)
     the title does not name scootbar
pre-push: 2 changed file(s) since origin/main, 1.9s
pre-push: a check failed; fix it, or push with --no-verify to skip the hook
"""


def executable(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


def git(cwd, *args):
    return subprocess.run(["git", "-C", str(cwd), "-c", "user.name=t", "-c", "user.email=t@t",
                           *args], check=True, capture_output=True, text=True).stdout


def gone(pid):
    """Whether the process ends (a zombie has) within a few seconds."""
    for _ in range(250):
        state = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout
        if state.strip()[:1] in ("", "Z"):
            return True
        time.sleep(0.02)
    return False


class Hook(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name).resolve()
        self.state, self.bin = base / "state", base / "bin"
        self.state.mkdir()
        self.repo, self.other = base / "repo", base / "worktree"
        self.plain = base / "plain"  # a git checkout that is not scoot
        for path in (self.repo, self.plain):
            git(base, "init", "-q", "-b", "main", str(path))
        executable(self.repo / "scripts" / "pre-push", STUB_GATE.format(state=str(self.state)))
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore: base")
        git(self.repo, "checkout", "-q", "-b", "topic")
        git(self.repo, "commit", "-q", "--allow-empty", "-m", "docs: topic")
        git(self.repo, "worktree", "add", "-q", "-b", "other", str(self.other))
        git(self.repo, "tag", "v1.0", "main")
        (self.repo / "sub" / "dir").mkdir(parents=True)
        executable(self.bin / "git", f'#!/bin/sh\necho "git $*" >>"{self.state}/git.log"\n'
                                     f'exec {shutil.which("git")} "$@"\n')
        self.env = dict(os.environ)
        self.env["PATH"] = f"{self.bin}{os.pathsep}{self.env.get('PATH', '')}"
        self.env.pop("SCOOT_PR_TITLE", None)
        self.env.pop("SCOOT_PRE_PUSH_HOOK_TIMEOUT", None)

    def tearDown(self):
        self.tmp.cleanup()

    def plant(self, rc=0, out="", sleep=None, checkout=None):
        """What the stub gate does, in every checkout or in this one."""
        state = self.state / checkout.name if checkout else self.state
        state.mkdir(exist_ok=True)
        (state / "gate.rc").write_text(str(rc))
        (state / "gate.out").write_text(out)
        if sleep is not None:
            (state / "gate.sleep").write_text(str(sleep))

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
            "nix fmt && git push",
            "nix fmt; git push origin topic",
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
            "bash -lc 'git push'",
            "/usr/bin/git push",
            "nice -n 10 git push",
            "timeout -k 5 60 git push",
            "timeout --signal KILL --kill-after 5 60 git push",
            "git push 2>&1 | tail -5",
            "git push>push.log",
            "if scripts/blood-test; then git push; fi",
            "for r in a b; do git push $r; done",
            "! git push",
            "{ git push; }",
            "git \\\n  push origin HEAD",
            "# don't wait\ngit push\n# it's done",
            "echo $((1 << 2))\ngit push",
            "cat <<EOF\ndon't\nEOF\ngit push",
            "git push origin HEAD :old",
            "git push -o ci.skip origin HEAD",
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
        for command in (f"cd '{self.other}' && git push",
                        f"WT={self.other}; cd $WT && git push",
                        f'export WT={self.other}\ngit -C "${{WT}}" push',
                        f"git -C {self.other} \\\n  push",
                        f"bash -c 'cd {self.other} && git push'"):
            with self.subTest(command=command):
                self.assert_gated(command, where=self.other)
        for command in (f"(cd {self.other} && git status); git push",
                        f"cd {self.other} && git fetch && cd - && git push",
                        f"pushd {self.other}; git fetch; popd; git push",
                        'cd "$(git rev-parse --show-toplevel)" && git push',
                        "cd $(git rev-parse --show-toplevel) && git push"):
            with self.subTest(command=command):
                self.assert_gated(command, where=self.repo, cwd=self.repo / "sub")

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
        self.assertIn("nix fmt (1 file(s))", first)
        self.assertIn("PR title", first)
        self.assertIn("Diff in blood/scoot/help.blood", result.stderr)
        self.assertIn("the title does not name scootbar", result.stderr)
        self.assertEqual(result.stdout, "")

    def test_a_block_says_the_gate_ran_before_the_command(self):
        # `nix fmt && git push` is checked unformatted: the agent has to
        # know that its fix has not run.
        self.plant(rc=1, out=GATE_FAILURE)
        self.assertIn("Nothing in this command has run", self.hook("nix fmt && git push").stderr)

    def test_a_failure_in_either_of_two_checkouts_blocks(self):
        outcomes = {"pass": (0, ""), "block": (1, GATE_FAILURE), "broken": (2, "no merge base\n")}
        for first in outcomes:
            for second in outcomes:
                with self.subTest(first=first, second=second):
                    for checkout, (rc, out) in ((self.repo, outcomes[first]),
                                                (self.other, outcomes[second])):
                        self.plant(rc, out, checkout=checkout)
                    result = self.hook(f"git push && git -C {self.other} push")
                    expected = (2 if "block" in (first, second)
                                else 1 if "broken" in (first, second) else 0)
                    self.assertEqual(result.returncode, expected, result.stderr)

    def test_only_exit_1_with_a_failed_check_blocks(self):
        for rc in (0, 1, 2, 3, 7, 20):
            for out in (GATE_FAILURE, "", "warn FAIL is only mentioned\n"):
                with self.subTest(rc=rc, out=out):
                    self.plant(rc, out)
                    expected = (2 if rc == 1 and out == GATE_FAILURE else 0 if rc in (0, 3) else 1)
                    self.assertEqual(self.hook("git push").returncode, expected)

    def test_a_passing_skipping_or_warning_gate_lets_the_push_go(self):
        for rc, out in ((0, "ok   repo rules (1.9s)\n"),
                        (3, "skip nix fmt (1 file(s)) (0.0s)\n     nixfmt not found on PATH\n"),
                        (0, "warn feature matrix (scootbar) (0.0s)\n     run it\n")):
            with self.subTest(rc=rc, out=out):
                self.plant(rc=rc, out=out)
                result = self.hook("git push")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stdout, "")

    def test_gates_of_one_command_share_the_time_limit(self):
        # Each gate alone fits in the limit; both do not.
        self.plant(sleep=1.5)
        self.env["SCOOT_PRE_PUSH_HOOK_TIMEOUT"] = "2.5"
        self.assert_fails_open(self.hook(f"git push; git -C {self.other} push"), "in time")

    # -- everything else passes at once --------------------------------------

    def test_commands_without_push_pass_before_python_git_or_the_gate_start(self):
        # Most Bash commands: the shell front end answers alone. A python3
        # on PATH that logs proves Python never starts.
        quiet = Path(self.tmp.name) / "quiet-bin"
        executable(quiet / "python3", f'#!/bin/sh\necho "python3 $*" >>"{self.state}/python.log"\n')
        env = dict(self.env, PATH=f"{quiet}{os.pathsep}{self.env['PATH']}")
        for command in ("nix build", "git status", "ls -la", "", "git commit -m 'Push'"):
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
            "git commit -m \"$(cat <<'EOF'\ndocs: \"x\"\n\nsay \"\ngit push\n\" or \\\\\nEOF\n)\"",
            "rg push",
            "pushd /tmp",
            "# git push once this passes\nscripts/blood-test",
        ):
            with self.subTest(command=command):
                self.assert_passed_through(command)
        self.assertEqual(self.git_calls(), [])

    def test_no_verify_bypasses_the_gate_like_the_git_hook(self):
        self.assert_passed_through("git push --no-verify")
        self.assert_passed_through("git push origin HEAD --no-verify")
        self.assert_passed_through("git push 2>&1 --no-verify")
        self.assert_passed_through("git push \\\n  --no-verify")

    def test_no_verify_bypasses_only_its_own_push(self):
        for command in (f"git -C {self.other} push --no-verify; git push",
                        f"git push; git -C {self.other} push --no-verify",
                        "git commit --no-verify -m 'docs: x' && git push"):
            with self.subTest(command=command):
                self.assert_gated(command)

    def test_a_push_that_only_deletes_branches_passes_through(self):
        self.assert_passed_through("git push origin --delete old")
        self.assert_passed_through("git push -d origin old")
        self.assert_passed_through("git push origin :old :older 2>&1")

    def test_a_push_of_only_tags_passes_through(self):
        for command in ("git push --tags", "git push origin --tags", "git push origin v1.0",
                        "git push origin tag v1.0", "git push origin refs/tags/v1.0",
                        "git push origin HEAD:refs/tags/v2.0",
                        "git tag -a v2.0 -m 'scoot 2.0' && git push origin v2.0",
                        "git tag -m 'scoot 2.0' v2.0 && git push origin v2.0",
                        "git tag -f v1.0 && git push origin v1.0"):
            with self.subTest(command=command):
                self.assert_passed_through(command)
        self.assert_gated("git push origin HEAD v1.0")
        self.assert_gated("git push --tags origin topic")
        self.assert_gated("git push --follow-tags")

    def test_a_help_request_passes_through(self):
        self.assert_passed_through("git push -h")
        self.assert_passed_through("git push --help")

    # -- what the push sends --------------------------------------------------

    def test_a_push_of_what_is_checked_out_runs_the_gate(self):
        for command in ("git push origin topic", "git push -u origin topic:renamed",
                        "git push origin +refs/heads/topic", "git push origin @",
                        "git push --repo origin", "git push -o x origin topic",
                        'git push origin "$(git branch --show-current)"',
                        "git push -u origin $(git rev-parse --abbrev-ref HEAD)",
                        "B=topic; git push origin $B",
                        f"git push origin {git(self.repo, 'rev-parse', 'HEAD').strip()}",
                        "git push origin other",  # another name for the same commit
                        "git checkout topic && git push",
                        "git checkout -- scripts && git push",
                        "git checkout main -- scripts && git push",
                        "git checkout -b new && git commit -m 'docs: x' && git push -u origin new",
                        "git switch -c new && git push -u origin new"):
            with self.subTest(command=command):
                self.assert_gated(command)

    def test_a_push_of_another_ref_is_not_checked_and_says_so(self):
        for command, name in (("git push origin main", "main"),
                              ("git push origin main:topic", "main"),
                              ("git push origin gone", "gone"),
                              ('git push origin "$UNSET_BRANCH"', "$UNSET_BRANCH"),
                              ("git commit -m 'docs: x' && git push origin other", "other"),
                              ("git checkout main && git push", "main"),
                              # A lone name may be a branch or a directory.
                              ("git switch scripts && git push", "scripts"),
                              ("git checkout scripts && git push", "scripts"),
                              # Only a new name is a tag the command makes.
                              ("git tag rel main && git push origin main", "main"),
                              ("git switch - && git push", "-"),
                              ("git checkout -b new main && git push", "new")):
            with self.subTest(command=command):
                self.assert_fails_open(self.hook(command), f"it sends {name}")
                self.assertEqual(self.gate_runs(), [])

    def test_a_push_of_head_and_another_ref_checks_head_and_names_the_other(self):
        for refs, name in (("HEAD main", "main"), (":", "every matching branch"),
                           ("--all", "every branch")):
            for rc, expected in ((0, 1), (1, 2)):
                with self.subTest(refs=refs, rc=rc):
                    self.plant(rc, GATE_FAILURE if rc else "")
                    result = self.hook(f"git push origin {refs}")
                    self.assertEqual(result.returncode, expected, result.stderr)
                    self.assertIn(f"not checked: it sends {name}", result.stderr)
                    self.assertEqual(len(self.gate_runs()), 1)
                    (self.state / "gate.log").unlink()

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

    def test_json_on_several_lines_is_read_whole(self):
        event = {"tool_name": "Bash", "cwd": str(self.repo), "tool_input": {"command": "git push"}}
        self.hook(raw=json.dumps(event, indent=2))
        self.hook(raw=json.dumps(event) + "\n")
        self.assertEqual(len(self.gate_runs()), 2)

    def test_an_unparseable_command_with_a_push_still_runs_the_gate(self):
        # When in doubt, check: an unbalanced quote is not a reason to skip.
        self.assert_gated("git push 'unterminated")
        self.assert_gated("git add -A\ngit push 'unterminated")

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
        started = time.monotonic()
        # Two gates share the limit, so the settings entry's timeout holds.
        self.assert_fails_open(self.hook(f"git push; git -C {self.other} push"), "in time")
        self.assertLess(time.monotonic() - started, 15)
        # The check the gate started, which held its output open, is gone.
        self.assertTrue(gone((self.state / "check.pid").read_text()))

    def test_a_time_limit_that_is_no_number_of_seconds_is_the_default(self):
        # nan never runs out and inf cannot be waited for.
        self.plant()
        for limit in ("nan", "inf", "-inf", "1e300", "-1", "soon", ""):
            with self.subTest(limit=limit):
                self.env["SCOOT_PRE_PUSH_HOOK_TIMEOUT"] = limit
                result = self.hook("git push")
                self.assertEqual((result.returncode, result.stderr), (0, ""))
        self.env["SCOOT_PRE_PUSH_HOOK_TIMEOUT"] = "0"
        self.assert_fails_open(self.hook("git push"), "in time")

    def test_stopping_the_hook_or_its_time_limit_stops_the_real_gate_and_its_checks(self):
        # The real gate, with a check that never ends by itself.
        shutil.copy(ROOT / "scripts" / "pre-push", self.repo / "scripts" / "pre-push")
        pids, scratch = self.state / "pids", self.state / "tmp"
        scratch.mkdir()
        executable(self.repo / "scripts" / "check-repo-rules",
                   f'#!/bin/sh\nsleep 60 &\necho $PPID $$ $! >>"{pids}"\nwait\n')
        git(self.repo, "update-ref", "refs/remotes/origin/main", "main")
        event = json.dumps({"tool_name": "Bash", "cwd": str(self.repo),
                            "tool_input": {"command": "git add -A && git commit -m 'ci(ci): x' && git push"}})
        for how in ("time limit", "hook", "process group"):
            with self.subTest(how=how):
                pids.write_text("")
                env = dict(self.env, TMPDIR=str(scratch),
                           SCOOT_PRE_PUSH_HOOK_TIMEOUT="10" if how == "time limit" else "60")
                hook = subprocess.Popen([str(HOOK)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.PIPE, text=True, env=env, start_new_session=True)
                hook.stdin.write(event)
                hook.stdin.close()
                deadline = time.monotonic() + 30
                while len(pids.read_text().split()) < 3 and time.monotonic() < deadline:
                    time.sleep(0.02)
                started = pids.read_text().split()
                self.assertEqual(len(started), 3)
                self.assertEqual(len(list(scratch.iterdir())), 1)
                if how == "hook":
                    hook.terminate()
                elif how == "process group":
                    # Several at once, as when the front end passes its own on.
                    for _ in range(20):
                        try:
                            os.killpg(hook.pid, signal.SIGTERM)
                        except ProcessLookupError:
                            break
                        time.sleep(0.0001)
                self.assertEqual(hook.wait(30), 1, hook.stderr.read())
                hook.stdout.close()
                hook.stderr.close()
                for pid in started:
                    self.assertTrue(gone(pid), f"{pid} still runs")
                self.assertEqual(list(scratch.iterdir()), [])

    def test_a_signal_while_the_gate_starts_still_stops_it(self):
        # The gate's process is there, but Popen has not returned it yet.
        self.plant(sleep=30)
        code = f"""
import runpy, signal, subprocess, sys
class Popen(subprocess.Popen):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        print(self.pid, flush=True)
        signal.raise_signal(signal.SIGTERM)
subprocess.Popen = Popen
runpy.run_path({str(HOOK) + '.py'!r})["run_gate"]({str(self.repo)!r}, [], 60)
"""
        result = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True,
                                env=self.env, timeout=60)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertTrue(gone(result.stdout.strip()), "the gate still runs")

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

    def test_a_commit_whose_message_the_command_hides_gives_an_empty_subject(self):
        # The old subject is not the title any more, and a guess could block.
        for commit, flag in (("git commit", "--next-subject"),
                             ("git commit -F msg.txt", "--next-subject"),
                             ("git commit -Fmsg.txt", "--next-subject"),
                             ('git commit -m "$MSG"', "--next-subject"),
                             ('git commit -m "$(cat msg.txt)"', "--next-subject"),
                             ("git commit --amend", "--amended-subject"),
                             ("git commit --amend -F msg.txt", "--amended-subject")):
            with self.subTest(commit=commit):
                self.hook(f"{commit} && git push")
                self.assertEqual(self.gate_runs(), [f"{self.repo}|--quick {flag} "])
                (self.state / "gate.log").unlink()

    def test_a_commit_that_does_not_change_the_title_is_not_passed(self):
        for command in ('git push && git commit -m "fix: later"',
                        f'git -C {self.other} commit -m "fix: elsewhere" && git push',
                        "git commit --amend --no-edit && git push"):
            with self.subTest(command=command):
                self.hook(command)
                runs = self.gate_runs()
                self.assertEqual(len(runs), 1, runs)
                self.assertNotIn("subject", runs[0])
                (self.state / "gate.log").unlink()

    def test_files_added_by_a_commit_in_the_same_command_are_named(self):
        for add, paths in (("git add -A", [""]), ("git add --all", [""]), ("git add .", ["sub"]),
                           ("git add new.rs ../b.rs", ["sub/new.rs", "b.rs"]),
                           ("git add -- 'x y.rs'", ["sub/x y.rs"]),
                           ("git add -- -dash.rs", ["sub/-dash.rs"]), ("git stage new.rs", ["sub/new.rs"]),
                           ("git add -v -- -u", ["sub/-u"]),
                           ("git add -v -- -v", ["sub/-v"]),
                           ("D=dir; git add $D", ["sub/dir"]), ("git add -u", []), ("true", [])):
            with self.subTest(add=add):
                result = self.hook(f"{add} && git commit -m 'docs: x' && git push", cwd=self.repo / "sub")
                self.assertEqual(result.returncode, 0, result.stderr)
                flags = "".join(f"--new-files {self.repo / p} " for p in paths)
                self.assertEqual(self.gate_runs(),
                                 [f"{self.repo}|--quick {flags}--next-subject docs: x"])
                (self.state / "gate.log").unlink()

    def test_files_the_command_hides_are_reported_not_checked(self):
        for path in ('"$FILES_UNSET"', "src/{a,b}.rs", "':!skip'", "--pathspec-from-file=list",
                     "--pathspec-from-file list"):
            with self.subTest(path=path):
                result = self.hook(f"git add {path} && git commit -m 'docs: x' && git push")
                self.assert_fails_open(result, "new files")
                self.assertEqual(len(self.gate_runs()), 1)
                (self.state / "gate.log").unlink()

    def test_files_the_gate_could_not_see_are_reported_and_the_rest_still_blocks(self):
        unseen = "warn new files (docs/zz.md) (0.0s)\n     not checked:\n"
        command = "echo hi > docs/zz.md && git add docs/zz.md blood && git commit -m 'docs: x' && git push"
        for rc, out, expected in ((0, unseen, 1), (3, unseen, 1), (1, GATE_FAILURE + unseen, 2)):
            with self.subTest(rc=rc):
                self.plant(rc, out)
                result = self.hook(command)
                self.assertEqual(result.returncode, expected, result.stderr)
                self.assertIn("docs/zz.md", result.stderr.splitlines()[0] if rc != 1 else result.stderr)

    def test_the_gate_is_told_to_leave_out_files_the_push_leaves_behind(self):
        self.hook("git push")
        self.assertEqual((self.state / "gate.env").read_text(), "1")

    def test_files_added_after_the_commit_are_not_named(self):
        self.hook("git commit -m 'docs: x' && git add -A && git push")
        self.assertNotIn("--new-files", self.gate_runs()[0])

    def test_a_title_in_a_variable_is_expanded(self):
        for command in ('T="fix(scoot): y"; SCOOT_PR_TITLE="$T" git push',
                        'export T="fix(scoot): y"\nSCOOT_PR_TITLE="${T}" git push'):
            with self.subTest(command=command):
                self.hook(command)
                self.assertEqual(self.gate_runs(), [f"{self.repo}|--quick --title fix(scoot): y"])
                (self.state / "gate.log").unlink()

    def test_a_title_the_command_hides_is_not_known_and_never_enforced(self):
        # An empty --next-subject makes the branch's own subject only a guess.
        for title in ('"$TITLE_UNSET"', '"$(git log -1 --format=%s)"', "$(git log -1 --format=%s)",
                      '"`git log -1 --format=%s`"'):
            with self.subTest(title=title):
                for command in (f"SCOOT_PR_TITLE={title} git push",
                                f"T={title}; SCOOT_PR_TITLE=$T git push"):
                    self.hook(command)
                    self.assertEqual(self.gate_runs(), [f"{self.repo}|--quick --next-subject "])
                    (self.state / "gate.log").unlink()

    def test_a_title_set_on_the_push_goes_to_the_gate(self):
        self.hook("SCOOT_PR_TITLE='fix(scoot): the title' git push")
        self.hook("export SCOOT_PR_TITLE='fix(scoot): the title'; git push")
        for run in self.gate_runs():
            self.assertIn("--title fix(scoot): the title", run)
        self.assertEqual(len(self.gate_runs()), 2)

    # -- the front end never blocks by accident -----------------------------

    def test_a_missing_python_body_fails_open_not_blocked(self):
        # python3 exits 2 on a missing script, and 2 would block.
        front = Path(self.tmp.name) / "lonely" / "pre-push-claude-hook"
        executable(front, HOOK.read_text())
        result = subprocess.run([str(front)], input=json.dumps(
            {"tool_name": "Bash", "cwd": str(self.repo), "tool_input": {"command": "git push"}}),
            capture_output=True, text=True, env=self.env, timeout=60)
        self.assert_fails_open(result, "python3 exited 2")

    def test_a_python_that_dies_fails_open(self):
        broken = Path(self.tmp.name) / "broken-bin"
        executable(broken / "python3", "#!/bin/sh\nkill -9 $$\n")
        env = dict(self.env, PATH=f"{broken}{os.pathsep}{self.env['PATH']}")
        self.assert_fails_open(self.hook("git push", env=env), "python3 exited 137")


if __name__ == "__main__":
    sys.exit(parallel_tests.main(__file__))
