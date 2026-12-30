#!/usr/bin/env python3
"""Tests of scripts/ci-programs, without Nix and without GitHub: both are stand-ins on the PATH, and a store is
a folder. What it must never do is leave a job without an answer: whatever a peer does, `take` ends with
success, and the `nix build` that follows compiles what did not come."""
import importlib.machinery
import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
import zipfile
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parent / "ci-programs"
ROOT = SCRIPT.parent.parent


def load():
    loader = importlib.machinery.SourceFileLoader("ci_programs", str(SCRIPT))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
    written, sys.dont_write_bytecode = sys.dont_write_bytecode, True
    loader.exec_module(module)
    sys.dont_write_bytecode = written
    return module


ci = load()
HASH = "0123456789abcdfghijklmnpqrsvwxyz"


def path(name, first="0"):
    return f"/nix/store/{first}{HASH[1:]}-{name}"


class NamesTest(unittest.TestCase):
    def test_a_program_is_known_by_its_derivation(self):
        for name, kind, want in (
            ("scootbar-compiled-0.10.0.drv", "compiled", "scootbar"),
            ("scootlock-check-compiled-0.10.0.drv", "compiled", "scootlock-check"),
            ("scoot-portable-amd64-1.2.3.drv", "portable", "scoot"),
            ("scoot-globalshortcuts-portal-portable-arm64-1.2.3.drv", "portable", "scoot-globalshortcuts-portal"),
            ("scootbar-portable-amd64-1.2.3.drv", "compiled", None),
            ("scoot-blood-portable-amd64-1.2.3.drv", "portable", None),
            ("scootbar-1.2.3.drv", "compiled", None),
            ("scootbar-compiled-0.10.0", "compiled", None),
        ):
            with self.subTest(name=name, kind=kind):
                self.assertEqual(ci.name_of(path(name), kind), want)

    def test_every_program_is_weighed(self):
        """Another name than Nix gives it would be dealt out as an unknown one."""
        apps = (ROOT / "nix/blood-apps.nix").read_text()
        for name in ci.TAKES:
            with self.subTest(name=name):
                self.assertRegex(apps, rf'(?m)(^    {name} = \{{|^      binary = "{name}";|^      also\.{name} = )')


class DealTest(unittest.TestCase):
    def test_each_goes_to_one_and_every_job_comes_to_the_same(self):
        for peers in (["a"], ["a", "b"], ["a", "b", "c"], [str(n) for n in range(12)]):
            hands = ci.deal(ci.TAKES, peers)
            self.assertEqual(list(hands), peers)
            self.assertEqual(sorted(n for h in hands.values() for n in h), sorted(ci.TAKES))
            self.assertEqual(ci.deal(reversed(list(ci.TAKES)), peers), hands)

    def test_nobody_has_much_more_than_the_others(self):
        for n in (2, 3, 4):
            loads = [sum(ci.TAKES[x] for x in h) for h in ci.deal(ci.TAKES, list("abcd"[:n])).values()]
            self.assertLess(max(loads) - min(loads), 25, loads)

    def test_who_has_other_work_is_dealt_less(self):
        with mock.patch.dict(os.environ, {"PEERS": "Nix (flake show)\nblood machines (x86-64) +40\n\n"}):
            peers, busy = ci.peers_and_busy()
        self.assertEqual((peers, busy["blood machines (x86-64)"]), (["Nix (flake show)", "blood machines (x86-64)"], 40))
        work = {p: sum(ci.TAKES[n] for n in h) for p, h in ci.deal(ci.TAKES, peers, busy).items()}
        self.assertLess(abs(work[peers[0]] - work[peers[1]] - 40), 15, work)

    def test_one_that_nobody_weighed_is_dealt_too(self):
        self.assertEqual(ci.deal(["scootnew"], ["a", "b"]), {"a": ["scootnew"], "b": []})

    def test_who_is_skipped_or_not_in_this_run_takes_no_part(self):
        seen = {"a": ("in_progress", None), "b": ("completed", "skipped"), "c": ("completed", "failure"),
                "e": ("queued", None), "other": ("in_progress", None)}
        # One that waits for its runner is dealt its share by all alike.
        self.assertEqual(ci.taking_part("e", list("abcde"), seen), ["a", "c", "e"])
        # GitHub said nothing: this job does all of it.
        self.assertEqual(ci.taking_part("c", list("abc"), {}), ["c"])


