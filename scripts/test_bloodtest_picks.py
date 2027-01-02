#!/usr/bin/env python3
"""Tests for scripts/bloodtest-picks: only what bloodtest surely passes over is left out, and a
package that failed and was not picked is said, in the words that blood-test uses. No compiler and no bloodtest: stand-ins."""
import importlib.machinery
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("bloodtest-picks")
sys.dont_write_bytecode = True
loader = importlib.machinery.SourceFileLoader("bloodtest_picks", str(SCRIPT))
audit = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
loader.exec_module(audit)

OK = "ok listed=0 picked=5 executed=5 passed=5 failed=0 skipped=0 refused=0"
BAD = "listed=0 picked=5 executed=5 passed=4 failed=1 skipped=0 refused=0"
# As runs 52187554580 and 52227003737 said it.
FAILED = ("  fail cases=1: blood failure: assert failed in scootlaunch:scootlaunch.looks.each who asks, and more "
          "(src/scootlaunch/looks/gallery_storm_tests.blood:433)\n" + BAD + "\nui failed with 1; what it said is kept in /tmp/x/ui\n")
FAILED_LATER = ("  fail cases=1: scootgreet: power: no system bus\nblood failure: assert failed in greet:greet.the login screen "
                "(src/scoot-greet/screen_tests.blood:901)\n" + BAD + "\n")
# As run 52226999560 said it.
TIMED_OUT = ("query-v2 test scope=reaching\ngreet.the login screen shows no clock until the zone is heard, and UTC's if that takes long (depth 0, Direct) native\n"
             "  timeout cases=1: case timed out after 120000 ms\nscootgreet: power: no system bus (no one listens there); waiting for one\n"
             "  rerun: blood test 'greet.the login screen shows no clock until the zone is heard, and UTC'\\''s if that takes long' --engine native\n"
             + BAD + "\nui failed with 1; what it said is kept in /tmp/x/ui\n")
GROUPS = {"bar": {"scootbar"}, "ui": {"scootui", "scootlaunch", "scoot-greet"}, "scoot-1": {"scoot"}}
ALL = {"blood test src/scootbar": "src/scootbar", "blood test src/scootui": "src/scootui", "blood test src/scootlaunch": "src/scootlaunch",
       "blood test src/scoot-greet": "src/scoot-greet", "blood test src/scoot": "src/scoot"}


class Judged(unittest.TestCase):
    def judge(self, log, *not_picked):
        failed = audit.failures(log, GROUPS)
        return failed, *audit.judge({k: "" for k in ALL if k not in not_picked}, ALL, GROUPS, failed)

    def test_a_green_run_has_nothing_to_say(self):
        self.assertEqual(self.judge(f"bar, 8 s: {OK}\nui, 9 s: {OK}\n", *ALL), ({}, [], []))

    def test_who_failed_is_read_from_the_file_that_the_failure_names(self):
        for log, package in ((FAILED, "scootlaunch"), (FAILED_LATER, "scoot-greet"), (TIMED_OUT, "scoot-greet")):
            log = f"bar, 8 s: {OK}\n{log}ui, 9 s: {BAD}\n"
            with self.subTest(package):
                self.assertEqual(self.judge(log), ({"ui": {package}}, [], []))
                self.assertEqual(self.judge(log, f"blood test src/{package}")[1:], ([package], []))
                self.assertEqual(self.judge(log, "blood test src/scootui", "blood test src/scootbar")[1:], ([], []))

    def test_a_package_that_bloodtest_does_not_know_is_not_judged(self):
        log = f"blood failure: x (src/scoot/a_tests.blood:3)\nscoot-1, 9 s: {BAD}\n"
        self.assertEqual(self.judge(log, "blood test src/scoot")[1:], (["scoot"], []))
        missed, unsure = audit.judge({}, {k: v for k, v in ALL.items() if v != "src/scoot"}, GROUPS, audit.failures(log, GROUPS))
        self.assertEqual((missed, len(unsure)), ([], 1))
        # Nor is it silent when the group does not say who failed.
        known = {k: v for k, v in ALL.items() if v != "src/scoot"}
        missed, unsure = audit.judge(known, known, GROUPS, {"scoot-1": set()})
        self.assertEqual((missed, len(unsure)), ([], 1))

    def test_a_refusal_names_no_file_but_a_test(self):
        log = f"refused scootlaunch.a test's name: [lower] rejected emit\nui, 2 s: {BAD}\n"
        self.assertEqual(self.judge(log, "blood test src/scootlaunch")[:2], ({"ui": {"scootlaunch"}}, ["scootlaunch"]))

    def test_a_failure_that_names_nobody_is_said_and_not_counted_as_picked(self):
        log = f"it fell over\nui, 2 s: {BAD}\n"
        self.assertEqual(self.judge(log), ({"ui": set()}, [], []))
        _, missed, unsure = self.judge(log, "blood test src/scootui")
        self.assertEqual((missed, len(unsure)), ([], 1))
        self.assertIn("scootui", unsure[0])


