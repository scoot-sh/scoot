#!/usr/bin/env python3
"""Tests for scripts/promo-shots.sh's refusals: everything it checks before
it fetches anything or enters its namespaces.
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


if __name__ == "__main__":
    unittest.main()