class GraphTest(unittest.TestCase):
    def test_what_is_made_with_a_program_is_not_built_ahead(self):
        graph = {"vm": ({"all", "kernel"}, None), "all": ({"scoot", "bar"}, None), "scoot": ({"blood"}, None),
                 "bar": ({"blood"}, None), "kernel": (set(), None), "blood": (set(), None)}
        self.assertEqual(ci.leaning(graph, {"scoot", "gone"}), {"scoot", "all", "vm"})
        self.assertEqual(ci.leaning(graph, set()), set())

    def test_what_nix_says_that_it_lacks(self):
        a, b, c = path("a.drv"), path("b.drv"), path("c")
        for said, want in (
            ("", (set(), set())),
            (f"warning: x\nthese 2 derivations will be built:\n  {a}\n  {b}\nthis path will be fetched (1 MiB):\n  {c}\nwarning: y\n  {a}\n", ({a, b}, {c})),
            (f"this derivation will be built:\n  {a}\n", ({a}, set())),
            # A path elsewhere is no answer.
            (f"error: no\n  {a}\n", (set(), set())),
        ):
            with self.subTest(said=said), mock.patch.object(ci.subprocess, "run", return_value=mock.Mock(stderr=said)):
                self.assertEqual(ci.lacking(["x"]), want)
        with mock.patch.object(ci.subprocess, "run", side_effect=AssertionError("nothing to ask")):
            self.assertEqual(ci.lacking([]), (set(), set()))

    def test_all_below_a_name_is_built_ahead(self):
        drvs, asked = {"a": path("a.drv"), "b": path("b.drv")}, []
        with mock.patch.object(ci, "run", return_value=json.dumps(drvs)), mock.patch.object(
                ci, "lacking", lambda i: (asked.extend(i), (set(), set()))[1]), mock.patch.object(
                ci, "derivations", return_value={}), redirect_stdout(io.StringIO()):
            ci.beside([".#checks.*", ".#vm"], set())
        # A derivation's bare path would only be fetched, not built.
        self.assertEqual(asked, [path("a.drv^*"), path("b.drv^*"), ".#vm"])

    def test_both_shapes_of_nix_s_answer_are_read(self):
        old = {path("x.drv"): {"inputDrvs": {path("y.drv"): {}}, "outputs": {"out": {"path": path("x")}}}}
        new = {"version": 4, "derivations": {path("x.drv")[11:]: {
            "inputs": {"drvs": {path("y.drv")[11:]: {}}}, "outputs": {"out": {"path": path("x")[11:]}}}}}
        for shown in (old, new):
            with mock.patch.object(ci, "run", return_value=json.dumps(shown)):
                self.assertEqual(ci.derivations(["x"]), {path("x.drv"): ({path("y.drv")}, path("x"))})


