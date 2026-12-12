#!/usr/bin/env python3
"""Tests for scripts/promo-shots.sh's refusals (everything it checks before
it fetches anything or enters its namespaces) and for its process-list
check, the guard that refuses a shot while a command line names the
caller's home or checkout.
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
        self.assertIn("cargo build", result.stderr)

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


if __name__ == "__main__":
    unittest.main()