class Chosen(unittest.TestCase):
    ALL = {"blood test src/scoot": "src/scoot", "blood test src/scootui": "src/scootui", "blood check src/scootui/draw": "src/scootui/draw"}

    def choose(self, *changed, picked=()):
        return set(audit.choose(self.ALL, {k: "" for k in picked}, changed))

    def test_what_bloodtest_picked_stays_picked(self):
        self.assertEqual(self.choose("docs/a.md", picked=["blood test src/scoot"]), {"blood test src/scoot"})
        self.assertEqual(self.choose("docs/a.md"), set())

    def test_a_package_with_a_changed_file_is_never_passed_over(self):
        self.assertEqual(self.choose("src/scoot/protocol/a.blood"), {"blood test src/scoot"})
        # The nearest package, and not one whose name only begins alike.
        self.assertEqual(self.choose("src/scootui/draw/gone.blood"), {"blood check src/scootui/draw"})
        self.assertEqual(self.choose("src/scootui-more/a.blood"), set())

    def test_what_decides_which_tests_run_runs_them_all(self):
        for f in ("bloodtest.rules", ".github/workflows/ci.yml", ".github/actions/programs/action.yml", "scripts/blood-test", "scripts/blood-fresh", "scripts/blood-trim", "scripts/bloodtest-picks",
                  "bench/beside.txt", "nix/blood-release.json", "nix/blood-apps.nix", "flake.nix", "flake.lock", "package.lock", "workspace.blood"):
            with self.subTest(f): self.assertEqual(self.choose("docs/a.md", f), set(self.ALL))
        for f in audit.EVERYTHING:
            if "*" not in f: self.assertTrue((SCRIPT.parent.parent / f).is_file(), f)


