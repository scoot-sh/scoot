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

# Test files that make a stand-in program. The chmod line is the one each
# failing case names.
WRITE_THEN_CHMOD = """use std::os::unix::fs::PermissionsExt as _;

#[test]
fn a_stub_runs() {
    let path = dir().join("stub");
    std::fs::write(&path, "#!/bin/sh\\n").expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("chmod");
    run(&path);
}
"""

WITH_HELPER = """#[test]
fn a_stub_runs() {
    let path = dir().join("stub");
    scoot_rt::test_support::write_executable(&path, "#!/bin/sh\\n").expect("write");
    run(&path);
}
"""

CREATE_THEN_CHMOD = """use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
fn stub(dir: &Path) -> PathBuf {
    let path = dir.join("git");
    std::fs::File::create(&path).unwrap().write_all(b"#!/bin/sh\\n").unwrap();
    std::fs::set_permissions(&path, PermissionsExt::from_mode(0o755)).unwrap();
    path
}
"""

CREATE_THEN_HANDLE_CHMOD = """use std::os::unix::fs::PermissionsExt as _;
fn stub(dir: &Path) {
    let mut file = std::fs::File::create(dir.join("git")).unwrap();
    file.write_all(b"#!/bin/sh\\n").unwrap();
    file.set_permissions(std::fs::Permissions::from_mode(0o755)).unwrap();
}
"""

COPY_THEN_CHMOD = """use std::os::unix::fs::PermissionsExt as _;
fn helper_binary(dir: &Path) -> PathBuf {
    std::fs::copy(env!("CARGO_BIN_EXE_scootlock"), dir.join("scootlock")).unwrap();
    std::fs::set_permissions(dir.join("scootlock"), std::fs::Permissions::from_mode(0o755)).unwrap();
    dir.join("scootlock")
}
"""

COPY_WITH_HELPER = """fn helper_binary(dir: &Path) -> PathBuf {
    let bytes = std::fs::read(env!("CARGO_BIN_EXE_scootlock")).unwrap();
    scoot_rt::test_support::write_executable(dir.join("scootlock"), bytes).unwrap();
    dir.join("scootlock")
}
"""

WRITE_THEN_SET_MODE = """use std::os::unix::fs::PermissionsExt as _;

fn stub(dir: &Path, name: &str) {
    let path = dir.join(name);
    std::fs::write(&path, b"#!/bin/sh\\n").expect("a stub writes");
    let mut perms = std::fs::metadata(&path).expect("stat").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms).expect("a stub chmods");
}
"""

WRITE_TWO_THEN_CHMOD_IN_A_LOOP = """use std::os::unix::fs::PermissionsExt;
fn two_scripts(dir: &Path) {
    let inner = dir.join("inner.sh");
    let wrapper = dir.join("wrapper.sh");
    fs::write(&inner, "#!/bin/sh\\n").unwrap();
    fs::write(&wrapper, "#!/bin/sh\\n").unwrap();
    for script in [&inner, &wrapper] {
        fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
    }
}
"""

DIR_CHMOD_BESIDE_A_WRITE = """use std::os::unix::fs::PermissionsExt as _;
fn runtime_dir() -> PathBuf {
    let dir = scratch().join("runtime");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(dir.join("config.toml"), "").unwrap();
    std::fs::set_permissions(dir.join("config.toml"), std::fs::Permissions::from_mode(0o600)).unwrap();
    dir
}
"""

