#!/usr/bin/env python3
"""Tests for scripts/advisory-issue: the tracking issue for a failing RustSec check.

The reports are recorded `cargo deny --format json check advisories` output
(testdata/advisory-issue: a failing run with deny.toml's two ignores removed,
and today's passing run). GitHub is never called: most tests drive an
in-memory fake, and one runs the script end to end with a fake `gh` first on
PATH.

Run: python3 scripts/test_advisory_issue.py
"""
import importlib.machinery
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("advisory-issue")
DATA = Path(__file__).with_name("testdata") / "advisory-issue"
mod = importlib.machinery.SourceFileLoader("advisory_issue", str(SCRIPT)).load_module()

REPO = "scoot-sh/scoot"
RUN_1 = "https://github.com/scoot-sh/scoot/actions/runs/1"
RUN_2 = "https://github.com/scoot-sh/scoot/actions/runs/2"


class FakeGitHub:
    """The REST calls the script makes, against an in-memory issue list."""

    def __init__(self, issues=None, keeps_labels=True):
        self.issues = issues or []
        self.labels = set()
        self.writes = []
        # False: GitHub silently drops the labels of a new issue, as it does
        # for a token without push access.
        self.keeps_labels = keeps_labels

    def api(self, method, path, body=None):
        if method != "GET":
            self.writes.append((method, path, body))
        base = f"repos/{REPO}/"
        assert path.startswith(base), path
        rest = path[len(base):]
        if method == "GET" and rest.startswith("issues?"):
            query = dict(part.split("=", 1) for part in rest.split("?", 1)[1].split("&"))
            return [
                i for i in sorted(self.issues, key=lambda i: i["number"])
                if i["state"] == query["state"] and query["labels"] in i["labels_names"]
            ]
        if method == "POST" and rest == "labels":
            if body["name"] in self.labels:
                raise mod.GhError("gh: Validation Failed (HTTP 422)")
            self.labels.add(body["name"])
            return {}
        if method == "POST" and rest == "issues":
            issue = {
                "number": len(self.issues) + 100,
                "title": body["title"],
                "body": body["body"],
                "state": "open",
                "labels_names": list(body.get("labels", [])) if self.keeps_labels else [],
                "comments": [],
            }
            issue["labels"] = [{"name": n} for n in issue["labels_names"]]
            self.issues.append(issue)
            return issue
        number = int(rest.split("/")[1])
        issue = next(i for i in self.issues if i["number"] == number)
        if method == "PATCH":
            issue.update(body)
            return issue
        if method == "POST" and rest.endswith("/comments"):
            issue["comments"].append(body["body"])
            return {}
        raise AssertionError(f"unexpected call {method} {path}")


def tracking_issue(number, body, state="open"):
    return {
        "number": number,
        "title": mod.TITLE,
        "body": body,
        "state": state,
        "labels_names": [mod.LABEL],
        "labels": [{"name": mod.LABEL}],
        "comments": [],
    }


class Reports:
    """A reports folder named the way the workflow names it."""

    def __init__(self, files):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        for manifest, fixture in files.items():
            name = manifest.replace("/", "__") + ".json"
            shutil.copy(DATA / fixture, self.dir / name)

    def __enter__(self):
        return self.dir

    def __exit__(self, *exc):
        self.tmp.cleanup()


def failing_findings(manifests=("Cargo.toml",)):
    with Reports({m: "failing.json" for m in manifests}) as d:
        return mod.read_reports(d)


# GitHub answers 422 to an issue body longer than this many characters.
GITHUB_BODY_LIMIT = 65536


def many_findings(count):
    return [
        mod.Finding(f"RUSTSEC-2026-{n:04}", "some-crate-name 1.22.333", "unmaintained",
                    "some-crate-name is unmaintained; use another crate instead",
                    ["Cargo.toml", "crates/scootbar/fuzz/Cargo.toml", "crates/scootgreet/fuzz/Cargo.toml"])
        for n in range(count)
    ]


