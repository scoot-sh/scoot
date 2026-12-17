#!/usr/bin/env python3
"""Tests for scripts/promo-nixos.sh, the host's half of `nix run .#promo`:
what it refuses before a VM boots, what it hands the VM, and how the set
that comes back lands in OUT. Also that the workflow running it stays
manual and read-only.
Run: python3 scripts/test_promo_nixos.py

A fake test driver stands in for the VM, so nothing is built or booted. The
real run needs nix and KVM; dev/promo-shots.md covers it.
"""

import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "promo-nixos.sh"

# Unpacks what the script hands the VM into SEEN, then returns what the
# guest's promo-shots.sh would: a finished set, or a failed run's partial.
FAKE_VM = """#!/usr/bin/env bash
set -eu
[ "$1" = --output_directory ]
out=$2
mkdir -p "$SEEN"
tar -C "$SEEN" -xf "$PROMO_INPUT"
[ "$FAKE" != nothing ] || exit 3
. "$SEEN/arguments"
printf '%s\\n' "${args[@]}" "sizes=${SIZES-}" "commit=${PROMO_COMMIT-}" >"$SEEN/parsed"
work=$(mktemp -d)
look=$work/promo/afterglow
set=$look/runs/$STAMP
[ "$FAKE" = set ] || set=$look/runs/.$STAMP.partial
mkdir -p "$set/1080p"
touch "$look/.promo-shots" "$set/.promo-shots"
echo "$STAMP" >"$set/1080p/hero.png"
[ "$FAKE" != set ] || ln -s "runs/$STAMP" "$look/latest"
tar -C "$work" -cf "$out/promo.tar" promo
rm -rf "$work"
[ "$FAKE" = set ]
"""


def git(repo, *args):
    identity = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]
    return subprocess.run(["git", "-C", str(repo), *identity, *args], check=True,
                          capture_output=True, text=True).stdout.strip()


