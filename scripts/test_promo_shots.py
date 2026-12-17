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

import json
import os
import shutil
import subprocess
import tempfile
import tomllib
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
            # /usr/bin first: a session's PATH may wrap tools (rm) in guards.
            found = shutil.which(tool, path="/usr/bin:/bin") or shutil.which(tool)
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

    def test_a_release_build_older_than_the_debug_one_is_named(self):
        target = self.make_target("debug", "release")
        old = 1_700_000_000
        for name in BINARIES:
            os.utime(target / "release" / name, (old, old))
        result = self.run_without_bin(target)
        self.assertIn(f"binaries from {target / 'release'}", result.stdout)
        self.assertIn("is newer than the release one", result.stderr)

    def test_a_fresh_release_build_draws_no_staleness_warning(self):
        target = self.make_target("debug", "release")
        old = 1_700_000_000
        for name in BINARIES:
            os.utime(target / "debug" / name, (old, old))
        result = self.run_without_bin(target)
        self.assertNotIn("is newer than the release one", result.stderr)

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

    def test_prebuilt_apps_stand_in_for_nix_and_only_for_nix(self):
        # PROMO_APPS set or not, nix there or not. The stub nix records its
        # arguments and fails, so a run that reaches it stops there; one that
        # skips it stops at the stub unshare.
        calls = self.tmp / "calls"
        bins = {"nix": f'#!/bin/sh\necho "$@" >"{calls}"\nexit 1\n', "unshare": "#!/bin/sh\necho reached-session >&2\nexit 1\n"}
        for tool in ("date", "mktemp", "chmod", "rm"):
            (self.path / tool).symlink_to(shutil.which(tool, path="/usr/bin:/bin") or shutil.which(tool))
        (self.path / "unshare").write_text(bins["unshare"])
        (self.path / "unshare").chmod(0o755)
        apps = self.tmp / "app"
        apps.mkdir()
        for given in (True, False):
            for nix in (True, False):
                with self.subTest(apps=given, nix=nix):
                    calls.unlink(missing_ok=True)
                    (self.path / "nix").unlink(missing_ok=True)
                    if nix:
                        (self.path / "nix").write_text(bins["nix"])
                        (self.path / "nix").chmod(0o755)
                    env = {"PROMO_APPS": f"{apps} {apps}"} if given else {}
                    result = self.run_script("stills", "afterglow", str(self.tmp / f"out-{given}-{nix}"),
                                             TMPDIR=str(self.tmp), **env)
                    self.assertEqual("reached-session" in result.stderr, given, result.stderr)
                    self.assertEqual(calls.exists(), nix and not given)
                    self.assertEqual("needs nix" in result.stderr, not nix and not given)

    def test_nix_builds_every_listed_package(self):
        calls = self.tmp / "calls"
        (self.path / "nix").write_text(f'#!/bin/sh\necho "$@" >"{calls}"\nexit 1\n')
        (self.path / "nix").chmod(0o755)
        self.run_script("stills", "afterglow", str(self.tmp / "out"), NIXPKGS="pinned")
        listed = [line for line in (SCRIPT.parent / "promo-packages").read_text().splitlines()
                  if line and not line.startswith("#")]
        self.assertIn("fastfetch", listed)
        self.assertEqual([a for a in calls.read_text().split() if a.startswith("pinned#")],
                         [f"pinned#{name}" for name in listed])

    def test_the_session_can_look_up_the_looks_fonts(self):
        # `scoot look apply` finds a font's file with fc-match, and without
        # it draws the bar and the terminals in some other font.
        self.assertIn("fontconfig", (SCRIPT.parent / "promo-packages").read_text().splitlines())
        # The note's wording is pinned by scootctl's look/apply/tests.rs.
        log = self.tmp / "look.log"
        for note, found in (("note: font ui `Inter`: /fonts/Inter.ttc", True),
                            ("note: no `fc-match` on PATH: font files unchecked", False)):
            with self.subTest(note=note):
                log.write_text(f"applied: linen\n{note}\n")
                result = subprocess.run(["bash", str(SCRIPT), "--check-look-log", str(log)],
                                        capture_output=True, text=True, timeout=30)
                self.assertEqual(result.returncode == 0, found)
                self.assertEqual("the look's fonts were not found" in result.stderr, not found)

    def test_a_missing_prebuilt_app_is_named(self):
        result = self.run_script("stills", "afterglow", str(self.tmp / "out"), PROMO_APPS="/nowhere/foot")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("PROMO_APPS names /nowhere/foot", result.stderr)

    def test_fastfetch_shows_the_distro_only_where_it_is_nixos(self):
        for text, nixos in (('NAME=NixOS\nID=nixos\n', True), ('ID="nixos"\n', True),
                            ("ID=ubuntu\nID_LIKE=debian\n", False), ("ID=other\nID_LIKE=nixos\n", False),
                            ("VARIANT_ID=nixos\n", False), (None, False)):
            with self.subTest(os_release=text):
                release = self.tmp / "os-release"
                release.unlink(missing_ok=True)
                if text is not None:
                    release.write_text(text)
                result = subprocess.run(["bash", str(SCRIPT), "--fastfetch-config", "linen", str(release)],
                                        capture_output=True, text=True, timeout=30)
                self.assertEqual(result.returncode, 0, result.stderr)
                config = json.loads(result.stdout)
                self.assertEqual("os" in config["modules"], nixos)
                self.assertEqual(config["logo"].get("source") == "nixos", nixos)
                self.assertEqual(config["logo"]["type"], "builtin" if nixos else "data")
                self.assertIn({"type": "custom", "key": "Look", "format": "linen"}, config["modules"])
                for private in ("host", "kernel", "cpu", "memory", "uptime"):
                    self.assertNotIn(private, config["modules"])
        # Only a run on NixOS would show the session reading another file.
        self.assertIn('\nfastfetch_config "$LOOK" /etc/os-release >', SCRIPT.read_text())

    def test_a_look_dir_the_script_did_not_make_is_refused_and_left_alone(self):
        out = self.tmp / "out"
        sentinel = out / "afterglow" / "1080p" / "hero.png"
        sentinel.parent.mkdir(parents=True)
        sentinel.write_text("someone else's file")
        result = self.run_script("stills", "afterglow", str(out), SIZES="1080p")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("did not make", result.stderr)
        self.assertEqual(sentinel.read_text(), "someone else's file")

    def test_replace_refuses_a_look_dir_without_the_marker(self):
        out = self.tmp / "out"
        sentinel = out / "afterglow" / "notes.txt"
        sentinel.parent.mkdir(parents=True)
        sentinel.write_text("keep me")
        result = self.run_script("--replace", "stills", "afterglow", str(out))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("--replace will not delete them", result.stderr)
        self.assertEqual(sentinel.read_text(), "keep me")

    def test_an_unknown_only_name_is_refused_with_the_names(self):
        result = self.run_script("--only", "hero,movie", "stills", "afterglow", str(self.tmp / "out"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("unknown name 'movie'", result.stderr)
        self.assertIn("hero duo trio", result.stderr)

    def test_only_names_follow_the_mode(self):
        # The tour is a clip: not a still.
        result = self.run_script("--only", "tour", "stills", "afterglow", str(self.tmp / "out"))
        self.assertIn("unknown name 'tour'", result.stderr)
        result = self.run_script("--only", "notification,tour", "clips", "afterglow", str(self.tmp / "out"))
        self.assertIn("needs nix", result.stderr)

    def test_an_unknown_option_is_refused(self):
        result = self.run_script("--frobnicate", "stills", "afterglow", str(self.tmp / "out"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("unknown option '--frobnicate'", result.stderr)


class PromoShotsOverrides(unittest.TestCase):
    """--config, --bar and a look path: refused unless usable, and the
    config merged so the keys the shots depend on are the script's."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.bin = self.tmp / "bin"
        self.bin.mkdir()
        for name in BINARIES:
            path = self.bin / name
            path.write_text("#!/bin/sh\nexit 0\n")
            path.chmod(0o755)

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def run_script(self, *args):
        env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "BIN": str(self.bin), "HOME": str(self.tmp)}
        return subprocess.run(["bash", str(SCRIPT), *args], env=env, capture_output=True, text=True, timeout=30)

    def merged(self, user_text, scale="2", extra=""):
        user = self.tmp / "user.toml"
        user.write_text(user_text)
        result = self.run_script("--merge-config", str(user), scale, extra)
        self.assertEqual(result.returncode, 0, result.stderr)
        return tomllib.loads(result.stdout)

    def test_without_a_config_the_session_is_zero_config_but_scale_and_widths(self):
        result = self.run_script("--merge-config", "/dev/null", "1", "")
        self.assertEqual(tomllib.loads(result.stdout), {
            "output": {"scale": 1},
            "layout": {"column_widths": [0.3333, 0.5, 0.6667, 1.0], "default_column_width": 1},
        })

    def test_the_callers_keys_pass_through_and_the_scripts_win(self):
        config = self.merged(
            "[layout]\ngaps = 12\ncolumn_widths = [\n  0.25,\n  0.75,\n]\ndefault_column_width = 0\n\n"
            "[output]\nscale = 1.5 # mine\n\n[appearance]\ncorner_radius = 4\n\n"
            '[binds]\n"Super+Return" = "spawn foot"\n')
        self.assertEqual(config["layout"], {"column_widths": [0.3333, 0.5, 0.6667, 1.0],
                                            "default_column_width": 1, "gaps": 12})
        self.assertEqual(config["output"], {"scale": 2})
        self.assertEqual(config["appearance"], {"corner_radius": 4})
        self.assertEqual(config["binds"], {"Super+Return": "spawn foot"})

    def test_per_output_scales_and_virtual_input_are_the_scripts(self):
        config = self.merged(
            '[[outputs]]\nname = "DP-1"\nscale = 2\n\n[virtual_input]\nenabled = false\n\n[toast]\nenabled = true\n',
            extra="\n[virtual_input]\nenabled = true\nbinds = true")
        self.assertNotIn("outputs", config)
        self.assertEqual(config["virtual_input"], {"enabled": True, "binds": True})
        self.assertEqual(config["toast"], {"enabled": True})

    def test_autostart_is_dropped_so_the_script_starts_the_bar_itself(self):
        config = self.merged(
            '[autostart]\ncommands = [\n  "spawn scootbar daemon",\n]\n\n[toast]\nenabled = true\n')
        self.assertNotIn("autostart", config)
        self.assertEqual(config["toast"], {"enabled": True})
        config = self.merged('autostart.commands = ["spawn scootbar daemon"]\n[appearance]\n')
        self.assertNotIn("autostart", config)

    def test_dotted_top_level_keys_are_overridden_too(self):
        config = self.merged('output.scale = 3\nlayout.default_column_width = 0\n[appearance]\n')
        self.assertEqual(config["output"], {"scale": 2})
        self.assertEqual(config["layout"]["default_column_width"], 1)

    def test_a_look_path_without_a_look_toml_is_refused(self):
        (self.tmp / "notalook").mkdir()
        result = self.run_script("stills", str(self.tmp / "notalook"), str(self.tmp / "out"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no look.toml in", result.stderr)

    def test_a_look_without_a_usable_name_is_refused(self):
        look = self.tmp / "bad"
        look.mkdir()
        (look / "look.toml").write_text('name = "../escape"\n')
        result = self.run_script("stills", str(look), str(self.tmp / "out"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('needs name = "..."', result.stderr)
        self.assertFalse((self.tmp / "out").exists())

    def test_an_unknown_shipped_name_points_at_the_path_form(self):
        result = self.run_script("stills", "nosuchlook", str(self.tmp / "out"))
        self.assertIn("give a path, such as ./nosuchlook", result.stderr)

    def test_a_missing_config_or_bar_file_is_refused(self):
        for flag in ("--config", "--bar"):
            result = self.run_script(flag, str(self.tmp / "missing.toml"), "stills", "afterglow", str(self.tmp / "out"))
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("is not a readable file", result.stderr)


# What the fake `unshare` writes: one stand-in still in the set it is given
# (PROMO_OUT), plus what the script passed it, then FAKE_RC as its status.
FAKE_UNSHARE = """#!/bin/sh
mkdir -p "$PROMO_OUT/1080p"
printf '%s' "$FAKE_TAG" >"$PROMO_OUT/1080p/hero.png"
printf '%s\\n' "only=$PROMO_ONLY" "commit=$PROMO_COMMIT_SHA" "look=$PROMO_LOOK" "data=$PROMO_DATA" "fonts=$PROMO_FONTS" >"$PROMO_OUT/passed.txt"
(cd "$PROMO_SCRATCH/scoot/overrides" && find . -type f | sort) >"$PROMO_OUT/overrides.txt"
if [ -n "$FAKE_CLIPS" ]; then mkdir -p "$PROMO_OUT/clips"; cp "$FAKE_CLIPS"/*.mp4 "$PROMO_OUT/clips/"; fi
exit "${FAKE_RC:-0}"
"""


class PromoShotsSets(unittest.TestCase):
    """Every run writes a fresh set under OUT/LOOK/runs/, latest moves only
    after a run succeeds, and --replace deletes only marked sets, only once
    the new one is done. A fake nix and unshare stand in for the fetch and
    the session, so the whole outer stage runs in a second."""

    TOOLS = ("bash", "sed", "dirname", "mkdir", "env", "date", "mv", "ln", "rm", "ls", "sort",
             "cat", "mktemp", "chmod", "find", "tr", "git", "basename", "readlink", "cp")

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.bin = self.tmp / "bin"
        self.bin.mkdir()
        for name in BINARIES:
            path = self.bin / name
            path.write_text("#!/bin/sh\nexit 0\n")
            path.chmod(0o755)
        self.path = self.tmp / "path"
        self.path.mkdir()
        for tool in self.TOOLS:
            # /usr/bin first: a session's PATH may wrap tools (rm) in guards.
            found = shutil.which(tool, path="/usr/bin:/bin") or shutil.which(tool)
            if found:
                (self.path / tool).symlink_to(found)
        for name, body in (("nix", "#!/bin/sh\nexit 0\n"), ("unshare", FAKE_UNSHARE)):
            path = self.path / name
            path.write_text(body)
            path.chmod(0o755)
        self.out = self.tmp / "out"
        self.look = self.out / "afterglow"

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def run_script(self, *args, tag="A", rc=0, **env):
        full_env = {"PATH": str(self.path), "BIN": str(self.bin), "HOME": str(self.tmp),
                    "TMPDIR": str(self.tmp), "FAKE_TAG": tag, "FAKE_RC": str(rc)}
        full_env.update(env)
        return subprocess.run(
            ["bash", str(SCRIPT), *args, "stills", "afterglow", str(self.out)],
            env=full_env, capture_output=True, text=True, timeout=60,
        )

    def finished_sets(self):
        runs = self.look / "runs"
        return sorted(p for p in runs.iterdir() if not p.name.startswith(".")) if runs.exists() else []

    def latest(self):
        return (self.look / "latest").resolve()

    def test_packages_with_apps_or_fonts_are_data_dirs(self):
        # scoot's clients look for the look's font under XDG_DATA_DIRS.
        for package, holds in (("app", "applications"), ("font", "fonts"), ("tool", "man")):
            (self.tmp / package / "share" / holds).mkdir(parents=True)
        result = self.run_script(PROMO_APPS=" ".join(str(self.tmp / p) for p in ("app", "font", "tool")))
        self.assertEqual(result.returncode, 0, result.stderr)
        passed = (self.latest() / "passed.txt").read_text().splitlines()
        self.assertIn(f"data={self.tmp}/app/share:{self.tmp}/font/share", passed)
        self.assertIn(f"fonts={self.tmp}/font/share/fonts", passed)

    def test_a_plain_rerun_writes_a_new_set_and_keeps_the_old(self):
        first = self.run_script(tag="first")
        self.assertEqual(first.returncode, 0, first.stderr)
        second = self.run_script(tag="second")
        self.assertEqual(second.returncode, 0, second.stderr)
        sets = self.finished_sets()
        self.assertEqual(len(sets), 2)
        self.assertEqual((sets[0] / "1080p" / "hero.png").read_text(), "first")
        self.assertEqual((sets[1] / "1080p" / "hero.png").read_text(), "second")
        self.assertEqual(self.latest(), sets[1].resolve())
        for d in (self.look, *sets):
            self.assertTrue((d / ".promo-shots").is_file(), f"{d} carries the marker")

    def test_a_failed_run_leaves_latest_where_it_was(self):
        self.assertEqual(self.run_script(tag="good").returncode, 0)
        before = self.latest()
        failed = self.run_script(tag="bad", rc=1)
        self.assertNotEqual(failed.returncode, 0)
        self.assertIn("latest is unchanged", failed.stderr)
        self.assertEqual(self.latest(), before)
        self.assertEqual(len(self.finished_sets()), 1)
        partials = list((self.look / "runs").glob(".*.partial"))
        self.assertEqual(len(partials), 1, "the failed run's files stay, for its logs")
        self.assertEqual((self.latest() / "1080p" / "hero.png").read_text(), "good")

    def test_replace_keeps_only_the_new_set(self):
        self.assertEqual(self.run_script(tag="old").returncode, 0)
        self.assertEqual(self.run_script(tag="bad", rc=1).returncode, 1)
        result = self.run_script("--replace", tag="new")
        self.assertEqual(result.returncode, 0, result.stderr)
        sets = self.finished_sets()
        self.assertEqual(len(sets), 1)
        self.assertEqual((sets[0] / "1080p" / "hero.png").read_text(), "new")
        self.assertEqual(list((self.look / "runs").glob(".*.partial")), [], "old partials go too")
        self.assertEqual(self.latest(), sets[0].resolve())

    def test_a_failed_replace_deletes_nothing(self):
        self.assertEqual(self.run_script(tag="old").returncode, 0)
        result = self.run_script("--replace", tag="new", rc=1)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual((self.latest() / "1080p" / "hero.png").read_text(), "old")

    def test_replace_leaves_a_set_without_the_marker(self):
        self.assertEqual(self.run_script(tag="old").returncode, 0)
        foreign = self.look / "runs" / "mine"
        foreign.mkdir()
        (foreign / "keep.txt").write_text("not the script's")
        result = self.run_script("--replace", tag="new")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((foreign / "keep.txt").read_text(), "not the script's")
        self.assertIn(f"left {foreign}", result.stderr)

    def test_only_reaches_the_session(self):
        result = self.run_script("--only", "duo,lock", tag="x")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("only=,duo,lock,", (self.latest() / "passed.txt").read_text())

    def test_promo_commit_pins_the_commit_the_apps_show(self):
        # CI's checkout is one commit deep, so pin HEAD by a short id: the
        # session gets the full id, which it fetches by.
        head = subprocess.run(["git", "-C", str(SCRIPT.parent), "rev-parse", "HEAD"],
                              capture_output=True, text=True, check=True).stdout.strip()
        result = self.run_script(PROMO_COMMIT=head[:10])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f"commit={head}", (self.latest() / "passed.txt").read_text())

    def test_promo_commit_uses_the_prebuilt_git_where_there_is_no_other(self):
        # As in the NixOS VM, whose user has no git of its own.
        head = subprocess.run(["git", "-C", str(SCRIPT.parent), "rev-parse", "HEAD"],
                              capture_output=True, text=True, check=True).stdout.strip()
        app = self.tmp / "git-app" / "bin"
        app.mkdir(parents=True)
        (self.path / "git").rename(app / "git")
        result = self.run_script(PROMO_COMMIT=head[:10])
        self.assertIn("PROMO_COMMIT needs git on PATH", result.stderr)
        result = self.run_script(PROMO_COMMIT=head[:10], PROMO_APPS=str(app.parent))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f"commit={head}", (self.latest() / "passed.txt").read_text())

    def test_a_look_directory_goes_in_by_copy_under_its_own_name(self):
        look = self.tmp / "elsewhere" / "my-dusk"
        (look / "apps").mkdir(parents=True)
        (look / "look.toml").write_text('schema = 1\nname = "dusk"\nbase = "afterglow"\n')
        (look / "apps" / "helix.toml").write_text("x")
        config = self.tmp / "elsewhere" / "scoot.toml"
        config.write_text("[appearance]\n")
        bar = self.tmp / "elsewhere" / "bar.toml"
        bar.write_text("")
        result = subprocess.run(
            ["bash", str(SCRIPT), "--config", str(config), "--bar", str(bar), "stills", str(look), str(self.out)],
            env={"PATH": str(self.path), "BIN": str(self.bin), "HOME": str(self.tmp), "TMPDIR": str(self.tmp)},
            capture_output=True, text=True, timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        latest = (self.out / "dusk" / "latest").resolve()
        self.assertIn("look=dusk", (latest / "passed.txt").read_text())
        self.assertEqual((latest / "overrides.txt").read_text().split(), [
            "./bar.toml", "./config.toml", "./look/dusk/apps/helix.toml", "./look/dusk/look.toml"])

    def test_a_set_that_vanishes_before_it_is_finished_is_not_reported_done(self):
        self.assertEqual(self.run_script(tag="good").returncode, 0)
        before = self.latest()
        # As if another run's --replace deleted this one's partial set.
        (self.path / "unshare").write_text('#!/bin/sh\nrm -rf "$PROMO_OUT"\nexit 0\n')
        result = self.run_script(tag="gone")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("latest is unchanged", result.stderr)
        self.assertNotIn("done:", result.stdout)
        self.assertEqual(self.latest(), before)
        self.assertTrue(self.latest().is_dir())

    def test_a_runs_symlink_is_refused_and_its_target_left_alone(self):
        elsewhere = self.tmp / "elsewhere"
        victim = elsewhere / "20260101T000000Z"
        victim.mkdir(parents=True)
        (victim / ".promo-shots").write_text("marker")
        self.look.mkdir(parents=True)
        (self.look / ".promo-shots").write_text("marker")
        (self.look / "runs").symlink_to(elsewhere)
        result = self.run_script("--replace", tag="new")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("runs is a symlink", result.stderr)
        self.assertTrue(victim.is_dir())
        self.assertEqual(sorted(p.name for p in elsewhere.iterdir()), ["20260101T000000Z"])

    def clips_run(self, color):
        """A `clips` run whose fake session records the five tour clips in
        one color; returns the run's result."""
        for tool in ("ffmpeg", "ffprobe"):
            if not (self.path / tool).exists():
                found = shutil.which(tool)
                if not found:
                    if os.environ.get("PROMO_TESTS_NEED_FFMPEG"):
                        self.fail("no ffmpeg on PATH, and PROMO_TESTS_NEED_FFMPEG is set")
                    self.skipTest("no ffmpeg")
                (self.path / tool).symlink_to(found)
        clips = self.tmp / f"recorded-{color}"
        clips.mkdir()
        for name in TOUR:
            subprocess.run(
                ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i",
                 f"color=c={color}:s=320x180:r=60:d=1", "-c:v", "libx264", "-pix_fmt", "yuv420p",
                 str(clips / f"{name}.mp4")],
                check=True, timeout=120, stdin=subprocess.DEVNULL,
            )
        env = {"PATH": str(self.path), "BIN": str(self.bin), "HOME": str(self.tmp),
               "TMPDIR": str(self.tmp), "FAKE_TAG": color, "FAKE_CLIPS": str(clips)}
        return subprocess.run(["bash", str(SCRIPT), "clips", "afterglow", str(self.out)],
                              env=env, capture_output=True, text=True, timeout=300)

    def tour_color(self):
        """The mean red, green and blue of the latest tour's middle frame."""
        tour = self.latest() / "clips" / "tour.mp4"
        raw = subprocess.run(
            ["ffmpeg", "-loglevel", "error", "-ss", "2.5", "-i", str(tour), "-frames:v", "1",
             "-s", "4x4", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
            check=True, capture_output=True, timeout=60, stdin=subprocess.DEVNULL,
        ).stdout
        return tuple(sum(raw[i::3]) // (len(raw) // 3) for i in range(3))

    def test_a_first_clips_run_stitches_its_own_clips(self):
        result = self.clips_run("red")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn("goes on without it", result.stderr)
        r, g, b = self.tour_color()
        self.assertGreater(r, 150, (r, g, b))
        self.assertLess(b, 80, (r, g, b))

    def test_a_clips_run_prefers_its_own_clips_to_an_older_sets(self):
        self.assertEqual(self.clips_run("blue").returncode, 0)
        result = self.clips_run("red")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(self.finished_sets()), 2)
        r, g, b = self.tour_color()
        self.assertGreater(r, 150, (r, g, b))
        self.assertLess(b, 80, (r, g, b))

    def test_an_unknown_promo_commit_is_refused_before_anything_runs(self):
        result = self.run_script(PROMO_COMMIT="no-such-ref")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("PROMO_COMMIT 'no-such-ref' is not a commit", result.stderr)
        self.assertFalse(self.look.exists())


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

    def test_the_sessions_home_is_no_leak_of_a_home_it_ends_with(self):
        # A caller called scoot: /home/scoot is inside /tmp/scoot/home/scoot.
        name = f"scoot-{os.getpid()}"
        for shown, leaks in ((f"/tmp/scoot/home/{name}", False), (f"/home/{name}/x", True),
                             (f"/tmp/scoot/home/{name} /home/{name}", True)):
            with self.subTest(shown=shown):
                holder = subprocess.Popen(["sh", "-c", "read -r _", shown], stdin=subprocess.PIPE)
                try:
                    result = self.check(SCRIPT, home=f"/home/{name}")
                    self.assertEqual(result.returncode, int(leaks), result.stderr)
                finally:
                    holder.communicate()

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

    def make_set(self, look, stamp, names, partial=False):
        clips = look / "runs" / (f".{stamp}.partial" if partial else stamp) / "clips"
        clips.mkdir(parents=True)
        (clips.parent / ".promo-shots").write_text("marker")
        for name in names:
            (clips / f"{name}.mp4").write_text(stamp)
        return clips

    def test_a_look_dir_gives_the_newest_copy_of_each_clip(self):
        look = self.tmp / "afterglow"
        (look / "runs").mkdir(parents=True)
        (look / ".promo-shots").write_text("marker")
        old = self.make_set(look, "20260101T000000Z", TOUR)
        new = self.make_set(look, "20260102T000000Z", ["notification"])
        self.make_set(look, "20260103T000000Z", TOUR, partial=True)  # unfinished: ignored
        env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(self.tmp)}
        result = subprocess.run(["bash", str(SCRIPT), "--stitch-plan", str(look)],
                                env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(result.returncode, 0, result.stderr)
        want = [str((new if n == "notification" else old) / f"{n}.mp4") for n in TOUR]
        self.assertEqual(result.stdout.split(), want)

    def need_ffmpeg(self):
        # CI sets PROMO_TESTS_NEED_FFMPEG, so a runner without it fails
        # rather than skipping the only real stitch.
        if shutil.which("ffmpeg") and shutil.which("ffprobe"):
            return
        if os.environ.get("PROMO_TESTS_NEED_FFMPEG"):
            self.fail("no ffmpeg on PATH, and PROMO_TESTS_NEED_FFMPEG is set")
        self.skipTest("no ffmpeg")

    def test_a_failed_runs_clips_never_reach_the_tour(self):
        look = self.tmp / "afterglow"
        (look / "runs").mkdir(parents=True)
        (look / ".promo-shots").write_text("marker")
        done = self.make_set(look, "20260101T000000Z", ["opening"])
        self.make_set(look, "20260102T000000Z", ["lock"], partial=True)
        for lang in ("C", "C.UTF-8", "en_US.UTF-8"):
            env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(self.tmp), "LC_ALL": lang}
            result = subprocess.run(["bash", str(SCRIPT), "--stitch-plan", str(look)],
                                    env=env, capture_output=True, text=True, timeout=60)
            self.assertEqual(result.stdout.split(), [str(done / "opening.mp4")], lang)
            self.assertIn("no lock clip", result.stderr)

    def test_a_tour_from_sets_made_differently_says_so(self):
        self.need_ffmpeg()
        look = self.tmp / "afterglow"
        (look / "runs").mkdir(parents=True)
        (look / ".promo-shots").write_text("marker")
        for stamp, sha, names in (("20260101T000000Z", "aa", TOUR[:2]), ("20260102T000000Z", "bb", TOUR[2:])):
            self.clips = self.make_set(look, stamp, [])
            (self.clips.parent / "run.json").write_text(
                f'{{\n  "look": "afterglow",\n  "look_sha256": "{sha}",\n  "config_sha256": null,\n'
                f'  "bar_sha256": null,\n  "commit": "x"\n}}\n')
            for name in names:
                self.make_clip(name, 1, "gray")
        env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(self.tmp)}
        result = subprocess.run(["bash", str(SCRIPT), "--stitch", str(look)],
                                env=env, capture_output=True, text=True, timeout=300)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("mixes sets made with different looks or overrides", result.stderr)

    def make_clip(self, name, seconds, color, audio=False):
        # A clip with a sound track proves the stitch drops it.
        sound = ["-f", "lavfi", "-i", f"sine=frequency=440:duration={seconds}"] if audio else []
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i",
             f"color=c={color}:s=320x180:r=60:d={seconds}", *sound,
             "-c:v", "libx264", "-pix_fmt", "yuv420p", *(["-c:a", "aac"] if audio else []),
             str(self.clips / f"{name}.mp4")],
            check=True, timeout=120, stdin=subprocess.DEVNULL,
        )

    def streams(self, path):
        return subprocess.run(
            ["ffprobe", "-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0", str(path)],
            check=True, capture_output=True, text=True,
        ).stdout.split()

    def duration(self, path):
        out = subprocess.run(
            ["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(path)],
            check=True, capture_output=True, text=True,
        )
        return float(out.stdout)

    def test_stitching_a_look_dir_makes_a_new_set_and_moves_latest(self):
        self.need_ffmpeg()
        look = self.tmp / "afterglow"
        (look / "runs").mkdir(parents=True)
        (look / ".promo-shots").write_text("marker")
        self.clips = self.make_set(look, "20260101T000000Z", [])
        for name in TOUR:
            self.make_clip(name, 1, "gray")
        env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(self.tmp)}
        result = subprocess.run(["bash", str(SCRIPT), "--stitch", str(look)],
                                env=env, capture_output=True, text=True, timeout=300)
        self.assertEqual(result.returncode, 0, result.stderr)
        latest = (look / "latest").resolve()
        self.assertNotEqual(latest.name, "20260101T000000Z")
        self.assertTrue((latest / "clips" / "tour.mp4").is_file())
        self.assertFalse((self.clips / "tour.mp4").exists(), "the old set is not written into")

    def test_the_stitch_joins_every_clip_end_to_end_silently(self):
        self.need_ffmpeg()
        for name, color in zip(TOUR, ("black", "red", "green", "blue", "white")):
            self.make_clip(name, 1, color, audio=(name == "notification"))
        self.assertEqual(self.streams(self.clips / "notification.mp4"), ["video", "audio"])
        result = self.run_hook("--stitch")
        self.assertEqual(result.returncode, 0, result.stderr)
        for ext in ("mp4", "webm"):
            tour = self.clips / f"tour.{ext}"
            self.assertAlmostEqual(self.duration(tour), len(TOUR), delta=0.2)
            self.assertEqual(self.streams(tour), ["video"], f"{ext}: silent, one video stream")

    def test_a_failed_stitch_of_a_look_dir_leaves_latest_and_can_be_rerun(self):
        self.need_ffmpeg()
        look = self.tmp / "afterglow"
        (look / "runs").mkdir(parents=True)
        (look / ".promo-shots").write_text("marker")
        self.clips = self.make_set(look, "20260101T000000Z", [])
        (look / "latest").symlink_to("runs/20260101T000000Z")
        for name in TOUR:
            self.make_clip(name, 1, "gray")
        (self.clips / "columns.mp4").write_text("not a video")
        env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(self.tmp)}
        run = lambda: subprocess.run(["bash", str(SCRIPT), "--stitch", str(look)],
                                     env=env, capture_output=True, text=True, timeout=300)
        failed = run()
        self.assertNotEqual(failed.returncode, 0)
        self.assertEqual(os.readlink(look / "latest"), "runs/20260101T000000Z")
        self.make_clip("columns", 1, "gray")
        again = run()
        self.assertEqual(again.returncode, 0, again.stderr)
        self.assertTrue(((look / "latest").resolve() / "clips" / "tour.mp4").is_file())


if __name__ == "__main__":
    unittest.main()