class Commands(unittest.TestCase):
    ALL = [{"key": f"blood test src/{n}", "path": f"src/{n}", "why": "changed"} for n in ("scoot-common", "scoot-look", "scoot")]

    def ask(self, tmp, edit, all=ALL, since=(), end=0, base="HEAD^1"):
        """(what `ask` ended with, the packages passed over or None), in a small repository whose last commit is that edit."""
        top = Path(tmp, "repo")
        # A hook of git is told of the repository that it is for: never commit there.
        env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        git = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", *a], cwd=top, check=True, capture_output=True, env=env)
        for f in ("src/scoot-common/a.blood", "src/scoot-look/a.blood", "src/scoot/a.blood", "docs/a.md", "workspace.blood"):
            Path(top, f).parent.mkdir(parents=True, exist_ok=True); Path(top, f).write_text(f"of {f}\n")
        Path(top, "scripts").mkdir(); shutil.copy(SCRIPT, top / "scripts")
        git("init", "-q"); git("add", "-A"); git("commit", "-q", "-m", "base")
        edit(top); git("add", "-A"); git("commit", "-q", "--allow-empty", "-m", "change")
        tool = Path(tmp, "bloodtest")
        tool.write_text(f"#!{sys.executable}\nimport json, sys\nassert sys.argv[1:3] == ['list', '--json'] and sys.argv[-2:] == ['src/', 'bench/'], sys.argv\n"
                        f"print(json.dumps({{'run': {list(all)} if '--all' in sys.argv else {list(since)}}}))\nsys.exit({end})\n")
        tool.chmod(0o755)
        r = subprocess.run([sys.executable, str(top / "scripts/bloodtest-picks"), "ask", base, f"{tmp}/dir"], capture_output=True, text=True, cwd=top,
                           env={**env, "BLOODTEST": str(tool), "GITHUB_STEP_SUMMARY": f"{tmp}/summary"})
        over = Path(tmp, "dir/passed-over")
        return r.returncode, over.read_text().split() if over.exists() else None

    def test_an_answer_that_makes_no_sense_leaves_nothing_out(self):
        page = lambda top: (top / "docs/a.md").write_text("more\n")
        one = self.ALL[0]
        for what in (dict(all=[]), dict(since=[{**one, "key": "blood test src/x"}]), dict(all=[one, {**one, "key": "b"}]), dict(end=3),
                     dict(base="HEAD"), dict(base="nobody"), dict(edit=lambda top: None)):
            with self.subTest(what), tempfile.TemporaryDirectory() as tmp:
                self.assertEqual(self.ask(tmp, **{"edit": page, **what}), (2, None))

    def test_what_changed_is_read_from_the_commits(self):
        every = ["scoot", "scoot-common", "scoot-look"]
        for edit, over in ((lambda top: (top / "docs/a.md").write_text("more\n"), every),
                           (lambda top: (top / "src/scoot/a.blood").write_text("more\n"), every[1:]),
                           (lambda top: (top / "src/scoot/a.blood").unlink(), every[1:]),
                           # From one package to another: both have changed.
                           (lambda top: (top / "src/scoot/a.blood").rename(top / "src/scoot-look/b.blood"), ["scoot-common"]),
                           (lambda top: (top / "workspace.blood").write_text("more\n"), [])):
            with self.subTest(over=over), tempfile.TemporaryDirectory() as tmp:
                self.assertEqual(self.ask(tmp, edit), (0, over))

    def report(self, tmp, log, half="1"):
        Path(tmp, "log").write_text(log)
        env = {k: v for k, v in os.environ.items() if k != "GITHUB_STEP_SUMMARY"}
        r = subprocess.run([sys.executable, str(SCRIPT), "report", f"{tmp}/dir", f"{tmp}/log", half], capture_output=True, text=True,
                           env={**env, "GITHUB_STEP_SUMMARY": f"{tmp}/summary"})
        return r, json.loads(Path(tmp, "dir/audit.json").read_text())

    def groups(self, half):
        out = subprocess.run([str(SCRIPT.with_name("blood-test")), "--half", half, "--list"], capture_output=True, text=True, check=True).stdout
        return dict(line.split(": ") for line in out.splitlines())

    def test_both_halves_together_are_all_groups_and_no_group_twice(self):
        one, two = self.groups("1"), self.groups("2")
        self.assertEqual(set(one) & set(two), set())
        whole = subprocess.run([str(SCRIPT.with_name("blood-test")), "--list"], capture_output=True, text=True, check=True).stdout
        self.assertEqual({**one, **two}, dict(line.split(": ") for line in whole.splitlines()))
        # Each group that it starts is one that it lists.
        text = SCRIPT.with_name("blood-test").read_text()
        listed = [line.split()[0] for line in text.split("done <<E\n")[1].split("\nE\n")[0].splitlines()]
        self.assertEqual(listed, re.findall(r"(?m)^ *run ([a-z][\w-]*) ", text))

    def test_from_the_question_to_the_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(self.ask(tmp, lambda top: (top / "docs/a.md").write_text("more\n"), all=self.ALL[:2], since=self.ALL[1:2]), (0, ["scoot-common"]))
            over = Path(tmp, "dir/passed-over")
            left = subprocess.run([str(SCRIPT.with_name("blood-test")), "--without", str(over), "--list"], capture_output=True, text=True)
            if sys.platform == "darwin": self.assertEqual(left.returncode, 2)
            else:
                self.assertNotIn(" scoot-common", left.stdout)
                self.assertEqual(len(left.stdout.split()) + 1, sum(1 + len(ps.split()) for h in "12" for ps in self.groups(h).values()))
            green = "".join(f"{g}, 3 s: {OK}\n" for g in self.groups("1"))
            r, said = self.report(tmp, green)
            self.assertEqual((r.returncode, said["missed"], said["unsure"]), (0, [], []), r.stdout + r.stderr)
            self.assertIn("| picked, of both halves | 1 of 2 |", Path(tmp, "summary").read_text())
            for package, group, end in (("scoot-common", "kept", 1), ("scoot-look", "apps", 0)):
                bad = f"blood failure: x (src/{package}/a_tests.blood:1)\n{group}, 3 s: {BAD}\n"
                log = "".join(f"{g}, 3 s: {OK}\n" for g in self.groups("1") if g != group) + bad
                r, said = self.report(tmp, log)
                self.assertEqual((r.returncode, said["missed"]), (end, [package] if end else []), r.stdout + r.stderr)
                self.assertEqual("::warning" in r.stdout, bool(end))
            # A group that never came to its end.
            self.assertEqual(self.report(tmp, "")[0].returncode, 2)

    def test_without_picks_it_says_so(self):
        with tempfile.TemporaryDirectory() as tmp:
            r, said = self.report(tmp, "")
            self.assertEqual((r.returncode, said["picked"]), (2, None))
            self.assertIn("nobody knows", r.stdout)


if __name__ == "__main__":
    unittest.main()