class ReadReports(unittest.TestCase):
    def test_each_failing_advisory_is_listed_with_crate_kind_and_lockfile(self):
        findings = failing_findings()
        self.assertEqual([f.key for f in findings], ["RUSTSEC-2024-0436", "RUSTSEC-2026-0192"])
        paste = findings[0]
        self.assertEqual(paste.crate, "paste 1.0.15")
        self.assertEqual(paste.kind, "unmaintained")
        self.assertEqual(paste.title, "paste - no longer maintained")
        self.assertEqual(paste.manifests, ["Cargo.toml"])

    def test_warnings_such_as_yanked_crates_are_not_listed(self):
        findings = failing_findings()
        self.assertFalse(any("yanked" in f.title for f in findings))
        with Reports({"Cargo.toml": "passing.json"}) as d:
            self.assertEqual(mod.read_reports(d), [])

    def test_an_advisory_in_two_lockfiles_is_one_entry_naming_both(self):
        findings = failing_findings(("Cargo.toml", "crates/scootbar/fuzz/Cargo.toml"))
        self.assertEqual(len(findings), 2)
        self.assertEqual(findings[0].manifests, ["Cargo.toml", "crates/scootbar/fuzz/Cargo.toml"])

    def test_an_error_that_is_not_an_advisory_is_listed_by_its_message(self):
        line = json.dumps({"type": "diagnostic", "fields": {
            "severity": "error", "code": "yanked", "message": "detected yanked crate",
            "labels": [{"span": "serde 1.0.0 registry+https://github.com/rust-lang/crates.io-index"}],
        }})
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "Cargo.toml.json").write_text(line + "\nnot json, a log line\n")
            findings = mod.read_reports(Path(tmp))
        self.assertEqual(len(findings), 1)
        self.assertEqual(findings[0].crate, "serde 1.0.0")
        self.assertEqual(findings[0].kind, "yanked")
        self.assertEqual(findings[0].title, "detected yanked crate")

    def test_a_missing_reports_folder_reads_as_no_findings(self):
        self.assertEqual(mod.read_reports(Path("/nonexistent/advisory-reports")), [])


