#!/usr/bin/env python3
"""Tests for scripts/check-fuzz-locks, on throwaway cargo workspaces.

The workspaces use path dependencies, so cargo resolves them with no
network, except the one registry case, which needs the crates.io index and
skips without it. The cold-cache cases put a fake `cargo` first on PATH.
"""
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check-fuzz-locks")
HINT = "fix: scripts/check-fuzz-locks --fix"


def crate(path, name, deps=""):
    path.mkdir(parents=True, exist_ok=True)
    (path / "Cargo.toml").write_text(
        f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n\n'
        f"[dependencies]\n{deps}"
    )
    (path / "src").mkdir(exist_ok=True)
    (path / "src" / "lib.rs").write_text("")


class Repo:
    """crates/lib and crates/extra, and crates/lib/fuzz, its own workspace
    with a path dependency on lib, as scootnotify's fuzz crate has."""

    def __init__(self, tmp):
        self.root = Path(tmp)
        crate(self.root / "crates" / "extra", "extra")
        crate(self.root / "crates" / "lib", "lib")
        self.fuzz = self.root / "crates" / "lib" / "fuzz"
        self.fuzz_crate("")
        subprocess.run(
            ["cargo", "generate-lockfile", "--offline", "--manifest-path", str(self.fuzz / "Cargo.toml")],
            check=True, capture_output=True,
        )

    def fuzz_crate(self, deps):
        crate(self.fuzz, "lib-fuzz", 'lib = { path = ".." }\n' + deps)
        with open(self.fuzz / "Cargo.toml", "a") as f:
            f.write('\n[workspace]\nmembers = ["."]\n')

    def lock(self):
        return (self.fuzz / "Cargo.lock").read_bytes()

    def run(self, *args, env=None):
        return subprocess.run(
            [str(SCRIPT), "--root", str(self.root), *args],
            capture_output=True, text=True, stdin=subprocess.DEVNULL, env=env,
        )


