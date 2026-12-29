#!/usr/bin/env python3
"""Tests for scripts/release-pr, in repositories of their own with a stand-in
for gh and a folder as the remote. Run: python3 scripts/test_release_pr.py"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts/release-pr"
CARGO = '[workspace]\nmembers = ["crates/*"]\n\n[workspace.package]\n# the one version\nversion = "%s"\nedition = "2024"\n\n[workspace.dependencies]\nx = { version = "0.9.0" }\n'
LOCK = '[[package]]\nname = "scoot"\nversion = "0.9.0"\n\n[[package]]\nname = "x"\nversion = "0.9.0"\nsource = "registry"\n'
GH = '''#!/usr/bin/env python3
import json, os, sys
here = os.environ["GH_HERE"]
with open(here + "/calls", "a") as f:
    f.write(json.dumps(sys.argv[1:]) + "\\n")
answers = json.load(open(here + "/answers"))
line = " ".join(sys.argv[1:])
for start, answer in answers.items():
    if line.startswith(start):
        if answer is None:
            sys.exit("gh: refused")
        if isinstance(answer, dict) and "turns" in answer:
            # One answer after another; the last one stays.
            turns = answer["turns"]
            answer = turns.pop(0) if len(turns) > 1 else turns[0]
            json.dump(answers, open(here + "/answers", "w"))
        print(answer if isinstance(answer, str) else json.dumps(answer))
        break
'''


class ReleasePrTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="release-pr-test-"))
        self.addCleanup(shutil.rmtree, self.tmp)
        self.repo, self.remote = self.tmp / "repo", self.tmp / "remote"
        (self.tmp / "bin").mkdir()
        (self.tmp / "bin/gh").write_text(GH)
        (self.tmp / "bin/gh").chmod(0o755)
        self.answers({"pr list": []})
        self.repo.mkdir()
        self.git("init", "-q", "-b", "main")
        subprocess.run(["git", "init", "-q", "--bare", str(self.remote)], check=True)
        shutil.copytree(ROOT / "packaging", self.repo / "packaging")
        self.version("0.9.0")
        self.put("Cargo.lock", LOCK)
        self.put("crates/scoot/Cargo.toml", '[package]\nname = "scoot"\nversion.workspace = true\n')
        self.put("CHANGELOG.md", "# Changelog\n\nthe heading `## Unreleased` is for notes\n\n## Unreleased\n\n### A note by hand\n\nSo it is.\n\n## [0.9.0] - 2026-01-01\n\nold\n")
        self.commit("chore: release v0.9.0")
        self.git("tag", "v0.9.0")

    def git(self, *args, cwd=None):
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", *args],
                              cwd=cwd or self.repo, check=True, capture_output=True, text=True).stdout

    def put(self, name, text):
        file = self.repo / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)

    def version(self, version):
        self.put("VERSION", version + "\n")
        self.put("Cargo.toml", CARGO % version)

    def commit(self, message, *paths):
        for n, path in enumerate(paths):
            self.put(path, f"{message} {n}\n")
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", message)
        return self.git("rev-parse", "HEAD").strip()

    def answers(self, answers):
        (self.tmp / "answers").write_text(json.dumps(answers))

    def calls(self):
        file = self.tmp / "calls"
        return [json.loads(x) for x in file.read_text().splitlines()] if file.exists() else []

    def tool(self, *args, code=0):
        env = {**os.environ, "PATH": f"{self.tmp / 'bin'}:{os.environ['PATH']}", "GH_HERE": str(self.tmp), "GH_TOKEN": "secret-token",
               "GITHUB_REPOSITORY": "scoot-sh/scoot", "RELEASE_PR_REMOTE": str(self.remote), "RELEASE_PR_APART": "0"}
        r = subprocess.run([sys.executable, str(SCRIPT), "--root", str(self.repo), *args], env=env, capture_output=True, text=True)
        self.assertEqual(r.returncode, code, r.stdout + r.stderr)
        self.assertNotIn("secret-token", r.stdout + r.stderr + json.dumps(self.calls()))
        return r.stdout + r.stderr

    def planned(self):
        said = self.tool("plan")
        m = re.match(r"v[\d.]+ -> v(\S+)\n\n(.*)", said, re.S)
        return (m[1], m[2].strip()) if m else (None, said)

    # -- what is released, and as what -------------------------------------------

    def test_a_fix_in_blood_alone_is_a_release_with_its_entry(self):
        self.commit("fix(scootbar): show the clock (#12)", "blood/scootbar/clock.blood")
        self.assertEqual(self.planned(), (
            "0.9.1", "### scootbar\n\n- fixed: show the clock ([#12](https://github.com/scoot-sh/scoot/pull/12))"))

    def test_only_what_the_released_programs_are_made_of_counts(self):
        blood = ("blood/scoot/a.blood", "blood/link.sh", "blood/order/scoot.txt", "nix/blood.nix", "nix/blood-itself.c", "nix/blood-apps.nix", "nix/blood-portable-cc.nix", "flake.lock")
        rust = ("crates/scoot/src/lib.rs", "Cargo.lock", "resources/default-bar.toml")
        for word, those, others in (("blood", blood, rust), ("rust", rust, blood)):
            self.put("packaging/release-programs", word + "\n")
            self.commit("chore: say whose")
            self.git("tag", "-f", "v0.9.0")
            for path in (*those, *others):
                with self.subTest(word=word, path=path):
                    self.commit("fix(scoot): mend it", path)
                    self.assertEqual(self.planned()[0], "0.9.1" if path in those else None)
                    self.git("reset", "-q", "--hard", "HEAD~1")

    def test_whoever_changes_which_programs_are_released_releases(self):
        self.put("packaging/release-programs", "rust\n")
        self.commit("fix: release the programs in Rust again")
        self.assertEqual(self.planned(), ("0.9.1", "### general\n\n- fixed: release the programs in Rust again"))

    def test_what_is_in_no_program_is_no_release(self):
        for path in ("blood/bench/good-programs.sh", "blood/PORT.md", "blood/scoot/README.md", "blood/scoot/seat_tests.blood", "blood/licenses/x.txt",
                     "site/a.md", "nix/blood-distro.nix", "packaging/x", "docs/x.md", "bloody/x", "scripts/x"):
            self.commit("fix(scoot): mend it", path)
        self.assertIn("no program has changed since v0.9.0", self.planned()[1])

    def test_one_file_of_a_program_among_others_is_enough(self):
        self.commit("fix(scoot): mend it", "a.md", "blood/bench/good-programs.sh", "blood/scoot/seat.blood", "z.md")
        self.assertEqual(self.planned()[0], "0.9.1")

    def test_a_deleted_file_counts(self):
        self.commit("feat(scoot): a", "blood/scoot/old.blood")
        self.git("tag", "v0.9.1")
        self.version("0.9.1")
        self.git("rm", "-q", "blood/scoot/old.blood")
        self.commit("refactor(scoot): without it")
        self.assertEqual(self.planned(), ("0.9.2", "### scoot\n\n- changed: without it"))

    def test_housekeeping_is_not_listed(self):
        for kind in ("test", "ci", "build", "chore", "docs", "style"):
            self.commit(f"{kind}(scoot): x", f"blood/scoot/{kind}.blood")
        self.assertIn("no program has changed", self.planned()[1])

    def test_a_breaking_change_raises_the_minor_below_one(self):
        for message in ("fix(scoot)!: x", "feat!: x", "chore(scoot)!: x", "fix(scoot): x\n\nBREAKING CHANGE: the key is gone",
                        "fix(scoot): x\n\nBREAKING CHANGE:\nthe key is gone", "fix(scoot): x\n\n* one\n\n* BREAKING CHANGE: the key is gone",
                        "fix(scoot): x\n\n- BREAKING-CHANGE: the key is gone", "fix(scoot): x\n\n* fix(scoot): one\n\n* feat(scoot)!: two", "fix(scoot): x\n\n* feat!: two"):
            with self.subTest(message=message):
                self.commit(message, "blood/scoot/a.blood")
                version, text = self.planned()
                self.assertEqual(version, "0.10.0")
                self.assertIn("[**breaking**] x", text)
                self.git("reset", "-q", "--hard", "HEAD~1")

    def test_only_a_line_of_its_own_says_breaking(self):
        self.commit("fix(scoot): x\n\nThis is no BREAKING CHANGE: nobody sees it.\nNor is feat(scoot)!: here.\n* beware!: of this\n* fix(scoot): one", "blood/scoot/a.blood")
        self.assertEqual(self.planned()[0], "0.9.1")

    # -- what was taken back ---------------------------------------------------------

    def revert(self, commit="HEAD"):
        self.git("revert", "--no-edit", commit)
        return self.git("rev-parse", "HEAD").strip()

    def test_a_change_and_its_revert_cancel_each_other(self):
        self.commit("feat(scootbar)!: an odd clock (#1)", "blood/scootbar/clock.blood")
        self.revert()
        self.assertIn("no program has changed", self.planned()[1])
        # As a squashed pull request says it, with what is in no program besides.
        self.put("CHANGELOG.md", "# Changelog\n\n## Unreleased\n\nNo odd clock.\n")
        self.git("add", "-A")
        self.git("commit", "-q", "--amend", "-m", 'Revert "feat(scootbar)!: an odd clock (#1)" (#2)')
        self.assertIn("no program has changed", self.planned()[1])
        self.commit("fix(scoot): mend it (#3)", "blood/scoot/a.blood")
        self.assertEqual(self.planned()[0], "0.9.1")
        self.assertNotIn("clock", self.planned()[1])

    def test_a_reverted_revert_leaves_the_change(self):
        self.commit("feat(scootbar)!: an odd clock", "blood/scootbar/clock.blood")
        self.revert(self.revert())
        self.assertEqual(self.planned(), ("0.10.0", "### scootbar\n\n- added: [**breaking**] an odd clock"))
        # As squashed pull requests, which name no commit.
        self.git("reset", "-q", "--hard", "HEAD~2")
        self.revert()
        self.git("commit", "-q", "--amend", "-m", 'Revert "feat(scootbar)!: an odd clock" (#2)')
        self.revert()
        self.git("commit", "-q", "--amend", "-m", 'Reapply "feat(scootbar)!: an odd clock" (#3)')
        self.assertEqual(self.planned(), ("0.10.0", "### scootbar\n\n- added: [**breaking**] an odd clock"))

    def test_a_revert_of_the_revert_leaves_the_change_under_githubs_title_too(self):
        self.commit("feat(scootbar)!: an odd clock (#1)", "blood/scootbar/clock.blood")
        self.revert()
        self.git("commit", "-q", "--amend", "-m", 'Revert "feat(scootbar)!: an odd clock (#1)" (#2)')
        self.revert()
        self.git("commit", "-q", "--amend", "-m", 'Revert "Revert "feat(scootbar)!: an odd clock (#1)" (#2)" (#3)')
        self.assertEqual(self.planned(), ("0.10.0", "### scootbar\n\n- added: [**breaking**] an odd clock ([#1](https://github.com/scoot-sh/scoot/pull/1))"))

    def test_two_reverts_do_not_take_back_one_change(self):
        change = self.commit("feat(scootbar): an odd clock", "blood/scootbar/clock.blood")
        self.revert()
        self.git("checkout", "-q", change, "--", ".")
        self.git("commit", "-q", "-m", "feat(scootbar): the clock again")
        self.revert(change)
        self.assertEqual(self.planned()[1], '### scootbar\n\n- changed: revert "an odd clock"\n- added: the clock again')

    def test_a_change_that_came_and_went_twice_is_gone(self):
        for _ in range(2):
            self.commit("feat(scootbar)!: an odd clock", "blood/scootbar/clock.blood")
            self.revert()
            self.git("commit", "-q", "--amend", "-m", 'Revert "feat(scootbar)!: an odd clock"')
        self.assertIn("no program has changed", self.planned()[1])

    def test_a_revert_that_is_not_the_whole_change_hides_nothing(self):
        lines = [f"line {n}" for n in range(30)]
        clock, hands = "blood/scootbar/clock.blood", "blood/scootbar/hands.blood"
        self.put(clock, "\n".join(lines))
        self.commit("chore: a clock", hands)
        self.git("tag", "-f", "v0.9.0")
        self.put(clock, "\n".join(["odd", *lines[1:29], "  odd"]))
        change = self.commit("feat(scootbar)!: an odd clock (#1)", hands)
        old = self.git("show", "v0.9.0:" + hands)
        for what, text, hand, more in (("a part of a file", ["odd", *lines[1:]], old, {}),
                                       ("a file too few", lines, None, {}),
                                       ("something new in it", ["new", *lines[1:]], old, {}),
                                       ("spaces only", [*lines[:29], "  " + lines[29]], old, {}),
                                       ("a new file", lines, old, {"blood/scoot/new.blood": "new"})):
            for body in ("", f"\n\nThis reverts commit {change}.", "\n\nReverts scoot-sh/scoot#1"):
                with self.subTest(what=what, body=body):
                    self.git("reset", "-q", "--hard", change)
                    self.put(clock, "\n".join(text))
                    for name, its in {hands: hand, **more}.items():
                        if its is not None:
                            self.put(name, its)
                    self.commit('Revert "feat(scootbar)!: an odd clock (#1)" (#2)' + body)
                    version, said = self.planned()
                    self.assertEqual((version, said.count("\n- "), said.count("[**breaking**]")), ("0.10.0", 2, 2), said)

    def test_a_revert_after_other_changes_of_the_same_file_cancels(self):
        lines = [f"line {n}" for n in range(30)]
        clock = "blood/scootbar/clock.blood"
        self.put(clock, "\n".join(lines))
        self.commit("chore: a clock")
        self.git("tag", "-f", "v0.9.0")
        self.put(clock, "\n".join([*lines[:20], "odd", *lines[21:]]))
        self.commit("feat(scootbar)!: an odd clock (#1)")
        self.put(clock, "\n".join(["mended", *lines[:20], "odd", *lines[21:23], "mended", *lines[24:]]))
        self.commit("fix(scootbar): mend it (#2)")
        self.revert("HEAD~1")
        self.assertEqual(self.planned()[0], "0.9.1")
        self.assertNotIn("odd clock", self.planned()[1])

    def test_a_revert_that_needed_a_hand_is_listed_with_its_change(self):
        self.commit("feat(scootbar)!: an odd clock (#1)", "blood/scootbar/clock.blood")
        self.commit("fix(scootbar): mend it (#2)", "blood/scootbar/clock.blood")
        self.put("blood/scootbar/clock.blood", "solved")
        self.commit('Revert "feat(scootbar)!: an odd clock (#1)" (#3)')
        self.assertEqual((self.planned()[0], self.planned()[1].count("\n- ")), ("0.10.0", 3))

    def test_a_revert_by_a_pull_request_with_a_title_of_its_own_cancels_too(self):
        self.commit("feat(scoot)!: odd (#12)", "blood/scoot/a.blood")
        self.commit("fix(scoot): between (#13)", "blood/scoot/b.blood")
        self.git("rm", "-q", "blood/scoot/a.blood")
        self.commit("fix(scoot): take the odd one back (#14)\n\nReverts scoot-sh/scoot#12")
        version, text = self.planned()
        self.assertEqual((version, text.count("\n- ")), ("0.9.1", 1))
        self.assertIn("between", text)

    def test_one_that_does_more_than_take_back_stays_with_what_it_takes_back(self):
        self.commit("feat(scoot)!: odd (#12)", "blood/scoot/a.blood")
        self.git("rm", "-q", "blood/scoot/a.blood")
        self.commit("fix(scoot): another way (#14)\n\nReverts #12", "blood/scoot/c.blood")
        version, text = self.planned()
        self.assertEqual((version, text.count("\n- ")), ("0.10.0", 2))

    def test_the_revert_of_a_released_change_keeps_its_scope(self):
        for title, version, word in (("fix(scootbar): a clock (#1)", "0.9.1", ""), ("feat(scootbar)!: a clock (#1)", "0.10.0", "[**breaking**] ")):
            with self.subTest(title=title):
                self.commit(title, "blood/scootbar/clock.blood")
                self.git("tag", "-f", "v0.9.0")
                self.revert()
                self.assertEqual(self.planned(), (version, f'### scootbar\n\n- changed: {word}revert "a clock ([#1](https://github.com/scoot-sh/scoot/pull/1))"'))

    def test_a_feature_raises_the_patch_below_one(self):
        self.commit("feat(scoot): x", "blood/scoot/a.blood")
        self.assertEqual(self.planned()[0], "0.9.1")

    def test_from_one_on_it_is_semver(self):
        self.version("1.2.3")
        self.commit("chore: release v1.2.3")
        self.git("tag", "v1.2.3")
        for message, version in (("fix(scoot): x", "1.2.4"), ("feat(scoot): x", "1.3.0"), ("fix(scoot)!: x", "2.0.0")):
            self.commit(message, "blood/scoot/a.blood")
            self.assertEqual(self.planned()[0], version)

    def test_entries_are_grouped_by_scope_oldest_first(self):
        self.commit("fix(scootbg): one", "blood/scootbg/a.blood")
        self.commit("perf(scoot): two", "blood/scoot/a.blood")
        self.commit("feat(scootbg): three", "blood/scootbg/b.blood")
        self.commit("feat: four", "blood/scoot/b.blood")
        self.commit("Revert something", "blood/scoot/c.blood")
        self.assertEqual(self.planned()[1], "### general\n\n- added: four\n- other: Revert something\n\n### scoot\n\n- performance: two\n\n"
                                            "### scootbg\n\n- fixed: one\n- added: three")

    def test_the_last_release_is_the_highest_tag_on_this_branch(self):
        self.commit("fix(scoot): in 0.10", "blood/scoot/a.blood")
        self.version("0.10.0")
        self.commit("chore: release v0.10.0")
        self.git("tag", "v0.10.0")
        self.git("tag", "scoot-v3.0.0")
        self.git("tag", "v7-old")
        self.git("checkout", "-q", "-b", "aside")
        self.commit("x")
        self.git("tag", "v0.11.0")
        self.git("checkout", "-q", "main")
        self.commit("fix(scoot): after", "blood/scoot/b.blood")
        self.assertEqual(self.planned(), ("0.10.1", "### scoot\n\n- fixed: after"))

    def test_a_version_that_waits_for_its_tag_is_not_overtaken(self):
        self.version("0.9.1")
        self.commit("fix(scoot): x", "blood/scoot/a.blood")
        self.assertIn("a release waits for its tag", self.planned()[1])
        self.tool("propose")
        self.assertEqual(self.calls(), [])

    # -- what is written -----------------------------------------------------------

    def test_the_version_the_lock_the_recipes_and_the_changelog_are_written(self):
        self.commit("fix(scoot): mend it", "blood/scoot/a.blood")
        self.tool("propose", "--dry-run")
        self.assertEqual((self.repo / "VERSION").read_text(), "0.9.1\n")
        self.assertEqual((self.repo / "Cargo.toml").read_text(), CARGO % "0.9.1")
        self.assertEqual((self.repo / "Cargo.lock").read_text(), LOCK.replace("0.9.0", "0.9.1", 1))
        self.assertIn("\npkgver=0.9.1\n", (self.repo / "packaging/arch/scoot/PKGBUILD").read_text())
        self.assertRegex((self.repo / "CHANGELOG.md").read_text(), re.escape(
            "is for notes\n\n## Unreleased\n\n## [0.9.1](https://github.com/scoot-sh/scoot/compare/v0.9.0...v0.9.1) - ")
            + r"\d{4}-\d\d-\d\d\n\n### scoot\n\n- fixed: mend it\n\n### A note by hand\n\nSo it is\.\n\n## \[0\.9\.0\]")
        self.assertEqual(self.calls(), [])

    def test_the_fuzz_crates_locks_follow(self):
        self.put("crates/scoot/fuzz/Cargo.lock", LOCK)
        self.commit("fix(scoot): mend it", "blood/scoot/a.blood")
        self.tool("propose", "--dry-run")
        self.assertEqual((self.repo / "crates/scoot/fuzz/Cargo.lock").read_text(), LOCK.replace("0.9.0", "0.9.1", 1))

    def test_a_changed_work_tree_is_refused_and_kept(self):
        self.commit("fix(scoot): mend it", "blood/scoot/a.blood")
        self.put("blood/scoot/a.blood", "not committed yet")
        self.assertIn("the work tree has changes", self.tool("propose", code=1))
        self.assertEqual((self.repo / "blood/scoot/a.blood").read_text(), "not committed yet")
        self.assertEqual(self.calls(), [])

    def test_the_notes_of_the_release_are_that_section(self):
        self.commit("fix(scoot): mend it", "blood/scoot/a.blood")
        self.tool("propose", "--dry-run")
        notes = subprocess.run([str(ROOT / "scripts/release-notes"), "0.9.1", "--changelog", str(self.repo / "CHANGELOG.md")],
                               capture_output=True, text=True, check=True).stdout
        self.assertIn("mend it", notes)
        self.assertIn("A note by hand", notes)
        self.assertNotIn("old", notes)

    def test_it_works_without_any_crate(self):
        self.git("rm", "-r", "-q", "crates", "Cargo.lock", "Cargo.toml")
        self.commit("refactor(scoot): without Rust")
        self.commit("fix(scoot)!: mend it", "blood/scoot/a.blood")
        self.tool("propose")
        self.assertEqual(self.git("show", "release-next:VERSION", cwd=self.remote), "0.10.0\n")
        self.assertEqual(self.git("ls-tree", "--name-only", "release-next", "Cargo.toml", "crates", cwd=self.remote), "")

    def test_a_changelog_without_its_heading_is_refused(self):
        self.put("CHANGELOG.md", "# Changelog\n")
        self.commit("fix(scoot): x", "blood/scoot/a.blood")
        self.assertIn("CHANGELOG.md has", self.tool("propose", "--dry-run", code=1))

    # -- the PR ----------------------------------------------------------------------

    def test_a_pr_is_opened_with_one_commit_on_main(self):
        head = self.commit("fix(scoot): mend it", "blood/scoot/a.blood")
        self.tool("propose")
        self.assertEqual(self.git("log", "-1", "--format=%s %ae", "release-next", cwd=self.remote).strip(),
                         "chore: release v0.9.1 41898282+github-actions[bot]@users.noreply.github.com")
        self.assertEqual(self.git("rev-parse", "release-next^", cwd=self.remote).strip(), head)
        self.assertEqual(self.git("rev-parse", "HEAD").strip(), head)
        self.assertEqual(self.git("status", "--porcelain"), "")
        create = self.calls()[-1]
        self.assertEqual(create[:2], ["pr", "create"])
        self.assertIn("chore: release v0.9.1", create)
        self.assertIn("- fixed: mend it", create[-1])
        self.assertIn("release", create)

    def test_an_open_pr_is_brought_up_to_date(self):
        self.commit("fix(scoot): one", "blood/scoot/a.blood")
        self.tool("propose")
        self.answers({"pr list": [{"number": 5, "isCrossRepository": True}, {"number": 7, "isCrossRepository": False}]})
        head = self.commit("feat(scoot)!: two", "blood/scoot/b.blood")
        self.tool("propose")
        self.assertEqual(self.git("rev-parse", "release-next^", cwd=self.remote).strip(), head)
        self.assertEqual(self.git("show", "release-next:VERSION", cwd=self.remote), "0.10.0\n")
        last = self.calls()[-1]
        self.assertEqual(last[:4], ["api", "-X", "PATCH", "repos/scoot-sh/scoot/pulls/7"])
        self.assertIn("title=chore: release v0.10.0", last)

    def test_a_branch_changed_by_hand_is_left_alone_while_its_pr_is_open(self):
        self.commit("fix(scoot): one", "blood/scoot/a.blood")
        self.tool("propose")
        hand = self.tmp / "hand"
        self.git("clone", "-q", "-b", "release-next", str(self.remote), str(hand), cwd=self.tmp)
        self.git("commit", "-q", "--allow-empty", "-m", "another version", cwd=hand)
        self.git("push", "-q", "origin", "release-next", cwd=hand)
        tip = self.git("rev-parse", "release-next", cwd=self.remote)
        self.commit("fix(scoot): two", "blood/scoot/b.blood")
        self.answers({"pr list": [{"number": 7, "isCrossRepository": False}]})
        self.assertIn("::warning title=Release PR::#7 has commits made by hand", self.tool("propose"))
        self.assertEqual(self.git("rev-parse", "release-next", cwd=self.remote), tip)
        self.answers({"pr list": []})
        self.tool("propose")
        self.assertNotEqual(self.git("rev-parse", "release-next", cwd=self.remote), tip)

    def test_an_open_pr_with_nothing_left_is_closed_with_the_reason(self):
        self.commit("fix(scoot): one", "blood/scoot/a.blood")
        self.tool("propose")
        self.revert()
        self.answers({"pr list": [{"number": 5, "isCrossRepository": True}, {"number": 7, "isCrossRepository": False}]})
        said = self.tool("propose")
        self.assertIn("#7 is closed: nothing is left to release since v0.9.0", said)
        last = self.calls()[-1]
        self.assertEqual(last[:6], ["api", "-X", "PATCH", "repos/scoot-sh/scoot/pulls/7", "-f", "state=closed"])
        self.assertIn("every change this release was for has been taken back", last[-1])
        self.assertFalse([c for c in self.calls() if "repos/scoot-sh/scoot/pulls/5" in c])
        # Closed once: afterwards there is no open one, and none is made.
        calls = len(self.calls())
        self.answers({"pr list": []})
        self.tool("propose")
        self.assertEqual([c[:2] for c in self.calls()[calls:]], [["pr", "list"]])
        self.assertEqual(self.tool("propose", "--dry-run").count("\n"), 1)
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_one_changed_by_hand_stays_open_with_nothing_left(self):
        self.commit("fix(scoot): one", "blood/scoot/a.blood")
        self.tool("propose")
        hand = self.tmp / "hand"
        self.git("clone", "-q", "-b", "release-next", str(self.remote), str(hand), cwd=self.tmp)
        self.git("commit", "-q", "--allow-empty", "-m", "a note", cwd=hand)
        self.git("push", "-q", "origin", "release-next", cwd=hand)
        self.revert()
        self.answers({"pr list": [{"number": 7, "isCrossRepository": False}]})
        self.assertIn("#7 has commits made by hand", self.tool("propose"))
        self.assertEqual(self.calls()[-1][:2], ["pr", "list"])

    def test_gh_that_fails_is_red(self):
        self.commit("fix(scoot): one", "blood/scoot/a.blood")
        self.answers({"pr list": [], "pr create": None})
        self.assertIn("gh: refused", self.tool("propose", code=1))

    # -- the tag ---------------------------------------------------------------------

    def merged(self, ref="release-next", repo="scoot-sh/scoot", at="2026-01-01T00:00:00Z"):
        self.answers({"api repos/scoot-sh/scoot/commits/": [
            {"merged_at": at, "head": {"ref": ref, "repo": {"full_name": repo}}, "base": {"ref": "main"}}]})

    def release(self):
        before = self.git("rev-parse", "HEAD").strip()
        self.version("0.9.1")
        commit = self.commit("chore: release v0.9.1 (#7)")
        self.commit("fix(scoot): merged in the same push", "blood/scoot/z.blood")
        self.git("push", "-q", str(self.remote), "main")
        return before, commit, self.git("rev-parse", "HEAD").strip()

    def test_the_commit_of_the_merged_pr_is_tagged_and_released(self):
        before, commit, head = self.release()
        self.merged()
        self.tool("tag", before, head)
        self.assertEqual(self.calls()[-2:], [
            ["api", "repos/scoot-sh/scoot/git/refs", "-f", "ref=refs/tags/v0.9.1", "-f", f"sha={commit}"],
            ["workflow", "run", "release.yml", "--repo", "scoot-sh/scoot", "--ref", "v0.9.1", "-f", "tag=v0.9.1", "-f", "dry_run=false"]])

    def test_a_push_that_moves_no_version_asks_nothing(self):
        before = self.git("rev-parse", "HEAD").strip()
        self.tool("tag", before, self.commit("fix(scoot): x", "blood/scoot/a.blood"))
        self.assertEqual(self.calls(), [])

    def test_the_commit_that_brings_the_file_makes_no_version(self):
        self.git("rm", "-q", "VERSION")
        before = self.commit("fix(scoot): the version is in Cargo.toml alone")
        self.put("VERSION", "0.9.0\n")
        self.tool("tag", before, self.commit("ci: keep the version in a file of its own"))
        self.assertEqual(self.calls(), [])

    def test_a_version_from_elsewhere_is_not_tagged(self):
        before, _, head = self.release()
        for case in ({"ref": "by-hand"}, {"repo": "somebody/scoot"}, {"repo": None}):
            with self.subTest(case=case):
                self.merged(**case)
                self.assertIn("tag it by hand", self.tool("tag", before, head))
                self.assertFalse([c for c in self.calls() if "commits" not in c[1]])

    def test_github_is_asked_again_until_it_knows_the_pr(self):
        before, commit, head = self.release()
        self.merged()
        known = json.loads((self.tmp / "answers").read_text())["api repos/scoot-sh/scoot/commits/"]
        unmerged = [{**known[0], "merged_at": None}]
        self.answers({"api repos/scoot-sh/scoot/commits/": {"turns": [[], unmerged, known]}})
        self.tool("tag", before, head)
        self.assertEqual(len([c for c in self.calls() if "commits" in c[1]]), 3)
        self.assertIn(f"sha={commit}", self.calls()[-2])

    def test_a_version_without_a_merged_pr_is_red(self):
        before, _, head = self.release()
        self.merged()
        unmerged = json.loads((self.tmp / "answers").read_text())["api repos/scoot-sh/scoot/commits/"]
        unmerged[0]["merged_at"] = None
        for answer in ([], unmerged):
            self.answers({"api repos/scoot-sh/scoot/commits/": answer})
            self.assertIn("names no merged pull request", self.tool("tag", before, head, code=1))
        self.assertFalse([c for c in self.calls() if "commits" not in c[1]])

    def test_a_second_run_starts_the_release_and_makes_no_second_tag(self):
        before, commit, head = self.release()
        self.merged()
        for args in ((), ("-a", "-m", "x")):
            with self.subTest(args=args):
                self.git("tag", *args, "-f", "v0.9.1", commit)
                self.git("push", "-q", "-f", str(self.remote), "v0.9.1")
                self.tool("tag", before, head)
                self.assertFalse([c for c in self.calls() if "git/refs" in c[1]])
                self.assertEqual(self.calls()[-1][:2], ["workflow", "run"])

    def test_a_tag_on_another_commit_is_red(self):
        before, _, head = self.release()
        self.merged()
        self.git("tag", "v0.9.1", head)
        self.git("push", "-q", str(self.remote), "v0.9.1")
        self.assertIn("on another commit", self.tool("tag", before, head, code=1))
        self.assertFalse([c for c in self.calls() if c[0] == "workflow"])


if __name__ == "__main__":
    unittest.main()
