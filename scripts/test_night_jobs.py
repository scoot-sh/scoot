#!/usr/bin/env python3
"""Tests of scripts/night-jobs: what a night leaves out, and that a doubt leaves out nothing."""
import datetime
import os
import re
import runpy
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
night = runpy.run_path(str(ROOT / "scripts/night-jobs"))
NIGHTLY, WEEKLY = night["NIGHTLY"], night["WEEKLY"]
EVERY = {*NIGHTLY, *WEEKLY}
WORKFLOW = (ROOT / ".github/workflows/blood-nightly.yml").read_text()
JOBS = dict(re.findall(r"(?ms)^  ([\w-]+):\n(.*?)(?=^  [\w-]+:\n|\Z)", WORKFLOW.split("\njobs:\n")[1]))
# What each job runs out of blood/bench, each line from there on to its end.
DOES = {
    "plants": ['plants --storms --part "$PART/6" --jobs 3 --memory ""'],
    "distro-plants": ["package/distro-plants.py"],
    "distro": ['package/distro.sh result-distro distro-out "${systems[@]}"'],
    "order-age": ['package/order-age.sh "$@"\' - "$programs" "${names[@]}"'],
    "walks": [
        "walks.sh", 'by-night.sh 5 "$SEED"',
        "leaves-test.sh && blood/bench/plants-test.sh && blood/bench/growth-test.py'",
        "pretended-test.sh && blood/bench/shipped-test.py'",
        "package/package.sh", 'hostile/run.sh "$RUNNER_TEMP/hostile-bin"', 'hostile/stuck-files.py "$scoot"',
        'lock/greet-storm.sh "$greet" "${SEED}000" "${SEED}119"', 'hostile/wrong-start.py "$scoot" "$RUNNER_TEMP/apps"',
        'compositor/sleep.py "$scoot"', 'bar/bar-storm.py "$scoot" "$bar" "${SEED}000" 100',
    ],
    "soak": ["probes/lock-check && blood build --release -o \"$LOCKER\"'", 'hostile/soak.py "$scoot" "$LOCKER" 40 "$RUNNER_TEMP/soak.jsonl"'],
    "storms": ['order-storms.sh "${SEED}000" 1000', "package/package-plants.py"],
    "machine": [
        'compositor/number-storm.py "$scoot" --seconds 600 --seed "${SEED}000000"',
        'compositor/request-storm.py "$scoot" --seconds 300 --seed "${SEED}000000"',
        'compositor/far-hostile.py "$scoot" 20000', 'wallpaper/bg-storm.py "$scoot" "$scootbg" "${SEED}000" 200',
        'soft-gl.sh python3 blood/bench/plants gl --scenes --jobs 2 --memory ""',
        'card/standin/make.sh "$STANDIN_SO"', 'card/seat.py "$MSG" --all\'',
    ],
}
# The steps that have a condition of their own. Any other runs, or runs even when one before it failed.
SOMETIMES = {
    "Planted bugs of the Nix packages, CI and the switch": "${{ !cancelled() && matrix.part == 1 }}",
    "Keep what the systems said and showed": "failure()",
    "Keep the new lists, the maps and the programs": "always()",
}
# Says the runs, and of each the names of the jobs that ended well, and keeps what it was asked.
GH = """#!/bin/sh
echo "$*" >>"$SAID"
[ "$1" = run ] && { echo "$RUNS"; exit "$ENDS"; }
case "$*" in *runs/1/jobs*) echo "$ONE" ;; *runs/2/jobs*) echo "$TWO" ;; *) exit 1 ;; esac
"""