class PromoNixos(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.repo = self.tmp / "checkout"
        (self.repo / "scripts").mkdir(parents=True)
        shutil.copy(SCRIPT.with_name("promo-shots.sh"), self.repo / "scripts")
        (self.repo / "looks" / "afterglow").mkdir(parents=True)
        (self.repo / "looks" / "afterglow" / "look.toml").write_text('name = "afterglow"\n')
        git(self.repo, "init", "-q")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-qm", "first")
        self.vm = self.tmp / "vm"
        self.vm.write_text(FAKE_VM)
        self.vm.chmod(0o755)
        self.kvm = self.tmp / "kvm"
        self.kvm.touch()
        self.seen = self.tmp / "seen"
        self.out = self.tmp / "out"
        self.look = self.out / "afterglow"

    def run_script(self, *args, cwd=None, fake="set", stamp="20260101T000000Z", **env):
        full_env = {"PATH": os.environ["PATH"], "HOME": str(self.tmp), "TMPDIR": str(self.tmp),
                    "PROMO_VM": str(self.vm), "PROMO_KVM": str(self.kvm), "SEEN": str(self.seen),
                    "FAKE": fake, "STAMP": stamp, **env}
        return subprocess.run(["bash", str(SCRIPT), *args], cwd=cwd or self.repo, env=full_env,
                              capture_output=True, text=True, timeout=60)

    def assert_refused(self, result, message):
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(message, result.stderr)
        self.assertFalse(self.seen.exists(), "refused before the VM boots")

    def test_bad_arguments_are_refused_before_the_vm_boots(self):
        out = str(self.out)
        for args, message in (
            (("stills", "afterglow"), "usage"),
            (("movie", "afterglow", out), "usage"),
            (("--replace", "stills", "afterglow", out), "takes no '--replace'"),
            (("--config", "f", "stills", "afterglow", out), "takes no '--config'"),
            (("stills", "./looks/afterglow", out), "not a path"),
            (("stills", "nosuchlook", out), "no shipped look named 'nosuchlook'"),
            (("--only", "hero,movie", "stills", "afterglow", out), "unknown name 'movie'"),
            (("--only=tour", "stills", "afterglow", out), "unknown name 'tour'"),
        ):
            with self.subTest(args=args):
                self.assert_refused(self.run_script(*args), message)
        self.assert_refused(self.run_script("stills", "afterglow", out, PROMO_COMMIT="nope"), "is not a commit")
        for name in ("SIZES", "CLIP_SIZE"):
            self.assert_refused(self.run_script("stills", "afterglow", out, **{name: "junk"}), "unknown size 'junk'")
        self.assert_refused(self.run_script("stills", "afterglow", out, cwd=self.tmp), "from a scoot checkout")

    def test_uncommitted_changes_are_refused_but_untracked_files_are_not(self):
        (self.repo / "result").write_text("untracked")
        self.assertEqual(self.run_script("stills", "afterglow", str(self.out)).returncode, 0)
        shutil.rmtree(self.seen)
        (self.repo / "looks" / "afterglow" / "look.toml").write_text('name = "afterglow" # edited\n')
        self.assert_refused(self.run_script("stills", "afterglow", str(self.out)), "uncommitted changes")

    def test_only_stills_run_without_kvm(self):
        for mode in ("stills", "clips", "all"):
            for kvm in (True, False):
                with self.subTest(mode=mode, kvm=kvm):
                    shutil.rmtree(self.out, ignore_errors=True)
                    shutil.rmtree(self.seen, ignore_errors=True)
                    device = self.kvm if kvm else self.tmp / "no-kvm"
                    result = self.run_script(mode, "afterglow", str(self.out), PROMO_KVM=str(device))
                    if kvm:
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertNotIn("KVM", result.stderr)
                    elif mode == "stills":
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertIn("no KVM", result.stderr)
                    else:
                        self.assert_refused(result, "clips need KVM")

    def test_the_vm_gets_the_arguments_and_head_without_this_machines_paths(self):
        first = git(self.repo, "rev-parse", "HEAD")
        (self.repo / "new.txt").write_text("new\n")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-qm", "second")
        result = self.run_script("--only", "hero,duo", "stills", "afterglow", str(self.out),
                                 SIZES="1080p 4k", PROMO_COMMIT=first[:12])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.seen / "parsed").read_text().splitlines(),
                         ["--only=hero,duo", "stills", "afterglow", "sizes=1080p 4k", f"commit={first}"])
        guest = self.seen / "repo"
        self.assertEqual(git(guest, "rev-parse", "HEAD"), git(self.repo, "rev-parse", "HEAD"))
        self.assertEqual((guest / "new.txt").read_text(), "new\n")
        self.assertEqual(git(guest, "cat-file", "-t", first), "commit")
        self.assertEqual(git(guest, "status", "--porcelain"), "")
        for path in self.seen.rglob("*"):
            if path.is_file():
                self.assertNotIn(str(self.tmp).encode(), path.read_bytes(), f"{path} names this machine's path")

    def test_git_never_repacks_the_clone_while_it_is_archived(self):
        # A fetch starts git's maintenance in the background, and tar fails
        # on a file that changes while it reads it.
        trace = self.tmp / "trace"
        result = self.run_script("stills", "afterglow", str(self.out), PROMO_COMMIT="HEAD", GIT_TRACE=str(trace))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("fetch", trace.read_text())
        self.assertEqual(re.findall(r"built-in: git (?:maintenance|gc).*", trace.read_text()), [])

    def test_a_new_set_joins_the_old_ones_and_moves_latest(self):
        for stamp in ("20260101T000000Z", "20260102T000000Z"):
            result = self.run_script("stills", "afterglow", str(self.out), stamp=stamp)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(os.readlink(self.look / "latest"), f"runs/{stamp}")
            self.assertEqual((self.look / "latest" / "1080p" / "hero.png").read_text(), f"{stamp}\n")
        self.assertEqual(sorted(p.name for p in (self.look / "runs").iterdir()),
                         ["20260101T000000Z", "20260102T000000Z"])
        self.assertTrue((self.look / ".promo-shots").is_file())

    def test_a_failed_run_brings_its_logs_and_leaves_latest(self):
        self.assertEqual(self.run_script("stills", "afterglow", str(self.out)).returncode, 0)
        result = self.run_script("stills", "afterglow", str(self.out), fake="partial", stamp="20260102T000000Z")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("latest is unchanged; logs in", result.stderr)
        self.assertTrue((self.look / "runs" / ".20260102T000000Z.partial" / "1080p").is_dir())
        self.assertEqual(os.readlink(self.look / "latest"), "runs/20260101T000000Z")

    def test_a_vm_that_returns_nothing_is_a_failure(self):
        result = self.run_script("stills", "afterglow", str(self.out), fake="nothing")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("returned nothing (rc=3)", result.stderr)
        self.assertFalse(self.out.exists())

    def test_a_look_dir_promo_shots_did_not_make_is_left_alone(self):
        self.look.mkdir(parents=True)
        (self.look / "notes.txt").write_text("keep me")
        self.assert_refused(self.run_script("stills", "afterglow", str(self.out)), "did not make")
        self.assertEqual([p.name for p in self.look.iterdir()], ["notes.txt"])


class PromoWorkflow(unittest.TestCase):
    TEXT = (ROOT / ".github" / "workflows" / "promo.yml").read_text()

    def test_it_starts_by_hand_only(self):
        block = re.search(r"(?ms)^on:\n(.*?)^\S", self.TEXT).group(1)
        self.assertEqual(re.findall(r"(?m)^  (\w+):", block), ["workflow_dispatch"])

    def test_its_token_can_only_read(self):
        self.assertEqual(re.findall(r"(?m)^ *permissions:\n((?: +\S.*\n)+)", self.TEXT), ["  contents: read\n"])
        self.assertNotIn("secrets.", self.TEXT)

    def test_the_log_shows_the_clips_of_a_failed_run_too(self):
        command = re.search(r"each clip caught\n.*\n +run: (.*)", self.TEXT).group(1)
        for name, text in (("20260101T000000Z", "opening 1 frames\n"), (".20260101T000000Z.partial", "lock 2 frames\n"),
                           (None, "no clips\n")):
            with self.subTest(set=name), tempfile.TemporaryDirectory() as tmp:
                if name:
                    clips = Path(tmp) / "promo" / "linen" / "runs" / name / "clips"
                    clips.mkdir(parents=True)
                    (clips / "capture.txt").write_text(text)
                result = subprocess.run(["bash", "-e", "-c", command], env={**os.environ, "RUNNER_TEMP": tmp},
                                        capture_output=True, text=True, timeout=30)
                self.assertEqual((result.returncode, result.stdout), (0, text))

    def test_every_action_is_pinned_to_a_commit(self):
        uses = re.findall(r"uses: (\S+)", self.TEXT)
        self.assertTrue(uses)
        for action in uses:
            self.assertRegex(action, r"@[0-9a-f]{40}$")


if __name__ == "__main__":
    unittest.main()