WRITE_AND_CHMOD_IN_TWO_FUNCTIONS = """use std::os::unix::fs::PermissionsExt as _;
fn write_config(path: &Path) {
    std::fs::write(path, "").unwrap();
}

fn open_up(path: &Path) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}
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

    def assert_passes(self):
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_a_test_that_writes_a_script_and_chmods_it_executable_fails(self):
        self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_THEN_CHMOD)
        self.assert_fails("crates/scoot/src/spawn/tests.rs:7: `a_stub_runs`")
        self.assert_fails("scoot_rt::test_support::write_executable")

    def test_a_test_that_writes_a_script_with_write_executable_passes(self):
        self.repo.write("crates/scoot/src/spawn/tests.rs", WITH_HELPER)
        self.assert_passes()

    def test_an_integration_test_that_creates_a_file_then_chmods_it_fails(self):
        self.repo.write("crates/scootctl/tests/stub/cli.rs", CREATE_THEN_CHMOD)
        self.assert_fails("crates/scootctl/tests/stub/cli.rs:6")

    def test_a_created_file_chmodded_through_its_handle_fails(self):
        self.repo.write("crates/scootctl/tests/cli.rs", CREATE_THEN_HANDLE_CHMOD)
        self.assert_fails("crates/scootctl/tests/cli.rs:5")

    def test_a_copied_binary_chmodded_executable_fails(self):
        self.repo.write("crates/scootlock/tests/lock.rs", COPY_THEN_CHMOD)
        self.assert_fails("crates/scootlock/tests/lock.rs:4")

    def test_a_path_whose_name_holds_a_bracket_or_comma_fails(self):
        named = COPY_THEN_CHMOD.replace('dir.join("scootlock")', 'dir.join("lock), [x")')
        self.repo.write("crates/scootlock/tests/lock.rs", named)
        self.assert_fails("crates/scootlock/tests/lock.rs:4")

    def test_a_copied_binary_written_with_write_executable_passes(self):
        self.repo.write("crates/scootlock/tests/lock.rs", COPY_WITH_HELPER)
        self.assert_passes()

    def test_written_files_chmodded_in_a_loop_fail(self):
        self.repo.write("crates/scootbar/tests/style_reload.rs", WRITE_TWO_THEN_CHMOD_IN_A_LOOP)
        self.assert_fails("crates/scootbar/tests/style_reload.rs:8")

    def test_directories_chmodded_in_a_loop_beside_a_write_pass(self):
        dirs = WRITE_TWO_THEN_CHMOD_IN_A_LOOP.replace(
            "[&inner, &wrapper]", "[dir.join(\"a\"), dir.join(\"b\")]"
        )
        self.repo.write("crates/scootbar/tests/style_reload.rs", dirs)
        self.assert_passes()

    def test_set_mode_on_the_permissions_of_a_written_file_fails(self):
        self.repo.write("crates/scootbar/src/run/tests.rs", WRITE_THEN_SET_MODE)
        self.assert_fails("crates/scootbar/src/run/tests.rs:8")

    def test_an_owner_only_or_read_only_executable_mode_fails_too(self):
        for mode in ("0o700", "0o555", "0o711", "0o0755"):
            with self.subTest(mode=mode):
                self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_THEN_CHMOD.replace("0o755", mode))
                self.assert_fails("crates/scoot/src/spawn/tests.rs:7")

    def test_a_non_executable_mode_on_a_written_file_passes(self):
        for mode in ("0o644", "0o600", "0o444", "0o0644"):
            with self.subTest(mode=mode):
                self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_THEN_CHMOD.replace("0o755", mode))
                self.assert_passes()

    def test_the_set_mode_function_on_the_permissions_of_a_written_file_fails(self):
        fn_form = WRITE_THEN_SET_MODE.replace("perms.set_mode(0o755)", "PermissionsExt::set_mode(&mut perms, 0o755)")
        self.repo.write("crates/scootbar/src/run/tests.rs", fn_form)
        self.assert_fails("crates/scootbar/src/run/tests.rs:8")

    def test_a_permissions_value_built_executable_for_a_written_file_fails(self):
        built = WRITE_THEN_SET_MODE.replace(
            "let mut perms = std::fs::metadata(&path).expect(\"stat\").permissions();\n    perms.set_mode(0o755);",
            "let perms = std::fs::Permissions::from_mode(0o755);\n",
        )
        self.repo.write("crates/scootbar/src/run/tests.rs", built)
        self.assert_fails("crates/scootbar/src/run/tests.rs:8")

    def test_a_permissions_value_built_read_only_passes(self):
        built = WRITE_THEN_SET_MODE.replace(
            "let mut perms = std::fs::metadata(&path).expect(\"stat\").permissions();\n    perms.set_mode(0o755);",
            "let perms = std::fs::Permissions::from_mode(0o444);\n",
        )
        self.repo.write("crates/scootbar/src/run/tests.rs", built)
        self.assert_passes()

    def test_set_mode_with_a_non_executable_mode_passes(self):
        self.repo.write("crates/scootbar/src/run/tests.rs", WRITE_THEN_SET_MODE.replace("0o755", "0o644"))
        self.assert_passes()

    def test_an_executable_directory_beside_a_written_file_passes(self):
        self.repo.write("crates/scoot/tests/runtime.rs", DIR_CHMOD_BESIDE_A_WRITE)
        self.assert_passes()

    def test_a_write_and_a_chmod_in_different_functions_pass(self):
        self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_AND_CHMOD_IN_TWO_FUNCTIONS)
        self.assert_passes()

    def test_a_function_marked_not_run_passes(self):
        marked = WRITE_THEN_CHMOD.replace("    let path", "    // repo-rules: not-run\n    let path")
        self.repo.write("crates/scoot/src/spawn/tests.rs", marked)
        self.assert_passes()

    def test_the_marker_in_one_function_does_not_exempt_the_next(self):
        marked = "fn helper() {\n    // repo-rules: not-run\n}\n\n" + WRITE_THEN_CHMOD
        self.repo.write("crates/scoot/src/spawn/tests.rs", marked)
        self.assert_fails("crates/scoot/src/spawn/tests.rs:11")

    def test_the_allowlisted_path_scan_stub_writer_passes(self):
        self.repo.write("crates/scootlaunch/src/run/tests.rs", WRITE_THEN_SET_MODE.replace("fn stub(", "fn write_exe("))
        self.assert_passes()

    def test_an_allowlisted_name_in_another_file_still_fails(self):
        self.repo.write("crates/scootbar/src/run/tests.rs", WRITE_THEN_SET_MODE.replace("fn stub(", "fn write_exe("))
        self.assert_fails("crates/scootbar/src/run/tests.rs:8")

    def test_another_function_in_an_allowlisted_file_still_fails(self):
        self.repo.write("crates/scootlaunch/src/run/tests.rs", WRITE_THEN_SET_MODE)
        self.assert_fails("crates/scootlaunch/src/run/tests.rs:8")

    def test_the_same_pattern_outside_a_test_file_is_out_of_scope(self):
        self.repo.write("crates/scoot/src/spawn.rs", WRITE_THEN_CHMOD)
        self.assert_passes()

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
