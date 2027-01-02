#!/usr/bin/env python3
"""Tests for scripts/pre-push.

`Gate` runs the gate on a throwaway repository whose check scripts and
tools (nix, nixfmt) are stubs, to pin what runs when and the exit
codes. `PlantedViolations` runs it on a clone of this repository with the
real checks and plants one violation per check: each must fail the gate.
"""
import ctypes
import importlib.machinery
import importlib.util
import os
import re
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
GATE = ROOT / "scripts" / "pre-push"
CHECKS = ("check-repo-rules", "check-pr-title")
PY_CHECKS = ("check-ci-filters.py", "test_check_ci_filters.py")
PLANTS = ("package-plants.py", "distro-plants.py")


def executable(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


def git(cwd, *args):
    return subprocess.run(["git", "-C", str(cwd), *args], check=True, capture_output=True,
                          text=True).stdout


def commit(cwd, subject):
    git(cwd, "add", "-A")
    git(cwd, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty",
        "-m", subject)


def gone(pid):
    """Whether the process ends (a zombie has) within a few seconds."""
    for _ in range(250):
        state = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout
        if state.strip()[:1] in ("", "Z"):
            return True
        time.sleep(0.02)
    return False


def stub(log):
    """A stub that logs its name and arguments, and fails when the file
    `<its name>.fail` sits next to the log, or dies on SIGKILL for `.kill`."""
    return (
        "#!/bin/sh\n"
        'name=$(basename "$0")\n'
        f'echo "$name $*" >>"{log}"\n'
        f'[ -e "{log.parent}/$name.kill" ] && kill -9 $$\n'
        f'if [ -e "{log.parent}/$name.fail" ]; then echo "$name: planted failure"; exit 1; fi\n'
        "exit 0\n"
    )


TOOLS = "python3 git sh bash env basename cat chmod cp cut dirname grep head kill ls mkdir mv rm sed sleep sort touch tr uname".split()


class Gate(unittest.TestCase):
    """The gate's own logic, on stub checks and stub tools."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.repo, self.bin, self.state = base / "repo", base / "bin", base / "state"
        self.state.mkdir()
        self.log = self.state / "calls"
        self.log.touch()
        for name in CHECKS:
            executable(self.repo / "scripts" / name, stub(self.log))
        (self.repo / "bench" / "package").mkdir(parents=True)
        for name in (*PY_CHECKS, *PLANTS):
            # Run by the gate's own Python, so they are Python that logs.
            (self.repo / ("scripts" if name in PY_CHECKS else "bench/package") / name).write_text(
                "import os, sys\n"
                f"open({str(self.log)!r}, 'a').write({name!r} + '\\n')\n"
                f"sys.exit(1 if os.path.exists({str(self.state / (name + '.fail'))!r}) else 0)\n")
        self.lib = self.repo / "nix" / "lib"
        self.lib.mkdir(parents=True)
        (self.lib / "old.nix").write_text("")
        (self.repo / "README.md").write_text("hi\n")
        git(self.repo.parent, "init", "-q", "-b", "main", str(self.repo))
        # What git tidies up in the background is no work of the gate's.
        git(self.repo, "config", "maintenance.auto", "false")
        git(self.repo, "config", "gc.auto", "0")
        commit(self.repo, "chore: base")
        git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD")
        git(self.repo, "tag", "v0.1.0")
        git(self.repo, "checkout", "-q", "-b", "topic")
        for tool in ("nix", "nixfmt"):
            executable(self.bin / tool, stub(self.log))
        # Only what the gate needs: a nix, a nixfmt or a blood of the machine would
        # answer where a test took ours away, wherever python3 comes from.
        tools = self.state / "tools"
        tools.mkdir()
        for tool in TOOLS:
            found = sys.executable if tool == "python3" else shutil.which(tool)
            if found:
                (tools / tool).symlink_to(found)
        self.env = dict(os.environ)
        self.env["PATH"] = f"{self.bin}{os.pathsep}{tools}"
        for var in ("PR_NUMBER", "GITHUB_REPOSITORY", "TITLE", "SCOOT_PR_TITLE"):
            self.env.pop(var, None)

    def tearDown(self):
        self.tmp.cleanup()

    def change(self, path, text="x\n", subject="fix(the-lib): change"):
        target = self.repo / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
        commit(self.repo, subject)

    def gate(self, *args, stdin=""):
        return subprocess.run([sys.executable, str(GATE), "--root", str(self.repo), *args],
                              capture_output=True, text=True, env=self.env, input=stdin)

    def calls(self):
        return self.log.read_text().splitlines()

    def plant(self, name, kind="fail"):
        (self.state / f"{name}.{kind}").touch()

    def no_tool(self, tool):
        (self.bin / tool).unlink()

    def no_nix(self):
        self.no_tool("nix")
        self.no_tool("nixfmt")

    # -- scope ---------------------------------------------------------------

    def test_a_docs_change_runs_only_the_checks_that_always_run(self):
        self.change("README.md")
        result = self.gate()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        names = sorted(call.split()[0] for call in self.calls())
        self.assertEqual(names, ["check-ci-filters.py", "check-pr-title", "check-repo-rules"])

    def test_a_flake_lock_change_formats_every_nix_file(self):
        (self.repo / "nix" / "a.nix").write_text("{ }\n")
        (self.repo / "b.nix").write_text("{ }\n")
        commit(self.repo, "build(nix): files")
        git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD")
        self.change("flake.lock", "{}\n", subject="build(nix): bump")
        self.gate()
        self.assertIn("nix fmt -- --check b.nix nix/a.nix nix/lib/old.nix", self.calls())

    def test_the_ci_filters_run_on_any_change_and_their_tests_on_a_change_of_ci_yml(self):
        self.change("README.md")
        self.gate()
        self.assertEqual(self.calls().count("check-ci-filters.py"), 1)
        self.assertNotIn("test_check_ci_filters.py", self.calls())
        self.change(".github/workflows/ci.yml")
        self.gate()
        self.assertIn("test_check_ci_filters.py", self.calls())

    def test_the_check_scripts_tests_do_not_get_the_copy_of_the_index(self):
        # They run git in repositories of their own.
        (self.repo / "scripts" / "test_check_repo_rules.py").write_text(
            f"import os\nopen({str(self.log)!r}, 'a').write(os.environ.get('GIT_INDEX_FILE', 'none') + '\\n')\n")
        self.change("scripts/check-repo-rules", stub(self.log), subject="ci(ci): change")
        self.gate()
        self.assertIn("none", self.calls())

    def test_the_check_scripts_tests_are_not_told_of_this_repository(self):
        # As git does to the hook of a push from a linked worktree.
        (self.repo / "scripts" / "test_check_repo_rules.py").write_text(
            f"import os\nopen({str(self.log)!r}, 'a').write('told: ' + ' '.join(k for k in ('GIT_DIR', 'GIT_WORK_TREE', 'GIT_COMMON_DIR') if k in os.environ) + '.\\n')\n")
        self.change("scripts/check-repo-rules", stub(self.log), subject="ci(ci): change")
        self.env = {**self.env, "GIT_DIR": str(self.repo / ".git"), "GIT_WORK_TREE": str(self.repo)}
        self.gate()
        self.assertIn("told: .", self.calls())

    def test_a_check_script_change_runs_its_own_tests(self):
        (self.repo / "scripts" / "test_check_repo_rules.py").write_text(
            f"open({str(self.log)!r}, 'a').write('test_check_repo_rules.py\\n')\n")
        self.change("scripts/check-repo-rules", stub(self.log), subject="ci(ci): change")
        self.gate()
        self.assertIn("test_check_repo_rules.py", self.calls())

    def test_a_changed_check_script_also_runs_the_check(self):
        cases = {
            "scripts/check-repo-rules": "check-repo-rules",
            "scripts/check-ci-filters.py": "check-ci-filters.py",
        }
        for path, call in cases.items():
            with self.subTest(path=path):
                git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD")
                self.log.write_text("")
                target = self.repo / path
                target.write_text(target.read_text() + "\n# changed\n")
                commit(self.repo, "ci(ci): change")
                self.gate()
                self.assertIn(call, " ".join(self.calls()))

    def test_a_test_shared_by_two_changed_scripts_runs_once(self):
        test = "test_pre_push_claude_hook.py"
        (self.repo / "scripts" / test).write_text(
            f"open({str(self.log)!r}, 'a').write({test!r} + '\\n')\n")
        self.change("scripts/pre-push-claude-hook", "#!/bin/sh\n", subject="ci(ci): change")
        self.change("scripts/pre-push-claude-hook.py", "\n", subject="ci(ci): change")
        result = self.gate()
        self.assertEqual(result.stdout.count(f"tests: scripts/{test}"), 1, result.stdout)
        self.assertEqual(self.calls().count(test), 1)

    def blood_stubs(self):
        for name in ("names.py", "plants", "outside-numbers.py"):
            target = self.repo / "bench" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text("import os, sys\n"
                              f"open({str(self.log)!r}, 'a').write({name!r} + ' ' + ' '.join(sys.argv[1:]) + '\\n')\n"
                              f"sys.exit(1 if os.path.exists({str(self.state / (name + '.fail'))!r}) else 0)\n")
        executable(self.repo / "bench" / "red-test.sh", stub(self.log))
        executable(self.repo / "scripts" / "blood-test", stub(self.log))
        commit(self.repo, "chore: base")
        git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD")
        self.env.pop("SCOOT_TEST_FONTS", None)

    def test_a_blood_change_checks_names_and_says_that_its_tests_were_skipped(self):
        self.blood_stubs()
        self.change("src/scoot/main.blood")
        result = self.gate()
        self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
        self.assertIn("blood not found on PATH: Blood's tests did not run", result.stdout)
        self.assertIn("plants --check", self.calls())
        self.assertIn("red-test.sh --list", self.calls())
        self.assertNotIn("blood-test ", self.calls())
        for name in ("names.py", "plants", "outside-numbers.py", "red-test.sh"):
            self.plant(name)
            self.assertEqual(self.gate().returncode, 1, name)
            (self.state / f"{name}.fail").unlink()

    def test_a_blood_change_runs_its_tests_where_blood_is(self):
        self.blood_stubs()
        executable(self.bin / "blood", stub(self.log))
        self.change("src/scoot/main.blood")
        self.assertIn("SCOOT_TEST_FONTS is not set", self.gate().stdout)
        self.env["SCOOT_TEST_FONTS"] = "/fonts"
        self.assertEqual(self.gate("--quick").returncode, 0)
        self.assertIn("blood-test ", self.calls())
        self.plant("blood-test")
        self.assertEqual(self.gate().returncode, 1)

    def test_only_a_blood_change_that_is_not_a_document_runs_its_tests(self):
        self.blood_stubs()
        self.change("nix/lib/old.nix")
        self.assertNotIn("Blood", self.gate().stdout)
        self.change("docs/TESTS.md")
        result = self.gate()
        self.assertIn("Blood names", result.stdout)
        self.assertNotIn("Blood tests", result.stdout)

    def test_a_planted_bug_of_the_packages_without_its_place_fails(self):
        self.change("nix/thing.nix", "{ }\n", subject="build(nix): x")
        self.assertIn("planted bugs of the packages", self.gate().stdout)
        for name in PLANTS:
            self.plant(name)
            self.assertEqual(self.gate().returncode, 1, name)
            (self.state / f"{name}.fail").unlink()
        self.change("README.md", "more\n", subject="docs: x")
        git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD~1")
        self.assertNotIn("planted bugs", self.gate().stdout)

    def test_quick_skips_the_check_scripts_own_tests_but_runs_the_checks(self):
        for test in ("test_check_repo_rules.py", "test_check_pr_title.py"):
            (self.repo / "scripts" / test).write_text(
                f"open({str(self.log)!r}, 'a').write({test!r} + '\\n')\n")
        for path in ("scripts/check-repo-rules", "scripts/check-pr-title",
                     "scripts/check-ci-filters.py"):
            target = self.repo / path
            target.write_text(target.read_text() + "\n# changed\n")
        commit(self.repo, "ci(ci): change")
        result = self.gate("--quick")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        calls = " ".join(self.calls())
        for check in ("check-repo-rules", "check-pr-title", "check-ci-filters.py"):
            self.assertIn(check, calls)
        for test in ("test_check_repo_rules.py", "test_check_pr_title.py",
                     "test_check_ci_filters.py"):
            self.assertNotIn(test, calls)
        self.gate()
        self.assertIn("test_check_ci_filters.py", " ".join(self.calls()))

    def test_quick_still_fails_on_a_failing_check(self):
        self.change("README.md")
        self.plant("check-ci-filters.py")
        self.assertEqual(self.gate("--quick").returncode, 1)

    def test_a_next_subject_is_the_title_of_a_one_commit_branch(self):
        result = self.gate("--next-subject", "fix(the-lib): next")
        self.assertIn("PR title (fix(the-lib): next)", result.stdout)
        self.plant("check-pr-title")
        self.assertEqual(self.gate("--next-subject", "fix(the-lib): next").returncode, 1)

    def test_a_next_subject_on_a_branch_with_a_commit_is_only_a_guess(self):
        self.change("README.md", subject="docs: one")
        self.plant("check-pr-title")
        result = self.gate("--next-subject", "fix(the-lib): two")
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertRegex(result.stdout, r"(?m)^warn PR title \(fix\(the-lib\): two\)")

    def test_an_amended_subject_replaces_the_newest_subject(self):
        self.change("README.md", subject="docs: one")
        self.plant("check-pr-title")
        result = self.gate("--amended-subject", "fix(the-lib): amended")
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn("PR title (fix(the-lib): amended)", result.stdout)

    def test_an_unknown_subject_never_fails_the_title_check(self):
        # A commit whose message the hook cannot read: "".
        self.plant("check-pr-title")
        self.assertNotIn("PR title", self.gate("--next-subject", "").stdout)
        self.change("README.md", subject="docs: one")
        result = self.gate("--next-subject", "")
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertRegex(result.stdout, r"(?m)^warn PR title \(docs: one\)")
        result = self.gate("--amended-subject", "")
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertNotIn("PR title", result.stdout)
        self.assertEqual(self.gate().returncode, 1)

    def test_new_files_are_in_scope_for_every_check_and_stay_untracked(self):
        new = self.lib / "new.nix"
        new.write_text("new\n")
        (self.repo / "stray.nix").write_text("")
        executable(self.repo / "scripts" / "check-repo-rules",
                   "#!/bin/sh\n# Listed, and no object the index names is missing.\n"
                   "git ls-files | grep new.nix && git cat-file -e :nix/lib/new.nix && exit 1\nexit 0\n")
        before = git(self.repo, "status", "--porcelain")
        result = self.gate("--new-files", str(self.repo / "nix"), "--next-subject", "docs: x")
        self.assertRegex(result.stdout, r"(?m)^FAIL repo rules")
        self.assertIn("nix fmt (1 file(s))", result.stdout)
        self.assertEqual(git(self.repo, "status", "--porcelain"), before)
        self.assertIn("nix fmt (2 file(s))", self.gate("--new-files", str(self.repo)).stdout)
        self.env["SCOOT_PRE_PUSH_TRACKED"] = "1"
        self.assertNotIn("nix fmt", self.gate().stdout)

    def test_new_files_that_are_not_there_are_named_and_the_rest_is_checked(self):
        (self.lib / "new.nix").write_text("")
        for paths in (("gone.nix", "nix"), ("nix", "gone.nix")):
            for planted, code in ((False, 0), (True, 1)):
                with self.subTest(paths=paths, planted=planted):
                    if planted:
                        self.plant("nix"), self.plant("nixfmt")
                    result = self.gate(*(a for p in paths for a in ("--new-files", str(self.repo / p))))
                    self.assertEqual(result.returncode, code, result.stdout + result.stderr)
                    self.assertRegex(result.stdout, r"(?m)^warn new files \(\S+gone\.nix\)")
                    self.assertRegex(result.stdout, r"(?m)^(ok  |FAIL) nix fmt \(1 file")
                    for tool in ("nix", "nixfmt"):
                        (self.state / f"{tool}.fail").unlink(missing_ok=True)

    def test_a_given_title_beats_a_next_subject(self):
        result = self.gate("--title", "fix(the-lib): given", "--next-subject", "docs: next")
        self.assertIn("PR title (fix(the-lib): given)", result.stdout)

    def test_an_uncommitted_edit_to_a_tracked_file_is_in_scope(self):
        (self.lib / "old.nix").write_text("// edited\n")
        result = self.gate()
        self.assertIn("nix fmt -- --check nix/lib/old.nix", self.calls())
        self.assertIn("uncommitted changes", result.stdout)

    def test_an_untracked_file_is_in_scope_by_hand_but_not_for_the_claude_hook(self):
        (self.repo / ".gitignore").write_text("ignored.nix\n")
        commit(self.repo, "chore: ignore")
        git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD")
        (self.lib / "new.nix").write_text("")
        (self.repo / "ignored.nix").write_text("")
        result = self.gate()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("nix fmt (1 file(s))", result.stdout)
        self.env["SCOOT_PRE_PUSH_TRACKED"] = "1"
        self.assertNotIn("nix fmt", self.gate().stdout)

    def test_an_edit_as_old_as_the_index_is_in_scope(self):
        # Same size, same mtime as the index entry and the index: git finds
        # it only by reading the file, which it does when the index is no
        # newer than the file. A copy with a new mtime would hide the edit.
        self.change("nix/lib/old.nix", "// one\n")
        git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD")
        git(self.repo, "config", "core.trustctime", "false")
        git(self.repo, "config", "core.checkStat", "minimal")
        source, then = self.lib / "old.nix", 1_000_000_000
        os.utime(source, (then, then))
        git(self.repo, "update-index", "--refresh")
        source.write_text("// two\n")
        os.utime(source, (then, then))
        os.utime(self.repo / ".git" / "index", (then, then))
        for args in ((), ("--new-files", str(self.repo / "scripts"))):
            with self.subTest(args=args):
                self.assertIn("nix fmt (1 file(s))", self.gate(*args).stdout)

    def test_the_gate_never_changes_the_index_the_objects_or_the_files(self):
        self.change("README.md")
        (self.lib / "new.nix").write_text("new\n")
        (self.repo / "README.md").write_text("edited\n")
        # Newer than its index entry but the same: git likes to write that back.
        os.utime(self.lib / "old.nix", (2_000_000_000, 2_000_000_000))

        def state():
            return {str(p): (p.stat().st_mtime_ns, p.read_bytes() if p.is_file() else None)
                    for p in self.repo.rglob("*")}
        before = state()
        for args in ((), ("--new-files", str(self.repo)), ("--new-files", "gone.nix"), ("--hook",)):
            with self.subTest(args=args):
                self.gate(*args)
                after = state()
                self.assertEqual([p for p in {**before, **after} if before.get(p) != after.get(p)], [])

    def scratch(self):
        """A TMPDIR of the gate's own, to see what it leaves there."""
        scratch = self.state / "tmp"
        scratch.mkdir(exist_ok=True)
        self.env["TMPDIR"] = str(scratch)
        return scratch

    def test_the_gate_removes_its_temporary_files(self):
        scratch = self.scratch()
        self.change("README.md")
        for args in ((), ("--new-files", "gone.nix"), ("--base", "origin/nowhere"), ("--hook",)):
            with self.subTest(args=args):
                self.gate(*args)
                self.assertEqual(list(scratch.iterdir()), [])

    def assert_stops(self, signum, send):
        """The gate, once `send` has signalled it while its checks run, ends them and leaves nothing."""
        scratch = self.scratch()
        pids = self.state / "pids"
        # One check dies on SIGTERM, the other, and its child, ignore it.
        for name, ignore in (("check-repo-rules", ""), ("check-pr-title", "trap '' TERM\n")):
            executable(self.repo / "scripts" / name,
                       f'#!/bin/sh\n{ignore}sleep 60 &\necho $$ $! >>"{pids}"\nwait\nsleep 60\n')
        if not pids.exists():
            commit(self.repo, "docs: slow")
        pids.write_text("")
        gate = subprocess.Popen([sys.executable, str(GATE), "--quick", "--root", str(self.repo)],
                                env=self.env, stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                # A background job or nohup has these tests ignore some, and
                                # the gate leaves an ignored one ignored.
                                preexec_fn=lambda: signal.signal(signum, signal.SIG_DFL))
        deadline = time.monotonic() + 30
        while len(pids.read_text().split()) < 4 and time.monotonic() < deadline:
            time.sleep(0.02)
        self.assertEqual(len(list(scratch.iterdir())), 1)
        send(gate)
        try:
            output = gate.communicate(timeout=30)[0]
        except subprocess.TimeoutExpired:
            # Its checks end by themselves, a minute after they began.
            gate.kill()
            gate.communicate()
            for left in scratch.iterdir():
                shutil.rmtree(left)
            self.fail("the signal did not end the gate")
        self.assertEqual(gate.returncode, 128 + signum, output)
        self.assertEqual(list(scratch.iterdir()), [])
        started = pids.read_text().split()
        self.assertEqual(len(started), 4)
        for pid in started:
            self.assertTrue(gone(pid), f"{pid} still runs")

    def test_a_stopped_gate_ends_its_checks_and_removes_its_temporary_files(self):
        for signum in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
            with self.subTest(signum=signum):
                self.assert_stops(signum, lambda gate: gate.send_signal(signum))

    @unittest.skipUnless(sys.platform == "linux", "only Linux signals a thread of another process")
    def test_a_signal_that_another_thread_gets_stops_the_gate_too(self):
        def send(gate):
            other = max(int(thread) for thread in os.listdir(f"/proc/{gate.pid}/task"))
            self.assertNotEqual(other, gate.pid)
            self.assertEqual(ctypes.CDLL(None).tgkill(gate.pid, other, signal.SIGTERM), 0)

        self.assert_stops(signal.SIGTERM, send)

    def test_a_signal_while_the_gate_holds_a_lock_of_its_checks_stops_it(self):
        # The gate's own wait for its checks takes this lock for a moment, and a check that ends needs it.
        code = ("import os, runpy, signal, sys\n"
                f"scope = runpy.run_path({str(GATE)!r})['main'].__globals__\n"
                "real, sent = scope['wait'], []\n"
                "def wait(futures, timeout):\n"
                "    if not sent:\n"
                "        sent.append(1)\n"
                "        futures[0]._condition.acquire()\n"
                "        os.kill(os.getpid(), signal.SIGTERM)\n"
                "        futures[0]._condition.release()\n"
                "    return real(futures, timeout=timeout)\n"
                "scope['wait'] = wait\n"
                f"sys.exit(scope['main'](['--quick', '--root', {str(self.repo)!r}]))\n")
        self.change("README.md")
        executable(self.repo / "scripts" / "check-repo-rules", "#!/bin/sh\nsleep 1\n")
        commit(self.repo, "docs: slow")
        result = subprocess.run([sys.executable, "-c", code], env=self.env, stdin=subprocess.DEVNULL,
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 128 + signal.SIGTERM, result.stdout + result.stderr)

    def test_a_signal_as_the_copy_of_the_index_comes_or_goes_leaves_none(self):
        self.change("README.md")
        for when, status in (("tempfile.mkdtemp", 128 + signal.SIGTERM), ("shutil.rmtree", 0)):
            code = ("import os, runpy, shutil, signal, sys, tempfile\n"
                    f"real, first = {when}, {when == 'tempfile.mkdtemp'}\n"
                    "def now(*args, **more):\n"
                    "    made = real(*args, **more) if first else None\n"
                    "    os.kill(os.getpid(), signal.SIGTERM)\n"
                    "    return made or real(*args, **more)\n"
                    f"{when} = now\n"
                    f"sys.argv[1:] = ['--quick', '--root', {str(self.repo)!r}]\n"
                    f"runpy.run_path({str(GATE)!r}, run_name='__main__')\n")
            with self.subTest(when):
                scratch = self.scratch()
                result = subprocess.run([sys.executable, "-c", code], env=self.env, stdin=subprocess.DEVNULL,
                                        capture_output=True, text=True, timeout=30)
                self.assertEqual(result.returncode, status, result.stdout + result.stderr)
                self.assertEqual(list(scratch.iterdir()), [])

    def test_a_changed_nix_file_goes_to_nix_fmt(self):
        self.change("nix/thing.nix", "{ }\n", subject="build(nix): x")
        result = self.gate()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("nix fmt -- --check nix/thing.nix", self.calls())

    def test_a_deleted_nix_file_is_not_formatted(self):
        self.change("nix/thing.nix", "{ }\n", subject="build(nix): x")
        git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD")
        (self.repo / "nix" / "thing.nix").unlink()
        commit(self.repo, "build(nix): drop")
        self.gate()
        self.assertFalse([c for c in self.calls() if c.startswith("nix")], self.calls())

    # -- the PR title ----------------------------------------------------------

    def test_the_title_is_the_last_non_merge_subject_with_the_changed_paths(self):
        self.change("README.md", subject="docs: the subject")
        result = self.gate()
        self.assertIn("PR title (docs: the subject)", result.stdout)

    def test_title_overrides_the_subject_and_the_ci_api_variables_are_ignored(self):
        self.change("README.md", subject="docs: the subject")
        self.env.update(PR_NUMBER="1", GITHUB_REPOSITORY="o/r")
        executable(self.repo / "scripts" / "check-pr-title",
                   '#!/bin/sh\n[ -z "$PR_NUMBER$GITHUB_REPOSITORY" ] || exit 9\n'
                   f'echo "title=$TITLE paths=$(cat | tr "\\n" ,)" >>"{self.log}"\n')
        commit(self.repo, "docs: the subject")
        result = self.gate("--title", "docs: given")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("title=docs: given paths=README.md,scripts/check-pr-title,", self.calls())

    def test_a_one_commit_branch_whose_subject_fails_the_title_check_fails(self):
        self.change("README.md", subject="docs: only")
        self.plant("check-pr-title")
        result = self.gate("--hook")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertRegex(result.stdout, r"(?m)^FAIL PR title")

    def test_a_guessed_title_on_a_several_commit_branch_only_warns(self):
        # The last subject of several commits is not the PR title, so an
        # honest branch must not be blocked on it, by hand or as a hook.
        self.change("nix/lib/old.nix", "a\n", subject="fix(the-lib): a")
        self.change("README.md", subject="docs: b")
        self.plant("check-pr-title")
        for args in ((), ("--hook",)):
            with self.subTest(args=args):
                result = self.gate(*args)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertRegex(result.stdout, r"(?m)^warn PR title \(docs: b\)")
                self.assertIn("SCOOT_PR_TITLE", result.stdout)

    def test_a_given_title_is_enforced_on_a_several_commit_branch(self):
        self.change("nix/lib/old.nix", "a\n", subject="fix(the-lib): a")
        self.change("README.md", subject="docs: b")
        self.plant("check-pr-title")
        with self.subTest(source="--title"):
            result = self.gate("--hook", "--title", "fix(the-lib): given")
            self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
            self.assertRegex(result.stdout, r"(?m)^FAIL PR title \(fix\(the-lib\): given\)")
        with self.subTest(source="SCOOT_PR_TITLE"):
            self.env["SCOOT_PR_TITLE"] = "fix(the-lib): from env"
            result = self.gate("--hook")
            self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
            self.assertRegex(result.stdout, r"(?m)^FAIL PR title \(fix\(the-lib\): from env\)")

    def test_a_branch_with_no_commits_skips_the_title(self):
        result = self.gate()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertNotIn("check-pr-title", " ".join(self.calls()))

    # -- failures ----------------------------------------------------------------

    def test_each_failing_check_fails_the_gate_with_exit_1(self):
        cases = {
            "check-repo-rules": ("README.md", "repo rules"),
            "check-pr-title": ("README.md", "PR title"),
            "check-ci-filters.py": ("README.md", "CI filters"),
            "nix": ("a.nix", "nix fmt"),
        }
        for n, (check, (path, step)) in enumerate(cases.items()):
            with self.subTest(check=check):
                self.change(path, f"{n}\n")
                self.plant(check)
                if check == "nix":
                    # nix fmt names the file it refuses, so no fallback.
                    executable(self.bin / "nix", '#!/bin/sh\necho "a.nix: not formatted"; exit 1\n')
                # Several commits by now: a title must be given to be enforced.
                result = self.gate("--title", "fix(the-lib): x")
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertRegex(result.stdout, rf"(?m)^FAIL {step}")
                (self.state / f"{check}.fail").unlink()

    def test_a_check_killed_by_a_signal_fails_the_gate(self):
        self.change("README.md")
        self.plant("check-repo-rules", "kill")
        result = self.gate()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("signal 9", result.stdout)
        # Not a finding, so not a FAIL line: the Claude Code hook blocks on those.
        self.assertRegex(result.stdout, r"(?m)^died repo rules")
        self.assertNotRegex(result.stdout, r"(?m)^FAIL ")

    def test_a_check_that_crashes_with_a_traceback_fails_the_gate(self):
        executable(self.repo / "scripts" / "check-repo-rules",
                   f"#!{sys.executable}\nraise RuntimeError('boom')\n")
        commit(self.repo, "ci(ci): crash")
        result = self.gate()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("RuntimeError: boom", result.stdout)

    def test_a_missing_check_script_fails_the_gate(self):
        (self.repo / "scripts" / "check-repo-rules").unlink()
        commit(self.repo, "ci(ci): drop")
        result = self.gate()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("could not run scripts/check-repo-rules", result.stdout)
        self.assertRegex(result.stdout, r"(?m)^died repo rules")

    def test_a_step_that_raises_fails_rather_than_passes(self):
        loader = importlib.machinery.SourceFileLoader("pre_push", str(GATE))
        spec = importlib.util.spec_from_loader("pre_push", loader)
        module = importlib.util.module_from_spec(spec)
        loader.exec_module(module)

        def boom():
            raise ValueError("bug")

        (status, output), _ = module.timed(module.Step("x", boom))
        self.assertEqual(status, module.DIED)
        self.assertIn("bug", output)

    def test_a_second_signal_at_any_point_of_the_first_still_ends_the_checks(self):
        # Enters stop() again at each line the first call runs, the standard
        # library's included, as a signal can: no point may hang or skip a check.
        code = f"""
import runpy, signal, sys
for at in range(1, 1000):
    gate = runpy.run_path({str(GATE)!r})
    scope, ended, lines = gate["stop"].__globals__, [], 0
    scope["RUNNING"].add("check")
    scope["end"] = lambda proc, signum: (ended.append(signum), scope["RUNNING"].discard(proc))
    def trace(frame, event, _arg):
        global lines
        lines += event == "line"
        if event == "line" and lines == at:
            scope["stop"](signal.SIGTERM, None)
        return trace
    sys.settrace(trace)
    try:
        scope["stop"](signal.SIGTERM, None)
    except SystemExit as exit_:
        sys.settrace(None)
        assert (exit_.code, ended) == (143, [signal.SIGTERM]), (at, exit_.code, ended)
    if lines < at:
        break
print("points", at - 1)
"""
        result = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=60)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertGreater(int(result.stdout.split()[1]), 5)

    def test_a_check_that_starts_while_the_gate_stops_is_ended_at_once(self):
        code = (f"import runpy, signal\nscope = runpy.run_path({str(GATE)!r})['stop'].__globals__\n"
                "try:\n    scope['stop'](signal.SIGTERM, None)\nexcept SystemExit:\n    pass\n"
                "print(scope['run'](['sleep', '30'], '.'))\n")
        started = time.monotonic()
        result = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=60)
        self.assertIn("sleep died on signal 9", result.stdout, result.stderr)
        self.assertLess(time.monotonic() - started, 20)

    def test_a_failure_beats_a_skip(self):
        self.change("nix/lib/old.nix")
        self.no_nix()
        self.plant("check-repo-rules")
        self.assertEqual(self.gate().returncode, 1)

    # -- missing tools and setup -------------------------------------------------

    def test_nix_fmt_with_neither_nix_nor_nixfmt_is_a_skip_with_a_note_and_exit_3(self):
        self.change("a.nix", "{ }\n")
        self.no_nix()
        result = self.gate()
        self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
        self.assertRegex(result.stdout, r"(?m)^skip nix fmt")
        self.assertIn("nix not found on PATH", result.stdout)

    def test_the_hook_lets_a_push_through_when_only_skips_happened(self):
        self.change("nix/lib/old.nix")
        self.no_nix()
        result = self.gate("--hook")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("nix not found on PATH", result.stdout)
        self.assertIn("pushing anyway", result.stdout)

    def test_the_hook_blocks_a_push_when_a_check_fails(self):
        self.change("README.md")
        self.plant("check-repo-rules")
        self.assertEqual(self.gate("--hook").returncode, 1)

    def test_nix_fmt_falls_back_to_nixfmt_when_nix_cannot_evaluate_the_flake(self):
        self.change("a.nix", "{ }\n")
        executable(self.bin / "nix", "#!/bin/sh\necho 'error: getting Git object'; exit 1\n")
        result = self.gate()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("nixfmt --check a.nix", self.calls())

    def test_no_merge_base_is_exit_2(self):
        result = self.gate("--base", "origin/nowhere")
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("no merge base with origin/nowhere", result.stderr)

    def test_the_hook_blocks_a_push_it_cannot_check_and_names_the_bypass(self):
        result = self.gate("--hook", "--base", "origin/nowhere")
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("--no-verify", result.stderr)

    def test_a_bad_argument_is_exit_2(self):
        self.assertEqual(self.gate("--bogus").returncode, 2)

    # -- the hook ------------------------------------------------------------------

    def hook_path(self):
        return self.repo / ".git" / "hooks" / "pre-push"

    def test_the_hook_is_installed_only_on_request_and_idempotently(self):
        self.gate()
        self.assertFalse(self.hook_path().exists())
        first = self.gate("--install-hook")
        self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
        self.assertTrue(os.access(self.hook_path(), os.X_OK))
        again = self.gate("--install-hook")
        self.assertEqual(again.returncode, 0)
        self.assertIn("already installed", again.stdout)

    def test_install_leaves_another_hook_alone(self):
        executable(self.hook_path(), "#!/bin/sh\nexit 0\n")
        result = self.gate("--install-hook")
        self.assertEqual(result.returncode, 2)
        self.assertEqual(self.hook_path().read_text(), "#!/bin/sh\nexit 0\n")

    def test_the_installed_hook_runs_the_gate_in_a_worktree_and_blocks_a_bad_push(self):
        shutil.copy(GATE, self.repo / "scripts" / "pre-push")
        commit(self.repo, "ci(ci): the gate")
        self.assertEqual(self.gate("--install-hook").returncode, 0)
        remote = Path(self.tmp.name) / "remote.git"
        git(self.repo.parent, "init", "-q", "--bare", str(remote))
        git(self.repo, "remote", "add", "origin", str(remote))
        git(self.repo, "push", "-q", "--no-verify", "origin", "main:main")
        git(self.repo, "fetch", "-q", "origin")
        tree = Path(self.tmp.name) / "wt"
        git(self.repo, "worktree", "add", "-q", "-b", "feature", str(tree), "topic")
        (tree / "README.md").write_text("changed\n")
        commit(tree, "docs: change")
        self.plant("check-repo-rules")
        push = subprocess.run(["git", "-C", str(tree), "push", "-q", "origin", "feature"],
                              capture_output=True, text=True, env=self.env)
        self.assertNotEqual(push.returncode, 0, push.stdout + push.stderr)
        self.assertIn("FAIL repo rules", push.stdout + push.stderr)
        (self.state / "check-repo-rules.fail").unlink()
        push = subprocess.run(["git", "-C", str(tree), "push", "-q", "origin", "feature"],
                              capture_output=True, text=True, env=self.env)
        self.assertEqual(push.returncode, 0, push.stdout + push.stderr)

    def test_the_hook_passes_a_push_that_only_deletes(self):
        self.plant("check-repo-rules")
        line = f"(delete) {'0' * 40} refs/heads/old {'1' * 40}\n"
        self.assertEqual(self.gate("--hook", stdin=line).returncode, 0)
        self.assertEqual(self.calls(), [])

    def test_the_hook_passes_a_push_of_only_tags_or_notes(self):
        self.plant("check-repo-rules")
        for ref in ("refs/tags/v1", "refs/notes/commits"):
            with self.subTest(ref=ref):
                line = f"{ref} {'2' * 40} {ref} {'0' * 40}\n"
                self.assertEqual(self.gate("--hook", stdin=line).returncode, 0)
                self.assertEqual(self.calls(), [])
                self.assertEqual(self.gate("--hook", stdin=line + self.push_line()).returncode, 1)
                self.log.write_text("")

    def push_line(self, sha=None):
        sha = sha or git(self.repo, "rev-parse", "HEAD").strip()
        return f"refs/heads/topic {sha} refs/heads/topic {'0' * 40}\n"

    def test_the_hook_checks_a_push_of_head(self):
        self.change("README.md")
        result = self.gate("--hook", stdin=self.push_line())
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("check-repo-rules", " ".join(self.calls()))

    def test_the_hook_refuses_uncommitted_changes_the_push_would_leave_out(self):
        # Committed: unformatted. Working tree: fixed, not committed. The
        # push sends the commit, so checking the tree would pass a push CI
        # rejects.
        self.change("nix/lib/old.nix", "bad\n")
        (self.lib / "old.nix").write_text("fixed\n")
        result = self.gate("--hook", stdin=self.push_line())
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("uncommitted changes", result.stderr)
        self.assertIn("--no-verify", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_the_hook_refuses_an_untracked_file_the_push_would_leave_out(self):
        # Committed: `import ./foo.nix`. Untracked: foo.nix. The checks would
        # find it, but a clean clone of the push would not.
        self.change("nix/lib/old.nix", "import ./foo.nix\n")
        (self.lib / "foo.nix").write_text("")
        result = self.gate("--hook", stdin=self.push_line())
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("untracked files", result.stderr)
        self.assertIn("git stash -u", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_the_hook_ignores_an_ignored_untracked_file(self):
        (self.repo / ".gitignore").write_text("target/\n")
        self.change("README.md")
        (self.repo / "target").mkdir()
        (self.repo / "target" / "junk").write_text("")
        result = self.gate("--hook", stdin=self.push_line())
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_the_hook_checks_a_push_to_a_ref_outside_refs_heads(self):
        self.change("README.md")
        other = git(self.repo, "rev-parse", "HEAD~1").strip()
        line = f"HEAD {other} refs/for/main {'0' * 40}\n"
        result = self.gate("--hook", stdin=line)
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("refs/for/main", result.stderr)

    def test_the_hook_refuses_a_push_of_a_branch_other_than_head(self):
        self.change("README.md")
        other = git(self.repo, "rev-parse", "HEAD~1").strip()
        result = self.gate("--hook", stdin=self.push_line(other))
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("checks HEAD", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_by_hand_the_gate_still_checks_uncommitted_changes(self):
        self.change("README.md")
        (self.repo / "README.md").write_text("edited\n")
        result = self.gate()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("uncommitted changes", result.stdout)


class PlantedViolations(unittest.TestCase):
    """Each real check, given a real violation, fails the gate.

    The base (origin/main) is a clone of this repository at HEAD with this
    checkout's scripts/ on top and a package of the tests' own, so that no case
    depends on what a real one's files say. Each case commits one
    violation."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.tmp.cleanup)
        cls.repo = Path(cls.tmp.name) / "repo"
        git(ROOT, "clone", "-q", "--shared", str(ROOT), str(cls.repo))
        shutil.copytree(ROOT / "scripts", cls.repo / "scripts", dirs_exist_ok=True)
        # In the shell that has Blood, the gate would run every test of src/ here.
        executable(cls.repo / "scripts" / "blood-test", "#!/bin/sh\n")
        lib = cls.repo / "src" / "planted-lib"
        lib.mkdir()
        (lib / "package.blood").write_text('/// Planted by a test.\nPackage { name: "planted_lib" }\n')
        commit(cls.repo, "chore: base")
        git(cls.repo, "tag", "v999.0.0")
        cls.base = git(cls.repo, "rev-parse", "HEAD").strip()

    def setUp(self):
        git(self.repo, "reset", "-q", "--hard", self.base)
        git(self.repo, "clean", "-qfd")
        git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD")

    def gate(self, *args):
        env = {k: v for k, v in os.environ.items() if k not in ("PR_NUMBER", "GITHUB_REPOSITORY", "SCOOT_PR_TITLE")}
        return subprocess.run([sys.executable, str(GATE), "--root", str(self.repo), *args],
                              capture_output=True, text=True, env=env, stdin=subprocess.DEVNULL)

    def assert_fails(self, step, subject, *args):
        commit(self.repo, subject)
        result = self.gate("--quick", *args)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertRegex(result.stdout, rf"(?m)^FAIL {step}")
        return result

    def test_the_clean_base_passes(self):
        (self.repo / "dev" / "benches" / "note.md").write_text("A note.\n")
        commit(self.repo, "docs: a note")
        result = self.gate()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_the_british_spelling_fails_repo_rules(self):
        (self.repo / "dev" / "benches" / "note.md").write_text("The " + "col" + "our of it.\n")
        self.assertIn("dev/benches/note.md:1", self.assert_fails("repo rules", "docs: a note").stdout)

    def test_a_title_without_the_changed_package_fails(self):
        (self.repo / "src" / "planted-lib" / "new.blood").write_text("/// Changed.\n")
        self.assertIn("planted-lib", self.assert_fails("PR title", "fix: no scope").stdout)

    def test_an_arm_of_the_classifier_that_leaves_out_a_job_fails_ci_filters(self):
        ci = self.repo / ".github" / "workflows" / "ci.yml"
        text, arms = re.subn(r"(packaging/arch/\* \| [^\n]*\)\n\s*)blood_ship=true", r"\1:", ci.read_text(), count=1)
        self.assertEqual(arms, 1, "ci.yml's classify block has changed shape")
        ci.write_text(text)
        result = self.assert_fails("CI filters", "ci(ci): x")
        self.assertIn("needs blood_ship=true", result.stdout)

    def test_an_unformatted_nix_file_fails_or_without_nix_is_skipped(self):
        # ci.yml's nix-check job has a nix and runs this test too.
        (self.repo / "nix" / "planted.nix").write_text("{a=1;}\n")
        if shutil.which("nix") or shutil.which("nixfmt"):
            self.assertIn("nix/planted.nix", self.assert_fails("nix fmt", "build(nix): x").stdout)
            return
        commit(self.repo, "build(nix): x")
        result = self.gate("--quick")
        self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
        self.assertRegex(result.stdout, r"(?m)^skip nix fmt")


if __name__ == "__main__":
    sys.exit(parallel_tests.main(__file__))
