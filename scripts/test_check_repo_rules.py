#!/usr/bin/env python3
"""Tests for scripts/check-repo-rules: each rule passes a clean tree and fails a real break."""
import hashlib
import importlib.machinery
import json
import os
import platform
import shutil
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check-repo-rules")
BRITISH = (
    importlib.machinery.SourceFileLoader("check_repo_rules", str(SCRIPT))
    .load_module()
    .BRITISH_SPELLING_OF_COLOR
)
REV = "78cc855faf4382e44b781c23bf9f456b924ef0e2"
OTHER = "0" * 40
# A made-up first name: never a real person's.
MADE_UP = "zor" + "bak"

CI = """name: CI
jobs:
  changes:
    runs-on: ubuntu-latest
  linux:
    needs: changes
  ci-ok:
    if: always()
    needs:
      - changes
      - linux
    runs-on: ubuntu-latest
"""


SITE_LOCK = "lockfileVersion: '9.0'\npackages:\n  astro@7.4.14: {}\n"
LAB_LOCK = "lockfileVersion: '9.0'\npackages:\n  vite@8.0.0: {}\n"
OLD_HASH = "sha256-k/ju9Gf6S2I2jWzuRUi5hbRpXQe+6hOab1mz/mGskgs="
NEW_HASH = "sha256-iV3rC7sRag7tZWJKGCUH5NDAleVH2ww/46uyoEaHA44="
# The pnpmDeps pins and the lockfiles they vendor.
PINS = (("nix/docs-site.nix", "site/pnpm-lock.yaml"), ("nix/design-lab.nix", "lab/pnpm-lock.yaml"))


def sha256(text):
    return hashlib.sha256(text.encode()).hexdigest()


def pin_file(record, pin_hash=OLD_HASH):
    record_line = f"    # pnpm-lock sha256: {record}\n" if record is not None else ""
    return (
        "{ fetchPnpmDeps }:\n"
        "{\n"
        "  pnpmDeps = fetchPnpmDeps {\n"
        "    fetcherVersion = 4;\n"
        f"{record_line}"
        f'    hash = "{pin_hash}";\n'
        "  };\n"
        "}\n"
    )


def lock(rev):
    return json.dumps({"nodes": {"nixpkgs": {"locked": {"rev": rev}}}})


class Repo:
    def __init__(self, tmp):
        self.root = Path(tmp)
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        self.write("devenv.yaml", f"inputs:\n  nixpkgs:\n    url: git+https://github.com/NixOS/nixpkgs?rev={REV}&shallow=1\n")
        self.write("flake.nix", f'{{ inputs.nixpkgs.url = "github:NixOS/nixpkgs/{REV}"; }}\n')
        self.write("flake.lock", lock(REV))
        self.write("vm/flake.lock", lock(REV))
        self.write("devenv.nix", "{ ... }: {\n  # claude.code.enable = true would overwrite settings\n}\n")
        self.write(".github/workflows/ci.yml", CI)
        self.write("crates/scoot/src/lib.rs", "/// Paint the color.\nfn paint_color() {}\n")
        self.write("site/pnpm-lock.yaml", SITE_LOCK)
        self.write("lab/pnpm-lock.yaml", LAB_LOCK)
        self.write("nix/docs-site.nix", pin_file(sha256(SITE_LOCK)))
        self.write("nix/design-lab.nix", pin_file(sha256(LAB_LOCK)))

    def write(self, path, text):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
        subprocess.run(["git", "add", path], cwd=self.root, check=True)

    def read(self, path):
        return (self.root / path).read_text()

    def check(self):
        return subprocess.run(
            [str(SCRIPT), str(self.root)], capture_output=True, text=True
        )

    def re_pin(self, got):
        """Run the repo's scripts/update-pnpm-deps-hash here, with a fake
        `nix` whose build of a blanked pin prints `got: <got>` (or nothing,
        when got is None) and fails, as a real hash mismatch does."""
        script = self.root / "scripts/update-pnpm-deps-hash"
        script.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(SCRIPT.with_name("update-pnpm-deps-hash"), script)
        bin_dir = self.root / ".fake-bin"
        bin_dir.mkdir(exist_ok=True)
        nix = bin_dir / "nix"
        said = f"  specified: sha256-AAAA=\n     got:    {got}" if got else "error: cannot fetch"
        nix.write_text(f"#!/bin/sh\nprintf '%s\\n' 'error: hash mismatch' '{said}' >&2\nexit 1\n")
        nix.chmod(nix.stat().st_mode | stat.S_IXUSR)
        env = dict(os.environ, PATH=f"{bin_dir}:{os.environ['PATH']}")
        return subprocess.run([str(script)], capture_output=True, text=True, env=env)


