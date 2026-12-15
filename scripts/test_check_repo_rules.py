#!/usr/bin/env python3
"""Tests for scripts/check-repo-rules: each rule passes a clean tree and fails a real break."""
import importlib.machinery
import json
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

    def write(self, path, text):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
        subprocess.run(["git", "add", path], cwd=self.root, check=True)

    def check(self):
        return subprocess.run(
            [str(SCRIPT), str(self.root)], capture_output=True, text=True
        )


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
        self.repo.write("site/pnpm-lock.yaml", f"  '@img/{BRITISH}@1.1.0': {{}}\n")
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


if __name__ == "__main__":
    unittest.main()