class RenderBody(unittest.TestCase):
    def test_the_body_links_the_run_and_each_advisory(self):
        body = mod.render_body(failing_findings(), RUN_1)
        self.assertTrue(body.startswith(mod.MARKER))
        self.assertIn(RUN_1, body)
        self.assertIn("https://rustsec.org/advisories/RUSTSEC-2024-0436", body)
        self.assertIn("paste 1.0.15", body)
        self.assertIn("deny.toml", body)

    def test_a_failure_with_no_readable_advisory_says_to_see_the_run(self):
        body = mod.render_body([], RUN_1)
        self.assertIn("No advisory could be read", body)
        self.assertIn(RUN_1, body)

    def test_advisory_text_cannot_mention_people_or_add_markup(self):
        finding = mod.Finding("RUSTSEC-0000-0001", "x 1.0", "unsound", "ping @someone <img>\nnext", ["Cargo.toml"])
        body = mod.render_body([finding], RUN_1)
        self.assertNotIn("@someone", body)
        self.assertNotIn("<img>", body)
        self.assertNotIn("\nnext", body)

    def test_advisory_text_cannot_add_links_or_cross_references(self):
        finding = mod.Finding("RUSTSEC-0000-0001", "x 1.0", "unsound", "see [here](https://example.org) and #123", ["Cargo.toml"])
        body = mod.render_body([finding], RUN_1)
        # The hidden record keeps the text as it was; only what renders counts.
        shown = body.split("<!-- advisory-findings:")[0]
        self.assertNotIn("[here](", shown)
        self.assertNotIn("#123", body)
        self.assertEqual(mod.recorded_findings(body)[0].title, "see [here](https://example.org) and #123")

    def test_every_character_that_could_start_markup_is_escaped(self):
        for raw, safe in (
            ("[here](url)", r"\[here\](url)"),
            ("![x](url)", r"!\[x\](url)"),
            # An escape already in the text must not undo the added one.
            (r"\[here\](url)", r"\\\[here\\\](url)"),
            ("<b>&", "&" + "lt;b&" + "gt;&" + "amp;"),
            ("@a #1", "@\N{ZERO WIDTH SPACE}a #\N{ZERO WIDTH SPACE}1"),
            ("GH-12 gh-3", "GH\N{ZERO WIDTH SPACE}-12 gh\N{ZERO WIDTH SPACE}-3"),
            ("https://github.com/a/b/issues/1", "https://github.com\N{ZERO WIDTH SPACE}/a/b/issues/1"),
            ("http://www.GitHub.com/a/b/pull/1", "http://www.GitHub.com\N{ZERO WIDTH SPACE}/a/b/pull/1"),
            ("high-12 GH-x github.community/1 https://example.org/issues/1",) * 2,
        ):
            with self.subTest(raw=raw):
                self.assertEqual(mod.plain(raw), safe)

    def test_a_manifest_name_cannot_add_markup(self):
        finding = mod.Finding("RUSTSEC-0000-0001", "x 1.0", "unsound", "t", ["a`@someone[x](y)/Cargo.toml"])
        shown = mod.render_body([finding], RUN_1).split("<!-- advisory-findings:")[0]
        self.assertNotIn("@someone", shown)
        self.assertNotIn("[x](", shown)

    def test_a_long_list_is_cut_to_fit_and_says_how_many_are_left_out(self):
        findings = many_findings(160)
        for unread in (False, True):
            with self.subTest(unread=unread):
                body = mod.render_body(findings, RUN_1, unread=unread)
                self.assertLess(len(body), GITHUB_BODY_LIMIT)
                listed = body.count("\n- [RUSTSEC-")
                self.assertGreater(listed, 50)
                self.assertIn(f"\n- ...and {160 - listed} more", body)
                self.assertIn("deny.toml", body)
                # The record stays whole, so the next run sees no change.
                self.assertEqual(mod.recorded_findings(body), findings)

    def test_a_list_that_fits_is_shown_whole(self):
        body = mod.render_body(many_findings(100), RUN_1)
        self.assertEqual(body.count("\n- [RUSTSEC-"), 100)
        self.assertNotIn(" more", body)

    def test_a_key_holding_a_comment_end_cannot_escape_the_hidden_record(self):
        finding = mod.Finding("yanked: x 1.0: a --> @everyone", "x 1.0", "yanked", "a --> @everyone", ["Cargo.toml"])
        body = mod.render_body([finding], RUN_1)
        self.assertNotIn("@everyone", body)
        self.assertEqual(body.count("-->"), 2)  # the marker's and the record's own
        self.assertEqual(mod.recorded_keys(body), ["yanked: x 1.0: a --> @everyone"])

    def test_the_body_records_its_advisory_keys(self):
        body = mod.render_body(failing_findings(), RUN_1)
        self.assertEqual(mod.recorded_keys(body), ["RUSTSEC-2024-0436", "RUSTSEC-2026-0192"])


class EditedRecord(unittest.TestCase):
    """Someone edited the issue body by hand: a bad entry is dropped, the rest kept."""

    GOOD = {"key": "RUSTSEC-2024-0436", "crate": "paste 1.0.15", "kind": "unmaintained",
            "title": "paste - no longer maintained", "manifests": ["Cargo.toml"]}

    def bad_entries(self):
        yield "not an object", 7
        yield "a string", "RUSTSEC-2024-0436"
        yield "an unknown field", {**self.GOOD, "extra": "x"}
        for field in self.GOOD:
            yield f"no {field}", {k: v for k, v in self.GOOD.items() if k != field}
            for value in (None, 7, ["x", 7], {"x": "y"}):
                yield f"{field}={value!r}", {**self.GOOD, field: value}
        yield "manifests as a string", {**self.GOOD, "manifests": "Cargo.toml"}

    def test_a_bad_entry_is_dropped_and_the_next_run_updates_the_issue(self):
        for name, bad in self.bad_entries():
            with self.subTest(entry=name):
                body = f"{mod.MARKER}\n<!-- advisory-findings: {json.dumps([bad, self.GOOD])} -->\n"
                self.assertEqual(mod.recorded_findings(body), [mod.Finding(**self.GOOD)])
                for findings in (failing_findings(), []):
                    gh = FakeGitHub([tracking_issue(8, body)])
                    mod.sync(gh, REPO, "failure", findings, RUN_2)
                    self.assertIn(RUN_2, gh.issues[0]["body"])
                    self.assertIn("RUSTSEC-2024-0436", gh.issues[0]["body"])

    def test_a_record_that_is_not_json_reads_as_empty(self):
        for record in ("[oops]", "[" * 60_000 + "]" * 60_000):
            with self.subTest(record=record[:8]):
                self.assertEqual(mod.recorded_findings(f"<!-- advisory-findings: {record} -->"), [])