class TakeTest(unittest.TestCase):
    """`take`, with a job b that was dealt two programs."""
    OURS, THEIRS = path("scoot-compiled-1.0", "1"), [path("scootbar-compiled-1.0", "2"), path("scootbg-compiled-1.0", "3")]

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.store = self.tmp / "store"
        self.store.mkdir()
        bin_ = self.tmp / "bin"
        bin_.mkdir()
        for name, script in {
            "sudo": 'exec "$@"',
            "nix": f'[ ! -e {self.tmp}/no-cache ] || exit 1; echo "$@" >> {self.tmp}/built',
            # What it exports begins with the name; a broken file is refused.
            "nix-store": f'''case $1 in
                --import) read -r name && [[ $name == [0-9a-z]*-* ]] && touch {self.store}/"$name" ;;
                --check-validity) shift; for p; do [ -e {self.store}/"${{p##*/}}" ] || exit 1; done ;;
              esac''',
        }.items():
            (bin_ / name).write_text(f"#!/bin/bash\n{script}\n")
            (bin_ / name).chmod(0o755)
        (self.tmp / "hands.json").write_text(json.dumps({"a": [self.OURS], "b": self.THEIRS}))
        self.now = 0.0
        self.states, self.zip, self.brought_at = {"b": ("in_progress", None)}, self.packed(), 0
        env = {"ME": "a", "PEERS": "a\nb\nc\n", "OUT": str(self.tmp), "ARTIFACT": "programs-x", "GITHUB_REPOSITORY": "o/r",
               "GITHUB_RUN_ID": "1", "PATH": f"{bin_}:{os.environ['PATH']}"}
        for patch in (mock.patch.dict(os.environ, env), mock.patch.object(ci.time, "monotonic", lambda: self.now),
                      mock.patch.object(ci.time, "sleep", self.sleep), mock.patch.object(ci, "api", self.api),
                      mock.patch.object(ci.subprocess, "run", self.run_)):
            patch.start()
            self.addCleanup(patch.stop)

    def packed(self, leave_out=(), references=path("glibc", "4") + "\n", broken=False):
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w") as z:
            z.writestr("references", references)
            for p in self.THEIRS:
                name = os.path.basename(p)
                if p not in leave_out:
                    z.writestr(name, "\n" if broken else f"{name}\n")
        return out.getvalue()

    def sleep(self, seconds):
        self.now += seconds
        self.assertLess(self.now, 1000, "it waits for ever")

    def api(self, asked):
        if "/jobs" in asked:
            if self.states is None:
                raise subprocess.CalledProcessError(1, "gh")
            return {"jobs": [{"name": n, "status": s, "conclusion": c} for n, (s, c) in self.states.items()]}
        # The second of PEERS, so number 1.
        self.assertTrue(asked.endswith("artifacts?name=programs-x-1"), asked)
        there = self.brought_at is not None and self.now >= self.brought_at
        return {"artifacts": [{"id": 5, "expired": False}] if there else []}

    real = staticmethod(subprocess.run)

    def run_(self, command, **more):
        if command[0] == "gh":
            self.assertEqual(command[-1], "repos/o/r/actions/artifacts/5/zip")
            more["stdout"].write(self.zip)
            return None
        # Its waiting would run on this test's clock.
        more.pop("timeout", None)
        return self.real(command, **more)

    def take(self):
        said = io.StringIO()
        with redirect_stdout(said):
            ci.take()
        return said.getvalue(), sorted(p.name for p in self.store.iterdir())

    def test_what_a_peer_compiled_is_in_the_store(self):
        self.brought_at = 20
        said, store = self.take()
        self.assertIn("b brought 2 after", said)
        self.assertEqual(store, sorted(os.path.basename(p) for p in self.THEIRS))
        # What they refer to came from a cache first.
        self.assertIn(path("glibc", "4"), (self.tmp / "built").read_text())
        self.assertLess(self.now, 20 + 2 * ci.PAUSE)

    def test_a_peer_that_ended_right_after_its_upload_has_brought_it(self):
        self.states = {"b": ("completed", "failure")}
        self.assertIn("b brought 2", self.take()[0])

    def test_nobody_waits_for_a_peer_that_brings_nothing(self):
        self.brought_at = None
        for states, longest in (({"b": ("completed", "failure")}, 0), ({"b": ("completed", "cancelled")}, 0),
                                ({"b": ("queued", None)}, 0), ({"b": ("in_progress", None)}, ci.PATIENCE + ci.PAUSE),
                                ({}, ci.PATIENCE + ci.PAUSE), (None, ci.PATIENCE + ci.PAUSE)):
            with self.subTest(states=states):
                self.states, self.now = states, 0.0
                said, store = self.take()
                self.assertIn("compiled here", said)
                self.assertEqual(store, [])
                self.assertLessEqual(self.now, longest)

    def test_what_is_broken_is_left_and_said(self):
        for what, packed in {"no zip": b"nothing", "no export": self.packed(broken=True), "no path": self.packed(references="--option x\n")}.items():
            with self.subTest(what):
                self.zip = packed
                self.assertIn("::warning title=ci-programs::what b brought is of no use", self.take()[0])

    def test_of_a_peer_that_dealt_otherwise_is_taken_what_there_is(self):
        self.zip = self.packed(leave_out=self.THEIRS[1:])
        said, store = self.take()
        self.assertIn("b brought 1 after", said)
        self.assertIn("compiled here, as nobody brought it: scootbg-compiled-1.0\n", said)
        self.assertEqual(store, [os.path.basename(self.THEIRS[0])])

    def test_what_nobody_asked_for_is_not_imported(self):
        (self.tmp / "hands.json").write_text(json.dumps({"a": [self.OURS], "b": self.THEIRS[1:]}))
        self.assertEqual(self.take()[1], [os.path.basename(self.THEIRS[1])])

    def test_nothing_is_imported_when_no_cache_has_what_it_refers_to(self):
        (self.tmp / "no-cache").touch()
        said, store = self.take()
        self.assertIn("of no use", said)
        self.assertEqual(store, [])

    def test_with_nothing_to_wait_for_nobody_is_asked(self):
        for hands in ({"a": []}, {"a": [self.OURS], "b": []}):
            (self.tmp / "hands.json").write_text(json.dumps(hands))
            with mock.patch.object(ci, "api", side_effect=AssertionError("asked")):
                self.assertEqual(self.take(), ("", []))

    def test_a_download_that_hangs_is_given_up(self):
        self.brought_at = 0
        hang = lambda command, **more: self.fail("no limit") if "timeout" not in more else (_ for _ in ()).throw(
            subprocess.TimeoutExpired(command, more["timeout"]))
        with mock.patch.object(ci.subprocess, "run", hang):
            said, store = self.take()
        self.assertIn("is of no use", said)
        self.assertEqual(store, [])

    def test_what_was_built_beside_and_is_long_gone_is_no_error(self):
        (self.tmp / "beside.pid").write_text("999999999")
        (self.tmp / "beside.log").write_text("two kernels\n")
        self.assertRegex(self.take()[0], "two kernels\n$")

    def test_what_was_built_beside_is_waited_for_and_told(self):
        child = subprocess.Popen(["sleep", "60"], start_new_session=True)
        self.addCleanup(child.wait)
        self.addCleanup(child.kill)
        # It ends while `take` waits for it, and stays a zombie, as nobody asks for it.
        patch = mock.patch.object(ci.time, "sleep", lambda s: (child.kill(), self.sleep(s), os.sched_yield()))
        patch.start()
        self.addCleanup(patch.stop)
        (self.tmp / "beside.pid").write_text(str(child.pid))
        (self.tmp / "beside.log").write_text(f"two kernels\n  {path('x.drv')}\nerror: no\n")
        self.assertRegex(self.take()[0], "two kernels\nerror: no\n$")