class RepoRules(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def assert_fails(self, needle):
        result = self.repo.check()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn(needle, result.stdout)

    def test_a_clean_tree_passes(self):
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_british_spelling_in_code_fails(self):
        self.repo.write("crates/scoot/src/paint.rs", f"// the background {BRITISH}\n")
        self.assert_fails("crates/scoot/src/paint.rs:1")

    def test_british_spelling_in_a_test_fails_too(self):
        self.repo.write("crates/scoot/src/paint/tests.rs", f'parse("{BRITISH} = 1");\n')
        self.assert_fails("crates/scoot/src/paint/tests.rs:1")

    def test_british_spelling_in_a_lockfile_is_allowed(self):
        locked = f"  '@img/{BRITISH}@1.1.0': {{}}\n"
        self.repo.write("site/pnpm-lock.yaml", locked)
        self.repo.write("nix/docs-site.nix", pin_file(sha256(locked)))
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_a_file_named_after_a_pr_fails(self):
        self.repo.write("crates/scootbg/fuzz/regressions/whole/pr317-row-fit", "x")
        self.assert_fails("pr317-row-fit")

    def test_a_bench_run_named_after_a_pr_fails(self):
        self.repo.write("dev/benches/scootbar/m4-asahi-clock-pr367/table.md", "| row |\n")
        self.assert_fails("m4-asahi-clock-pr367")

    def test_a_bench_run_named_for_what_it_measured_passes(self):
        self.repo.write("dev/benches/scootbar/m4-asahi-clock-agent-interface/table.md", "| row |\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_a_function_named_after_an_issue_fails(self):
        self.repo.write("crates/scoot/src/a.rs", "#[test]\nfn yac_885_timeline_leak() {}\n")
        self.assert_fails("yac_885_timeline_leak")

    def test_a_number_that_is_not_an_issue_is_allowed(self):
        self.repo.write("crates/scoot/src/a.rs", "fn a_hard_limit_of_1024_changes_nothing() {}\nfn approve_2() {}\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_a_drifted_nixpkgs_pin_fails(self):
        self.repo.write("vm/flake.lock", lock(OTHER))
        self.assert_fails("nixpkgs is pinned to different revisions")

    def test_devenv_claude_code_on_fails(self):
        self.repo.write("devenv.nix", "{ ... }: {\n  claude.code.enable = true;\n}\n")
        self.assert_fails("devenv.nix:2")

    def test_a_smoke_test_pipe_into_grep_q_fails(self):
        self.repo.write("scripts/smoke-test.sh", "set -euo pipefail\nif ! tr '\\0' '\\n' <\"$f\" | grep -q '^XDG_SESSION_TYPE=.\\+$'; then exit 1; fi\n")
        self.assert_fails("scripts/smoke-test.sh:2")

    def test_a_smoke_test_pipe_into_any_early_exit_grep_fails(self):
        for grep in ("grep -qxF -- x", "grep -ai -m1 x", "grep --quiet x", "grep -E --max-count=1 x", "grep -c x | grep -q 1"):
            with self.subTest(grep=grep):
                self.repo.write("scripts/smoke-test.sh", f"scoot msg looks | {grep}\n")
                self.assert_fails("scripts/smoke-test.sh:1")

    def test_a_smoke_test_that_searches_captured_output_passes(self):
        self.repo.write("scripts/smoke-test.sh", (
            "# Not `producer | grep -q`: under pipefail that can read as no match.\n"
            "looks=$(scoot msg looks) && text_has \"$looks\" linen\n"
            "grep -q linen \"$log\"\n"
            "scoot msg looks | grep -ai linen | head -5\n"
        ))
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_a_job_missing_from_ci_ok_fails(self):
        self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", "  lint:\n    needs: changes\n  ci-ok:"))
        self.assert_fails("add `lint` to ci-ok's needs")


    def test_notice_crediting_a_docs_site_image_under_the_unsplash_license_fails(self):
        self.repo.write("NOTICE", "Intro.\n\nThe lock screen (site/src/assets/lock.png) shows a photo\nunder the Unsplash License (https://unsplash.com/license).\n")
        self.assert_fails("NOTICE: site/src/assets/lock.png")

    def test_notice_crediting_a_lab_image_under_the_unsplash_license_fails(self):
        self.repo.write("NOTICE", "lab/src/scene/clients/covers/record-x.webp: a photo\nfree to use under the Unsplash License.\n")
        self.assert_fails("NOTICE: lab/src/scene/clients/covers/record-x.webp")

    def test_notice_crediting_a_cc0_photo_from_unsplash_passes(self):
        self.repo.write("NOTICE", "- looks/linen/wallpaper*.webp and site/src/assets/linen-preview.webp:\n  published on Unsplash in 2016 under CC0 1.0.\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_notice_crediting_an_add_on_under_the_unsplash_license_passes(self):
        self.repo.write("NOTICE", "addons/looks/evergreen/wallpaper.webp is under the Unsplash License.\n\nsite/src/assets/x.png is MIT.\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_notice_crediting_site_screenshots_of_an_add_on_look_under_the_unsplash_license_passes(self):
        self.repo.write("addons/looks/evergreen/look.toml", 'name = "evergreen"\n')
        self.repo.write("NOTICE", "Two screenshots show the evergreen add-on look (addons/looks/evergreen/):\nsite/public/looks/evergreen-480.webp and\nsite/src/assets/evergreen-preview.webp, under the Unsplash License.\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_notice_screenshot_named_after_an_add_on_that_does_not_exist_fails(self):
        self.repo.write("NOTICE", "site/src/assets/evergreen-preview.webp shows a photo (addons/looks/evergreen/)\nunder the Unsplash License.\n")
        self.assert_fails("NOTICE: site/src/assets/evergreen-preview.webp")

    def test_notice_paragraph_mixing_an_add_on_and_another_site_file_fails_for_the_other_file(self):
        self.repo.write("addons/looks/evergreen/look.toml", 'name = "evergreen"\n')
        self.repo.write("NOTICE", "The evergreen add-on (addons/looks/evergreen/) and the lock screen\n(site/src/assets/idle-lock-screen.png, music-desk) show photos under the Unsplash License.\n")
        self.assert_fails("NOTICE: site/src/assets/idle-lock-screen.png")

    def test_notice_lab_file_beside_an_add_on_mention_fails(self):
        self.repo.write("addons/looks/evergreen/look.toml", 'name = "evergreen"\n')
        self.repo.write("NOTICE", "Like addons/looks/evergreen/, lab/src/scene/clients/covers/record-x.webp\nis under the Unsplash License.\n")
        self.assert_fails("NOTICE: lab/src/scene/clients/covers/record-x.webp")

    def test_notice_lab_file_named_after_an_add_on_still_fails(self):
        self.repo.write("addons/looks/evergreen/look.toml", 'name = "evergreen"\n')
        self.repo.write("NOTICE", "lab/src/evergreen-wallpaper.webp is under the Unsplash License.\n")
        self.assert_fails("NOTICE: lab/src/evergreen-wallpaper.webp")

    def test_notice_negative_add_on_mention_does_not_exempt_a_site_file(self):
        self.repo.write("addons/looks/evergreen/look.toml", 'name = "evergreen"\n')
        self.repo.write("NOTICE", "site/src/assets/moon.png shows moonrise under the Unsplash License; it is not in addons/looks/.\n")
        self.assert_fails("NOTICE: site/src/assets/moon.png")

    def test_notice_unsplash_licence_spelled_with_a_c_fails(self):
        self.repo.write("NOTICE", "site/src/assets/lock.png shows a photo under the Unsplash Licence.\n")
        self.assert_fails("NOTICE: site/src/assets/lock.png")

    def test_notice_unsplash_license_hyphenated_fails(self):
        self.repo.write("NOTICE", "site/src/assets/lock.png shows an Unsplash-License photo.\n")
        self.assert_fails("NOTICE: site/src/assets/lock.png")

    def test_notice_unsplash_license_named_only_by_its_url_fails(self):
        self.repo.write("NOTICE", "site/src/assets/lock.png shows a photo (https://unsplash.com/license).\n")
        self.assert_fails("NOTICE: site/src/assets/lock.png")

    def test_notice_site_path_written_with_a_leading_dot_slash_fails(self):
        self.repo.write("NOTICE", "./site/src/assets/lock.png shows a photo under the Unsplash License.\n")
        self.assert_fails("NOTICE: site/src/assets/lock.png")

    # The made-up name is split so this file holds no home path itself.
    def test_a_home_path_with_a_real_looking_name_fails(self):
        self.repo.write("dev/benches/run/meta.json", '{"path": "/home/' + MADE_UP + '/code/scoot"}\n')
        self.assert_fails("dev/benches/run/meta.json:1: a home directory")

    def test_a_macos_home_path_with_a_real_looking_name_fails(self):
        self.repo.write("dev/notes.md", "built in /Users/" + MADE_UP.capitalize() + "/src\n")
        self.assert_fails("dev/notes.md:1: a home directory")

    def test_a_bare_home_directory_with_a_real_looking_name_fails(self):
        self.repo.write("dev/run.log", "warning: $HOME ('/home/" + MADE_UP + "') is not owned by you\n")
        self.assert_fails("dev/run.log:1: a home directory")

    def test_a_file_url_with_a_real_looking_name_fails(self):
        self.repo.write("crates/scootbg/src/tests.rs", 'image = "file:///home/' + MADE_UP + '/a.png"\n')
        self.assert_fails("crates/scootbg/src/tests.rs:1: a home directory")

    def test_a_var_home_path_with_a_real_looking_name_fails(self):
        self.repo.write("dev/notes.md", "built in /var/home/" + MADE_UP + "/src\n")
        self.assert_fails("dev/notes.md:1: a home directory")

    def test_the_failure_does_not_repeat_the_name(self):
        self.repo.write("dev/run.log", "/home/" + MADE_UP + "/x\n")
        result = self.repo.check()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertNotIn(MADE_UP, result.stdout.lower())

    def test_generic_home_paths_pass(self):
        lines = [f"/home/{name}/.config/scoot" for name in ("user", "dev", "runner", "you", "me", "u", "alice", "testuser", "scoot-test")]
        lines += ["file:///home/me/a.png", "/var/home/user/x", "~/home/" + MADE_UP + "/x", "/Users/user/Library", "/home/user", "/home/.local/share", "/home/$USER/x", "/home/<name>/x", "in /home/user."]
        self.repo.write("crates/scoot/src/paths.rs", "\n".join(lines) + "\n")
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_a_home_directory_under_a_variable_passes(self):
        self.repo.write("scripts/run.sh", "HOME=$RT/home/" + MADE_UP + "\ncp x ${DIR}/home/" + MADE_UP + "/y\n")
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_a_home_path_in_an_allowlisted_file_passes(self):
        self.repo.write("vm/authorized_keys", "ssh-ed25519 AAAA /home/" + MADE_UP + "/.ssh\n")
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)


class PnpmPins(unittest.TestCase):
    """The pnpmDeps hash pins must record the sha256 of the lockfile they
    were computed from; a stale record fails before any Nix build."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def assert_passes(self):
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    def assert_fails_with(self, *needles):
        result = self.repo.check()
        self.assertEqual(result.returncode, 1, result.stdout)
        for needle in needles:
            self.assertIn(needle, result.stdout)

    def test_pins_whose_records_match_their_lockfiles_pass(self):
        self.assert_passes()

    def test_a_site_lockfile_changed_without_a_re_pin_fails_naming_the_script(self):
        self.repo.write("site/pnpm-lock.yaml", SITE_LOCK + "  astro@7.4.15: {}\n")
        self.assert_fails_with("nix/docs-site.nix", "site/pnpm-lock.yaml", "scripts/update-pnpm-deps-hash")

    def test_a_lab_lockfile_changed_without_a_re_pin_fails_naming_the_script(self):
        self.repo.write("lab/pnpm-lock.yaml", LAB_LOCK + "  vite@8.0.1: {}\n")
        self.assert_fails_with("nix/design-lab.nix", "lab/pnpm-lock.yaml", "scripts/update-pnpm-deps-hash")
        self.assertNotIn("nix/docs-site.nix", self.repo.check().stdout)

    def test_a_pin_with_no_lockfile_record_fails(self):
        self.repo.write("nix/docs-site.nix", pin_file(None))
        self.assert_fails_with("nix/docs-site.nix", "scripts/update-pnpm-deps-hash")

    def test_a_record_that_is_not_directly_above_the_pin_fails(self):
        moved = pin_file(None).replace("{ fetchPnpmDeps }:\n", f"# pnpm-lock sha256: {sha256(SITE_LOCK)}\n{{ fetchPnpmDeps }}:\n")
        self.repo.write("nix/docs-site.nix", moved)
        self.assert_fails_with("nix/docs-site.nix", "scripts/update-pnpm-deps-hash")

    def test_a_pin_file_with_no_hash_line_fails(self):
        self.repo.write("nix/design-lab.nix", "{ }: { }\n")
        self.assert_fails_with("nix/design-lab.nix")

    def test_a_pin_file_with_two_hash_lines_fails(self):
        text = pin_file(sha256(LAB_LOCK))
        self.repo.write("nix/design-lab.nix", text.replace("  };\n", f'    hash = "{NEW_HASH}";\n  }};\n'))
        self.assert_fails_with("nix/design-lab.nix")

    def test_a_missing_lockfile_fails(self):
        (self.repo.root / "lab/pnpm-lock.yaml").unlink()
        self.assert_fails_with("lab/pnpm-lock.yaml")


@unittest.skipUnless(platform.system() == "Linux", "update-pnpm-deps-hash runs only on Linux")
class RePin(unittest.TestCase):
    """scripts/update-pnpm-deps-hash writes the lockfile record beside each pin."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def pins(self):
        return {pin: self.repo.read(pin) for pin, _ in PINS}

    def test_re_pinning_after_both_lockfiles_change_records_them_and_the_rules_pass(self):
        site, lab = SITE_LOCK + "  astro@7.4.15: {}\n", LAB_LOCK + "  vite@8.0.1: {}\n"
        self.repo.write("site/pnpm-lock.yaml", site)
        self.repo.write("lab/pnpm-lock.yaml", lab)
        result = self.repo.re_pin(NEW_HASH)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.repo.read("nix/docs-site.nix"), pin_file(sha256(site), NEW_HASH))
        self.assertEqual(self.repo.read("nix/design-lab.nix"), pin_file(sha256(lab), NEW_HASH))
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_re_pinning_a_pin_with_no_record_adds_exactly_one(self):
        self.repo.write("nix/docs-site.nix", pin_file(None))
        result = self.repo.re_pin(OLD_HASH)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.repo.read("nix/docs-site.nix"), pin_file(sha256(SITE_LOCK)))

    def test_re_pinning_up_to_date_pins_changes_no_byte(self):
        before = self.pins()
        result = self.repo.re_pin(OLD_HASH)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.pins(), before)

    def test_a_failed_build_leaves_the_pin_and_its_record_as_they_were(self):
        self.repo.write("site/pnpm-lock.yaml", SITE_LOCK + "  astro@7.4.15: {}\n")
        before = self.pins()
        result = self.repo.re_pin(None)
        self.assertEqual(result.returncode, 1)
        self.assertIn("left as it was", result.stderr)
        self.assertEqual(self.pins(), before)


if __name__ == "__main__":
    unittest.main()