class Sync(unittest.TestCase):
    def test_a_failure_with_no_open_issue_opens_one(self):
        gh = FakeGitHub()
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        self.assertEqual(len(gh.issues), 1)
        issue = gh.issues[0]
        self.assertEqual(issue["title"], mod.TITLE)
        self.assertEqual(issue["labels_names"], [mod.LABEL])
        self.assertIn(RUN_1, issue["body"])
        self.assertIn("RUSTSEC-2026-0192", issue["body"])

    def test_a_failure_with_an_open_issue_updates_it_without_a_second_issue(self):
        gh = FakeGitHub()
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_2)
        self.assertEqual(len(gh.issues), 1)
        self.assertIn(RUN_2, gh.issues[0]["body"])
        self.assertNotIn(RUN_1, gh.issues[0]["body"])
        # Same advisories: no comment noise.
        self.assertEqual(gh.issues[0]["comments"], [])

    def test_a_changed_advisory_set_adds_one_comment_naming_the_change(self):
        gh = FakeGitHub()
        findings = failing_findings()
        mod.sync(gh, REPO, "failure", findings[:1], RUN_1)
        mod.sync(gh, REPO, "failure", findings, RUN_2)
        self.assertEqual(len(gh.issues), 1)
        [comment] = gh.issues[0]["comments"]
        self.assertIn("RUSTSEC-2026-0192", comment)
        self.assertIn(RUN_2, comment)

    def test_an_unreadable_failure_keeps_the_last_list_and_posts_no_change(self):
        gh = FakeGitHub()
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        mod.sync(gh, REPO, "failure", [], RUN_2)
        issue = gh.issues[0]
        self.assertEqual(issue["comments"], [])
        self.assertIn(RUN_2, issue["body"])
        self.assertIn("could not be read", issue["body"])
        self.assertIn("RUSTSEC-2024-0436", issue["body"])
        self.assertEqual(mod.recorded_keys(issue["body"]), ["RUSTSEC-2024-0436", "RUSTSEC-2026-0192"])
        # The next readable run with the same advisories is no change either.
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        self.assertEqual(issue["comments"], [])
        self.assertNotIn("could not be read", issue["body"])

    def test_a_new_issue_whose_label_github_dropped_fails_loudly(self):
        gh = FakeGitHub(keeps_labels=False)
        with self.assertRaises(mod.GhError):
            mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)

    def test_a_pass_with_an_open_issue_comments_and_closes_it(self):
        gh = FakeGitHub()
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        mod.sync(gh, REPO, "success", [], RUN_2)
        issue = gh.issues[0]
        self.assertEqual(issue["state"], "closed")
        self.assertEqual(issue["state_reason"], "completed")
        self.assertEqual(len(issue["comments"]), 1)
        self.assertIn(RUN_2, issue["comments"][0])

    def test_a_pass_with_no_open_issue_writes_nothing(self):
        gh = FakeGitHub([tracking_issue(7, mod.MARKER + "\nold", state="closed")])
        mod.sync(gh, REPO, "success", [], RUN_1)
        self.assertEqual(gh.writes, [])

    def test_a_failure_after_the_issue_closed_opens_a_new_one(self):
        gh = FakeGitHub([tracking_issue(7, mod.MARKER + "\nold", state="closed")])
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        self.assertEqual([i["state"] for i in gh.issues], ["closed", "open"])

    def test_an_open_issue_with_the_label_but_no_marker_is_left_alone(self):
        human = tracking_issue(5, "I saw an advisory, cargo deny says RUSTSEC-2024-0436")
        gh = FakeGitHub([human])
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        self.assertEqual(len(gh.issues), 2)
        self.assertEqual(human["body"], "I saw an advisory, cargo deny says RUSTSEC-2024-0436")
        mod.sync(gh, REPO, "success", [], RUN_2)
        self.assertEqual(human["state"], "open")
        self.assertEqual(human["comments"], [])

    def test_a_pull_request_carrying_the_marker_is_not_the_issue(self):
        pr = tracking_issue(6, mod.MARKER)
        pr["pull_request"] = {"url": "x"}
        gh = FakeGitHub([pr])
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        self.assertEqual(pr["body"], mod.MARKER)
        self.assertEqual(len(gh.issues), 2)

    def test_two_open_issues_update_the_oldest_and_a_pass_closes_both(self):
        gh = FakeGitHub([tracking_issue(9, mod.MARKER), tracking_issue(8, mod.MARKER)])
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        by_number = {i["number"]: i for i in gh.issues}
        self.assertIn(RUN_1, by_number[8]["body"])
        self.assertEqual(by_number[9]["body"], mod.MARKER)
        mod.sync(gh, REPO, "success", [], RUN_2)
        self.assertEqual({i["state"] for i in gh.issues}, {"closed"})

    def test_an_existing_label_does_not_stop_the_issue_opening(self):
        gh = FakeGitHub()
        gh.labels.add(mod.LABEL)
        mod.sync(gh, REPO, "failure", failing_findings(), RUN_1)
        self.assertEqual(len(gh.issues), 1)

    def test_an_unknown_outcome_is_refused_before_any_call(self):
        gh = FakeGitHub()
        with self.assertRaises(SystemExit):
            mod.sync(gh, REPO, "cancelled", [], RUN_1)
        self.assertEqual(gh.writes, [])


