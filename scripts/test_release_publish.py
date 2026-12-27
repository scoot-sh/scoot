#!/usr/bin/env python3
"""Tests for scripts/release-publish, with a stand-in for gh that keeps one
release in a folder. Run: python3 scripts/test_release_publish.py"""

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "release-publish"
GH = '''#!/usr/bin/env python3
import json, os, shutil, sys
here = os.environ["GH_HERE"]
at = here + "/release"
args = sys.argv[1:]
state = json.load(open(here + "/state")) if os.path.exists(here + "/state") else None
with open(here + "/calls", "a") as f:
    # What it was at the time: a draft, public, or not there.
    f.write(" ".join(args[:2]) + " " + ("none" if state is None else "draft" if state["draft"] else "public") + "\\n")
def save():
    json.dump(state, open(here + "/state", "w"))
if os.path.exists(here + "/broken") and open(here + "/broken").read() == " ".join(args[:2]) and (
        not os.path.exists(here + "/once-draft") or state and state["draft"]):
    sys.exit("HTTP 502: broken")
if args[:2] == ["release", "view"]:
    if state is None:
        sys.exit("release not found")
    if "isDraft" in args[args.index("--json") + 1]:
        print("true" if state["draft"] else "false")
    if "assets" in args[args.index("--json") + 1]:
        print("\\n".join(sorted(os.listdir(at))))
elif args[:2] == ["release", "create"]:
    assert "--draft" in args and "--verify-tag" in args
    state = {"draft": True}; os.makedirs(at, exist_ok=True); save()
elif args[:2] == ["release", "edit"]:
    if not os.path.exists(here + "/fixed"):
        state["draft"] = "--draft=true" in args
    save()
elif args[:2] == ["release", "upload"]:
    for f in args[3:-1]:
        shutil.copy(f, at)
    if os.path.exists(here + "/spoil"):
        open(at + "/scoot", "a").write("spoiled")
elif args[:2] == ["release", "download"]:
    shutil.copytree(at, args[args.index("--dir") + 1])
elif args[:2] == ["attestation", "verify"]:
    assert args[-1] == "scoot-sh/scoot/.github/workflows/release.yml", args
    if os.path.basename(args[2]) == os.environ.get("UNATTESTED"):
        sys.exit("no attestation")
else:
    sys.exit("the stand-in does not know " + " ".join(args))
'''


class PublishTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="release-publish-test-"))
        self.addCleanup(shutil.rmtree, self.tmp)
        (self.tmp / "bin").mkdir()
        (self.tmp / "bin/gh").write_text(GH)
        (self.tmp / "bin/gh").chmod(0o755)
        self.files = {"scoot": "the compositor", "scootbar": "the bar"}
        (self.tmp / "dist").mkdir()
        for name, text in self.files.items():
            (self.tmp / "dist" / name).write_text(text)
        self.files["SHA256SUMS"] = "".join(f"{hashlib.sha256(t.encode()).hexdigest()}  {n}\n" for n, t in self.files.items())
        (self.tmp / "dist/SHA256SUMS").write_text(self.files["SHA256SUMS"])
        (self.tmp / "notes").write_text("notes")

    HIDDEN = "::error title=v1.2.3 is hidden::"

    def there(self, draft, **files):
        (self.tmp / "release").mkdir()
        for name, text in files.items():
            (self.tmp / "release" / name).write_text(text)
        (self.tmp / "state").write_text(json.dumps({"draft": draft}))

    def publish(self, code=0, **more):
        env = {**os.environ, "PATH": f"{self.tmp / 'bin'}:{os.environ['PATH']}", "GH_HERE": str(self.tmp), "GITHUB_REPOSITORY": "scoot-sh/scoot", **more}
        r = subprocess.run([str(SCRIPT), "v1.2.3", str(self.tmp / "dist"), str(self.tmp / "notes")], env=env, capture_output=True, text=True)
        self.assertEqual(r.returncode, code, r.stdout + r.stderr)
        return r.stdout + r.stderr

    def draft(self):
        return json.loads((self.tmp / "state").read_text())["draft"]

    def released(self):
        return {f.name: f.read_text() for f in (self.tmp / "release").iterdir()}

    def calls(self, what):
        return [c.split()[-1] for c in (self.tmp / "calls").read_text().splitlines() if c.startswith(what)]

    def test_a_new_release_is_public_only_at_the_end(self):
        self.publish()
        self.assertFalse(self.draft())
        self.assertEqual(self.released(), self.files)
        self.assertEqual(self.calls("release create"), ["none"])
        self.assertEqual(self.calls("release upload"), ["draft"])
        self.assertEqual(self.calls("attestation verify"), ["none"] * 3)

    def test_a_draft_is_taken_up_again(self):
        self.there(True, scoot="half of it")
        self.publish()
        self.assertFalse(self.draft())
        self.assertEqual(self.released(), self.files)
        self.assertEqual(self.calls("release create"), [])

    def test_a_public_release_without_all_files_is_a_draft_while_they_come(self):
        self.there(False, scoot="an older one")
        said = self.publish()
        self.assertIn("is public and incomplete", said)
        self.assertNotIn(self.HIDDEN, said)
        self.assertEqual(self.calls("attestation verify"), ["public"] * 3)
        self.assertEqual(self.calls("release upload"), ["draft"])
        self.assertFalse(self.draft())
        self.assertEqual(self.released(), self.files)

    def test_a_release_with_another_file_is_refused_and_kept(self):
        for draft in (True, False):
            with self.subTest(draft=draft):
                self.there(draft, scoot="old", licenses="not released now")
                said = self.publish(code=1)
                self.assertIn("licenses", said)
                self.assertIn("gh release delete v1.2.3", said)
                self.assertEqual((self.draft(), self.released()), (draft, {"scoot": "old", "licenses": "not released now"}))
                shutil.rmtree(self.tmp / "release")

    def test_one_that_stays_public_gets_no_file(self):
        self.there(False, scoot="an older one")
        (self.tmp / "fixed").touch()
        said = self.publish(code=1)
        self.assertIn("v1.2.3 is not a draft", said)
        self.assertNotIn(self.HIDDEN, said)
        self.assertEqual(self.released(), {"scoot": "an older one"})

    def test_a_file_that_nobody_attests_changes_nothing(self):
        self.there(False, scoot="an older one")
        said = self.publish(code=1, UNATTESTED="scootbar")
        self.assertIn("No build provenance for scootbar::v1.2.3 was not changed", said)
        self.assertNotIn(self.HIDDEN, said)
        self.assertEqual((self.draft(), self.released()), (False, {"scoot": "an older one"}))
        self.assertEqual(self.calls("release"), [])

    def test_a_run_that_fails_on_a_draft_ends_by_saying_that_it_is_hidden(self):
        (self.tmp / "once-draft").touch()
        for before in (None, True, False):
            for broken in ("release view", "release upload", "release download", "release edit"):
                if before is True and broken == "release view":
                    continue  # That is the first question, asked before anything.
                with self.subTest(before=before, broken=broken):
                    for old in ("release", "back"):
                        shutil.rmtree(self.tmp / old, ignore_errors=True)
                    (self.tmp / "state").unlink(missing_ok=True)
                    if before is not None:
                        self.there(before, scoot="an older one")
                    (self.tmp / "broken").write_text(broken)
                    last = self.publish(code=1).splitlines()
                    self.assertTrue(self.draft())
                    self.assertTrue(any(x.startswith(self.HIDDEN) and "Run this job again" in x for x in last), last)
                    (self.tmp / "broken").unlink()
                    self.assertNotIn(self.HIDDEN, self.publish())
                    self.assertEqual((self.draft(), self.released()), (False, self.files))

    def test_nothing_is_public_that_came_back_otherwise(self):
        (self.tmp / "spoil").touch()
        said = self.publish(code=1)
        self.assertIn("other files than were sent", said)
        self.assertTrue(said.splitlines()[-1].startswith(self.HIDDEN), said)
        self.assertTrue(self.draft())

    def test_files_that_are_not_those_of_the_sums_are_not_sent(self):
        (self.tmp / "dist/scoot").write_text("another")
        self.publish(code=1)
        self.assertFalse((self.tmp / "calls").exists())

    def test_what_cannot_be_asked_or_made_a_draft_is_left_alone(self):
        self.there(False, scoot="an older one")
        for broken in ("release view", "release edit"):
            (self.tmp / "broken").write_text(broken)
            self.assertNotIn(self.HIDDEN, self.publish(code=1))
            self.assertEqual((self.draft(), self.released()), (False, {"scoot": "an older one"}))
            self.assertEqual(self.calls("release create"), [])


if __name__ == "__main__":
    unittest.main()