class CheckFuzzLocks(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def assert_stale(self, result):
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("crates/lib/fuzz/Cargo.lock", result.stdout)
        self.assertEqual(result.stdout.strip().splitlines()[-1], HINT)

    def test_current_lockfiles_pass_and_are_counted(self):
        result = self.repo.run()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("1 fuzz lockfile", result.stdout)
        self.assertNotIn(HINT, result.stdout)

    def test_a_dependency_added_to_a_path_crate_is_stale_with_the_fix_hint(self):
        crate(self.repo.root / "crates" / "lib", "lib", 'extra = { path = "../extra" }\n')
        self.assert_stale(self.repo.run())

    def test_a_removed_dependency_gets_the_verdict_cargo_fetch_locked_gives(self):
        # The check predicts the fuzz step's `cargo fetch --locked`. cargo
        # refuses a lock that still holds a dropped registry crate, but
        # accepts one that still holds a dropped path crate; either way the
        # two must agree.
        crate(self.repo.root / "crates" / "lib", "lib", 'extra = { path = "../extra" }\n')
        self.repo.run("--fix")
        crate(self.repo.root / "crates" / "lib", "lib")
        fetch = subprocess.run(
            ["cargo", "fetch", "--locked", "--offline",
             "--manifest-path", str(self.repo.fuzz / "Cargo.toml")],
            capture_output=True, stdin=subprocess.DEVNULL,
        )
        result = self.repo.run()
        self.assertEqual(result.returncode == 0, fetch.returncode == 0, result.stdout)
        if result.returncode:
            self.assert_stale(result)

    def test_a_dependency_added_to_the_fuzz_crate_itself_is_stale(self):
        self.repo.fuzz_crate('extra = { path = "../../extra" }\n')
        self.assert_stale(self.repo.run())

    def test_fix_rewrites_a_stale_lockfile_and_the_check_then_passes(self):
        crate(self.repo.root / "crates" / "lib", "lib", 'extra = { path = "../extra" }\n')
        before = self.repo.lock()
        fixed = self.repo.run("--fix")
        self.assertEqual(fixed.returncode, 0, fixed.stdout + fixed.stderr)
        self.assertIn("crates/lib/fuzz/Cargo.lock", fixed.stdout)
        self.assertNotEqual(self.repo.lock(), before)
        self.assertIn(b'name = "extra"', self.repo.lock())
        self.assertEqual(self.repo.run().returncode, 0)

    def test_fix_leaves_a_current_lockfile_byte_identical(self):
        before = self.repo.lock()
        before_mtime = (self.repo.fuzz / "Cargo.lock").stat().st_mtime_ns
        fixed = self.repo.run("--fix")
        self.assertEqual(fixed.returncode, 0, fixed.stdout + fixed.stderr)
        self.assertEqual(self.repo.lock(), before)
        self.assertEqual((self.repo.fuzz / "Cargo.lock").stat().st_mtime_ns, before_mtime)

    def test_another_cargo_failure_exits_2_with_its_error_and_no_fix_hint(self):
        (self.repo.root / "crates" / "lib" / "Cargo.toml").write_text("[package\n")
        result = self.repo.run()
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("crates/lib/fuzz", result.stdout + result.stderr)
        self.assertIn("error", (result.stdout + result.stderr).lower())
        self.assertNotIn(HINT, result.stdout + result.stderr)

    def test_fix_upgrades_no_registry_dependency_while_it_re_resolves(self):
        # `cargo update` without `--workspace` would upgrade every registry
        # crate in the lock; the fix must only add and drop.
        self.repo.fuzz_crate('itoa = "1"\n')
        manifest = str(self.repo.fuzz / "Cargo.toml")
        lock = subprocess.run(["cargo", "generate-lockfile", "--manifest-path", manifest],
                              capture_output=True, text=True, stdin=subprocess.DEVNULL)
        if lock.returncode != 0:
            self.skipTest(f"needs the crates.io index: {lock.stderr.strip()}")
        subprocess.run(
            ["cargo", "update", "--manifest-path", manifest, "-p", "itoa", "--precise", "1.0.0"],
            check=True, capture_output=True, stdin=subprocess.DEVNULL,
        )
        crate(self.repo.root / "crates" / "lib", "lib", 'extra = { path = "../extra" }\n')
        fixed = self.repo.run("--fix")
        self.assertEqual(fixed.returncode, 0, fixed.stdout + fixed.stderr)
        lock = self.repo.lock().decode()
        self.assertIn('name = "extra"', lock)
        self.assertIn('name = "itoa"\nversion = "1.0.0"\n', lock)

    def test_no_cargo_on_path_exits_2_with_a_message_and_no_traceback(self):
        with tempfile.TemporaryDirectory() as bare:
            os.symlink(sys.executable, Path(bare) / "python3")
            env = dict(os.environ, PATH=bare)
            result = self.repo.run(env=env)
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("cargo not found on PATH", result.stderr)
        self.assertNotIn("Traceback", result.stderr)
        self.assertNotIn(HINT, result.stdout)

    def test_no_fuzz_crates_pass(self):
        with tempfile.TemporaryDirectory() as empty:
            (Path(empty) / "crates").mkdir()
            result = subprocess.run(
                [str(SCRIPT), "--root", empty], capture_output=True, text=True,
                stdin=subprocess.DEVNULL,
            )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


# What cargo prints offline when the registry cache is cold, and what it
# prints for a lockfile that `--locked` forbids it to rewrite.
COLD = "error: no matching package named `serde` found\\nlocation searched: crates.io index"
STALE = ("error: cannot update the lock file {lock} because --locked was passed "
         "to prevent this")


class ColdRegistryCache(unittest.TestCase):
    """Offline cannot answer, so the check asks online and takes its word."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(self.tmp.name)
        self.bin = Path(self.tmp.name) / "bin"
        self.bin.mkdir()
        self.calls = Path(self.tmp.name) / "calls"

    def tearDown(self):
        self.tmp.cleanup()

    def fake_cargo(self, online):
        cargo = self.bin / "cargo"
        cargo.write_text(
            "#!/bin/sh\n"
            f'echo "$*" >>"{self.calls}"\n'
            'case " $* " in *" --offline "*)\n'
            f'  printf "{COLD}\\n" >&2; exit 101 ;;\nesac\n'
            + online
        )
        cargo.chmod(cargo.stat().st_mode | stat.S_IXUSR)
        env = dict(os.environ)
        env["PATH"] = f"{self.bin}{os.pathsep}{env['PATH']}"
        return env

    def test_a_cold_cache_retries_online_and_passes_a_current_lock(self):
        env = self.fake_cargo("echo '{}'; exit 0\n")
        result = self.repo.run(env=env)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        calls = self.calls.read_text().splitlines()
        self.assertEqual(len(calls), 2, calls)
        self.assertIn("--offline", calls[0])
        self.assertNotIn("--offline", calls[1])

    def test_fix_re_checks_and_reports_a_lock_the_update_left_stale(self):
        # The update succeeds but leaves the lock stale: only the re-check
        # after it can tell, so the lock must still be reported stale.
        lock = self.repo.fuzz / "Cargo.lock"
        env = self.fake_cargo(
            'case "$1" in update) exit 0 ;; esac\n'
            f'printf "{STALE.format(lock=lock)}\\n" >&2; exit 101\n')
        result = self.repo.run("--fix", env=env)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertNotIn("re-resolved", result.stdout)
        self.assertEqual(result.stdout.strip().splitlines()[-1], HINT)
        calls = self.calls.read_text().splitlines()
        update = next(i for i, c in enumerate(calls) if c.startswith("update"))
        self.assertIn("--workspace", calls[update])
        self.assertTrue(any(c.startswith("metadata") for c in calls[update + 1:]), calls)

    def test_a_cold_cache_retries_online_and_reports_a_stale_lock(self):
        lock = self.repo.fuzz / "Cargo.lock"
        env = self.fake_cargo(f'printf "{STALE.format(lock=lock)}\\n" >&2; exit 101\n')
        result = self.repo.run(env=env)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertEqual(result.stdout.strip().splitlines()[-1], HINT)


if __name__ == "__main__":
    unittest.main()