class NightTest(unittest.TestCase):
    def ask(self, *args, runs="", one="", two="", ends=0):
        """(the jobs that are left out, exit code)."""
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "gh").write_text(GH)
            (Path(tmp) / "gh").chmod(0o755)
            env = {**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "SAID": f"{tmp}/said", "RUNS": runs,
                   "ONE": one, "TWO": two, "ENDS": str(ends)}
            done = subprocess.run([sys.executable, ROOT / "scripts/night-jobs", *args], env=env, capture_output=True, text=True)
            self.asked = (Path(tmp) / "said").read_text() if (Path(tmp) / "said").exists() else ""
        self.stderr = done.stderr
        lines = dict(line.split("=") for line in done.stdout.split())
        self.assertEqual(set(lines), EVERY)
        self.assertLessEqual(set(lines.values()), {"true", "false"})
        return {job for job, runs in lines.items() if runs == "false"}, done.returncode

    def test_a_weekly_job_that_was_green_this_week_is_left_out(self):
        order, distro = WEEKLY["order-age"], WEEKLY["distro-plants"]
        self.assertEqual(self.ask("schedule", runs="1\n2", one=order, two="Planted bugs (1 of 6)"), ({"order-age"}, 0))
        self.assertEqual(self.ask("schedule", runs="1\n2", one=order, two=distro), (set(WEEKLY), 0))

    def test_only_these_two_ever_wait(self):
        # All of the workflow's jobs were green, by the names that GitHub shows.
        names = [re.search(r"    name: (.*)", body)[1] for body in JOBS.values()]
        self.assertEqual(self.ask("schedule", runs="1", one="\n".join(names)), ({"distro-plants", "order-age"}, 0))

    def test_one_that_was_not_green_runs(self):
        self.assertEqual(self.ask("schedule"), (set(), 0))
        self.assertEqual(self.ask("schedule", runs="1", one="Walks"), (set(), 0))

    def test_it_asks_for_what_ended_well_on_main_within_a_week(self):
        before = datetime.datetime.now(datetime.timezone.utc)
        self.ask("schedule", runs="1")
        self.assertIn("--workflow blood-nightly.yml --branch main --event schedule --created >=", self.asked)
        since = datetime.datetime.fromisoformat(re.search(r">=(\S+)Z", self.asked)[1] + "+00:00")
        self.assertAlmostEqual((before - since).total_seconds() / 86400, 6.5, places=2)
        self.assertIn('select(.conclusion == "success")', self.asked)

    def test_a_doubt_runs_everything(self):
        both = "\n".join(WEEKLY.values())
        for bad in dict(runs="1", one=both, ends=1), dict(runs="1\n3", one=both):
            with self.subTest(bad):
                self.assertEqual(self.ask("schedule", **bad), (set(), 0))
                self.assertIn("::warning::", self.stderr)

    def test_by_hand_all_run_or_those_that_are_named(self):
        both = "\n".join(WEEKLY.values())
        self.assertEqual(self.ask("workflow_dispatch", "", runs="1", one=both), (set(), 0))
        self.assertEqual(self.ask("workflow_dispatch", "plants, order-age"), (EVERY - {"plants", "order-age"}, 0))
        # A wrong name starts nothing.
        self.assertEqual(self.ask("workflow_dispatch", "plant"), (EVERY, 1))
        self.assertIn("no such job: plant;", self.stderr)


class WorkflowTest(unittest.TestCase):
    def test_each_job_asks_for_its_own_answer(self):
        self.assertEqual(set(JOBS), {"changed", *EVERY})
        for job in EVERY:
            with self.subTest(job):
                self.assertIn(f"\n      {job}: ${{{{ steps.look.outputs.{job} }}}}\n", JOBS["changed"])
                self.assertIn(f"    if: ${{{{ !cancelled() && needs.changed.outputs.{job} != 'false' }}}}\n", JOBS[job])

    def test_a_weekly_job_has_the_name_it_is_looked_for_by(self):
        for job, name in WEEKLY.items():
            self.assertIn(f"    name: {name}\n", JOBS[job])
            self.assertNotIn("matrix:", JOBS[job])

    def test_each_job_does_all_that_it_is_there_for(self):
        for job in EVERY:
            with self.subTest(job):
                self.assertEqual(re.findall(r"(?m)^ +(?![ #]).*?\bblood/bench/(.*)$", JOBS[job]), DOES[job],
                                 "the job runs something else than DOES says: if that is meant, correct DOES")
        self.assertIn("        part: [1, 2]\n", JOBS["storms"])
        self.assertIn("          PART: ${{ matrix.part }}/2\n", JOBS["storms"])
        self.assertIn("          NAMES: ${{ inputs.order }}\n", JOBS["order-age"])
        self.assertIn("          ONLY: ${{ inputs.order != '' && 'order-age' || inputs.only }}\n", JOBS["changed"])

    def test_no_step_is_left_out_or_may_fail_without_a_word(self):
        self.assertNotIn("continue-on-error", WORKFLOW)
        self.assertNotRegex(WORKFLOW, r"(?m)^ *exclude:", "a matrix leaves out a part of its job")
        asked = {}
        for job, body in JOBS.items():
            for step in re.split(r"(?m)^      - ", body)[1:]:
                name = re.search(r"(?m)^(?:        )?name: (.*)", step)
                for when in re.findall(r"(?m)^(?:        )?if: (.*)", step):
                    if when != "${{ !cancelled() }}": asked[name[1] if name else step] = when
        self.assertEqual(asked, SOMETIMES, "a step has another condition than SOMETIMES says: if that is meant, correct SOMETIMES")

    def test_only_what_main_built_is_taken_and_nothing_is_given(self):
        self.assertNotRegex(WORKFLOW, r"secrets\.|authToken|signingKey|actions/cache")
        self.assertEqual(WORKFLOW.count("nix-installer-action@"), WORKFLOW.count("          name: scoot-sh\n"))


if __name__ == "__main__":
    unittest.main()