FAKE_GH = r'''#!/usr/bin/env python3
"""A stand-in for `gh api`: records each call, answers from a state file."""
import json, os, sys
state_path = os.environ["FAKE_GH_STATE"]
state = json.load(open(state_path))
args = sys.argv[1:]
assert args[0] == "api", args
method, path, body = "GET", None, None
i = 1
while i < len(args):
    if args[i] == "--method":
        method = args[i + 1]; i += 2
    elif args[i] == "--input":
        assert args[i + 1] == "-"; body = json.load(sys.stdin); i += 2
    else:
        path = args[i]; i += 1
state["calls"].append([method, path, body])
out = []
if method == "POST" and path.endswith("/issues"):
    out = {"number": 42, "labels": [{"name": name} for name in body["labels"]]}
json.dump(state, open(state_path, "w"))
print(json.dumps(out))
'''


class EndToEnd(unittest.TestCase):
    def test_the_command_line_opens_the_issue_through_gh(self):
        with tempfile.TemporaryDirectory() as tmp, Reports({"Cargo.toml": "failing.json"}) as reports:
            bin_dir = Path(tmp) / "bin"
            bin_dir.mkdir()
            (bin_dir / "gh").write_text(FAKE_GH)
            (bin_dir / "gh").chmod(0o755)
            state = Path(tmp) / "state.json"
            state.write_text(json.dumps({"calls": []}))
            env = dict(os.environ, PATH=f"{bin_dir}:{os.environ['PATH']}", FAKE_GH_STATE=str(state),
                       GITHUB_REPOSITORY=REPO)
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--outcome", "failure", "--reports", str(reports), "--run-url", RUN_1],
                env=env, capture_output=True, text=True,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            calls = json.loads(state.read_text())["calls"]
        self.assertEqual([c[0] for c in calls], ["GET", "POST", "POST"])
        self.assertTrue(calls[0][1].startswith(f"repos/{REPO}/issues?state=open&labels={mod.LABEL}"))
        self.assertEqual(calls[1][1], f"repos/{REPO}/labels")
        self.assertEqual(calls[2][1], f"repos/{REPO}/issues")
        self.assertIn(RUN_1, calls[2][2]["body"])
        self.assertIn("#42", result.stdout)

    def test_the_command_line_needs_a_repository(self):
        env = {k: v for k, v in os.environ.items() if k != "GITHUB_REPOSITORY"}
        result = subprocess.run(
            [sys.executable, str(SCRIPT), "--outcome", "success", "--reports", "/nonexistent", "--run-url", RUN_1],
            env=env, capture_output=True, text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("GITHUB_REPOSITORY", result.stderr)


if __name__ == "__main__":
    unittest.main()