class ShareTest(unittest.TestCase):
    def test_github_is_asked_again_once(self):
        answers = [subprocess.TimeoutExpired("gh", 30), {"jobs": [{"name": "a", "status": "queued", "conclusion": None}]}]
        with mock.patch.dict(os.environ, {"GITHUB_RUN_ID": "1"}), mock.patch.object(ci, "api", side_effect=answers), \
                mock.patch.object(ci.time, "sleep"), redirect_stdout(io.StringIO()):
            self.assertEqual(ci.jobs(), {"a": ("queued", None)})

    def test_a_job_that_is_none_of_the_peers_fails(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(
                os.environ, {"ME": "x", "PEERS": "a\nb", "KIND": "compiled", "OUT": tmp}):
            with self.assertRaisesRegex(SystemExit, "x is none of PEERS"):
                ci.share(".#x")

    def test_a_kind_that_names_nothing_fails(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(
                os.environ, {"ME": "a", "PEERS": "a\nb", "KIND": "compilde", "OUT": tmp, "BESIDE": ""}), mock.patch.object(
                ci, "derivations", return_value={path("scootbar-compiled-1.0.drv"): (set(), path("scootbar-compiled-1.0"))}):
            with self.assertRaisesRegex(SystemExit, "made of no derivation"):
                ci.share(".#x")

    def share(self, lacking, states):
        """(its output, the hands, what it built, what it says to the next step) of job a."""
        graph = {path(f"{n}-compiled-1.0.drv"): (set(), path(f"{n}-compiled-1.0")) for n in ("scoot", "scootbar", "scootbg")}
        built, packed = [], []

        def run(command, **_):
            built.extend(x for x in command if x.endswith("^*"))
            return "\n".join(built)
        with tempfile.TemporaryDirectory() as tmp:
            env = {"ME": "a", "PEERS": "a\nb", "KIND": "compiled", "OUT": tmp + "/o", "BESIDE": "", "GITHUB_OUTPUT": tmp + "/said"}
            with mock.patch.dict(os.environ, env), mock.patch.object(ci, "derivations", return_value=graph), mock.patch.object(
                    ci, "lacking", return_value=({path(f"{n}-compiled-1.0.drv") for n in lacking} | {path("blood.drv")}, set())), mock.patch.object(
                    ci, "jobs", return_value=states), mock.patch.object(ci, "run", run), mock.patch.object(
                    ci, "pack", lambda b, to: packed.extend(b)), redirect_stdout(io.StringIO()):
                ci.share(".#x")
            said = Path(tmp, "said")
            return json.loads(Path(tmp, "o/hands.json").read_text()), built, said.read_text() if said.exists() else ""

    def test_it_compiles_its_share_and_names_the_rest(self):
        hands, built, said = self.share(("scoot", "scootbar", "scootbg"), {"a": ("in_progress", None), "b": ("in_progress", None)})
        self.assertEqual(built, [path("scoot-compiled-1.0.drv^*")])
        self.assertEqual(hands, {"a": [path("scoot-compiled-1.0")], "b": [path("scootbar-compiled-1.0"), path("scootbg-compiled-1.0")]})
        self.assertEqual(said, "number=0\n")

    def test_alone_it_compiles_all_and_hands_on_nothing(self):
        hands, built, said = self.share(("scoot", "scootbar"), {"a": ("in_progress", None), "b": ("completed", "skipped")})
        self.assertEqual((len(built), list(hands), said), (2, ["a"], ""))

    def test_what_a_cache_has_is_not_compiled(self):
        hands, built, said = self.share((), {"a": ("in_progress", None), "b": ("in_progress", None)})
        self.assertEqual((sum(hands.values(), []), built, said), ([], [], ""))


if __name__ == "__main__":
    unittest.main()
