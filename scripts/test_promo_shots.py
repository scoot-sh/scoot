#!/usr/bin/env python3
"""Tests for scripts/promo-shots.sh's refusals (everything it checks before
it fetches anything or enters its namespaces), for its process-list
check, the guard that refuses a shot while a command line names the
caller's home or checkout, and for the tour stitch, which joins the
clips into one video.
Run: python3 scripts/test_promo_shots.py

Each case runs the real script with a stub BIN (empty executables under
the binary names it needs) and a PATH holding only what the case wants,
so nothing is built, fetched or launched. The full run (namespaces, apps,
captures) needs nix and a few minutes; dev/promo-shots.md covers it.
"""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "promo-shots.sh"
BINARIES = ("scoot", "scoot-look", "scootbg", "scootbar", "scootnotify", "scootlaunch", "scootlock")


class PromoShotsRefusals(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.bin = self.tmp / "bin"
        self.bin.mkdir()
        for name in BINARIES:
            path = self.bin / name
            path.write_text("#!/bin/sh\nexit 0\n")
            path.chmod(0o755)
        # A PATH with the basics the script's outer stage uses, and no nix.
        self.path = self.tmp / "path"
        self.path.mkdir()
        for tool in ("bash", "sed", "dirname", "mkdir", "env"):
            found = shutil.which(tool)
            if found:
                (self.path / tool).symlink_to(found)

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def run_script(self, *args, path=None, **env):
        full_env = {"PATH": str(path or self.path), "BIN": str(self.bin), "HOME": str(self.tmp)}
        full_env.update(env)
        return subprocess.run(
            ["bash", str(SCRIPT), *args],
            env=full_env,
            capture_output=True,
            text=True,
            timeout=30,
        )

    def test_an_unknown_mode_is_refused_with_the_usage(self):
        result = self.run_script("movie", "afterglow", str(self.tmp / "out"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("stills|clips|all", result.stderr)

    def test_missing_arguments_are_refused(self):
        result = self.run_script("stills")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("usage", result.stderr)

    def test_an_unknown_look_is_refused_by_name(self):
        result = self.run_script("stills", "no-such-look", str(self.tmp / "out"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no shipped look named 'no-such-look'", result.stderr)

    def test_an_unknown_size_is_refused_by_name(self):
        result = self.run_script("stills", "afterglow", str(self.tmp / "out"), SIZES="1080p 8k")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("unknown size '8k'", result.stderr)

    def test_an_unknown_clip_size_is_refused_by_name(self):
        result = self.run_script("clips", "afterglow", str(self.tmp / "out"), CLIP_SIZE="720p")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("unknown size '720p'", result.stderr)

    def test_a_missing_binary_is_named_with_the_build_command(self):
        (self.bin / "scootlock").unlink()
        result = self.run_script("stills", "afterglow", str(self.tmp / "out"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("scootlock missing", result.stderr)
        self.assertIn("cargo build --release", result.stderr)

    def make_target(self, *profiles):
        target = self.tmp / "target"
        for profile in profiles:
            (target / profile).mkdir(parents=True)
            for name in BINARIES:
                path = target / profile / name
                path.write_text("#!/bin/sh\nexit 0\n")
                path.chmod(0o755)
        return target

    def run_without_bin(self, target):
        env = {"PATH": str(self.path), "HOME": str(self.tmp), "CARGO_TARGET_DIR": str(target)}
        return subprocess.run(
            ["bash", str(SCRIPT), "clips", "afterglow", str(self.tmp / "out")],
            env=env, capture_output=True, text=True, timeout=30,
        )

    def test_release_builds_are_preferred_when_all_are_there(self):
        target = self.make_target("debug", "release")
        result = self.run_without_bin(target)
        self.assertIn(f"binaries from {target / 'release'}", result.stdout)
        self.assertNotIn("debug builds draw slowly", result.stderr)

    def test_a_partial_release_dir_falls_back_to_debug_and_says_so(self):
        target = self.make_target("debug", "release")
        (target / "release" / "scootlock").unlink()
        result = self.run_without_bin(target)
        self.assertIn(f"binaries from {target / 'debug'}", result.stdout)
        self.assertIn("debug builds draw slowly", result.stderr)

    def test_no_nix_is_a_refusal_before_anything_runs(self):
        out = self.tmp / "out"
        result = self.run_script("stills", "afterglow", str(out))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("needs nix", result.stderr)
        self.assertFalse(out.exists(), "nothing is written before the checks pass")

    def test_an_existing_size_dir_is_refused_and_left_alone(self):
        out = self.tmp / "out"
        sentinel = out / "afterglow" / "1080p" / "hero.png"
        sentinel.parent.mkdir(parents=True)
        sentinel.write_text("an earlier shot")
        result = self.run_script("stills", "afterglow", str(out), SIZES="1080p")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("afterglow/1080p exists", result.stderr)
        self.assertEqual(sentinel.read_text(), "an earlier shot")

    def test_an_existing_clips_dir_is_refused(self):
        out = self.tmp / "out"
        (out / "afterglow" / "clips").mkdir(parents=True)
        result = self.run_script("clips", "afterglow", str(out))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("afterglow/clips exists", result.stderr)

    def test_other_sizes_already_shot_do_not_block_a_new_one(self):
        out = self.tmp / "out"
        (out / "afterglow" / "4k").mkdir(parents=True)
        result = self.run_script("stills", "afterglow", str(out), SIZES="1080p")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("needs nix", result.stderr)


class PromoShotsProcessListCheck(unittest.TestCase):
    """`promo-shots.sh --check-cmdlines [PATH...]` scans /proc the way the
    session does before every shot. The fake home reaches the script only
    through the environment, so the only command lines that can hold it
    are the ones a case starts on purpose."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.home = self.tmp / "home" / "alice"
        self.checkout = self.home / "code" / "scoot"
        (self.checkout / "scripts").mkdir(parents=True)
        shutil.copy(SCRIPT, self.checkout / "scripts" / "promo-shots.sh")

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def check(self, script, home=None):
        # The path to look for goes in through HOME, never argv: on the
        # checker's own command line it would always be found.
        env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(home or self.home)}
        return subprocess.run(
            ["bash", str(script), "--check-cmdlines"],
            env=env, capture_output=True, text=True, timeout=60,
        )

    def test_a_run_from_under_the_callers_home_is_caught(self):
        # Invoked by a path under the fake home: its own command line leaks.
        result = self.check(self.checkout / "scripts" / "promo-shots.sh")
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(str(self.home), result.stderr)
        self.assertIn("in its command line", result.stderr)

    def test_a_run_from_a_neutral_path_passes(self):
        result = self.check(SCRIPT)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_another_process_naming_the_checkout_is_caught_until_it_ends(self):
        holder = subprocess.Popen(
            ["sh", "-c", "read -r _", str(self.checkout / "scripts" / "promo-shots.sh")],
            stdin=subprocess.PIPE,
        )
        try:
            result = self.check(SCRIPT, home=self.checkout)
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertIn(f"pid {holder.pid} ", result.stderr)
        finally:
            holder.communicate(b"\n", timeout=10)
        after = self.check(SCRIPT, home=self.checkout)
        self.assertEqual(after.returncode, 0, after.stderr)

    def test_the_neutral_roots_are_not_leaks(self):
        # A caller whose home is /tmp would otherwise match every path the
        # session uses (/tmp/scoot, /tmp/src, /tmp/out).
        for home in ("/tmp", "/tmp/scoot", "/"):
            result = self.check(SCRIPT, home=home)
            self.assertEqual(result.returncode, 0, f"{home}: {result.stderr}")


TOUR = ("opening", "notification", "columns", "switcher-super", "lock")


class PromoShotsTour(unittest.TestCase):
    """`promo-shots.sh --stitch-plan DIR` prints the clips the tour joins,
    in order; `--stitch DIR` joins them into DIR/tour.mp4 and tour.webm.
    The plan needs no ffmpeg; the stitch cases make tiny real clips and
    skip where ffmpeg is missing."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.clips = self.tmp / "clips"
        self.clips.mkdir()

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def run_hook(self, hook):
        env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(self.tmp)}
        return subprocess.run(
            ["bash", str(SCRIPT), hook, str(self.clips)],
            env=env, capture_output=True, text=True, timeout=300,
        )

    def touch(self, *names):
        for name in names:
            (self.clips / f"{name}.mp4").write_bytes(b"")

    def test_the_tour_runs_blank_to_lock_in_order(self):
        self.touch(*reversed(TOUR))
        result = self.run_hook("--stitch-plan")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.split(), [str(self.clips / f"{n}.mp4") for n in TOUR])

    def test_a_missing_clip_is_left_out_and_named(self):
        # No throwaway PAM service means no lock clip: the tour goes on
        # without it and says so.
        self.touch(*TOUR[:-1])
        result = self.run_hook("--stitch-plan")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(result.stdout.split()), len(TOUR) - 1)
        self.assertIn("no lock clip", result.stderr)

    def test_no_clips_at_all_is_a_refusal(self):
        result = self.run_hook("--stitch-plan")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("nothing to stitch", result.stderr)

    def test_other_clips_in_the_dir_are_not_in_the_tour(self):
        self.touch(*TOUR, "switcher-alt", "launcher")
        result = self.run_hook("--stitch-plan")
        self.assertNotIn("launcher", result.stdout)
        self.assertNotIn("switcher-alt", result.stdout)

    def test_an_existing_tour_is_refused_and_left_alone(self):
        self.touch(*TOUR)
        (self.clips / "tour.mp4").write_text("an earlier tour")
        result = self.run_hook("--stitch")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("tour.mp4 exists", result.stderr)
        self.assertEqual((self.clips / "tour.mp4").read_text(), "an earlier tour")

    def make_clip(self, name, seconds, color):
        subprocess.run(
            ["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
             f"color=c={color}:s=320x180:r=60:d={seconds}",
             "-c:v", "libx264", "-pix_fmt", "yuv420p", str(self.clips / f"{name}.mp4")],
            check=True, timeout=120,
        )

    def duration(self, path):
        out = subprocess.run(
            ["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(path)],
            check=True, capture_output=True, text=True,
        )
        return float(out.stdout)

    def test_the_stitch_joins_every_clip_end_to_end_silently(self):
        if not (shutil.which("ffmpeg") and shutil.which("ffprobe")):
            self.skipTest("no ffmpeg")
        for name, color in zip(TOUR, ("black", "red", "green", "blue", "white")):
            self.make_clip(name, 1, color)
        result = self.run_hook("--stitch")
        self.assertEqual(result.returncode, 0, result.stderr)
        for ext in ("mp4", "webm"):
            tour = self.clips / f"tour.{ext}"
            self.assertAlmostEqual(self.duration(tour), len(TOUR), delta=0.2)
            streams = subprocess.run(
                ["ffprobe", "-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0", str(tour)],
                check=True, capture_output=True, text=True,
            ).stdout.split()
            self.assertEqual(streams, ["video"], f"{ext}: silent, one video stream")


if __name__ == "__main__":
    unittest.main()
