#!/usr/bin/env python3
"""Tests for scripts/check-repo-rules: each rule passes a clean tree and fails a real break."""
import hashlib
import importlib.machinery
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check-repo-rules")
RULES = importlib.machinery.SourceFileLoader("check_repo_rules", str(SCRIPT)).load_module()
BRITISH = RULES.BRITISH_SPELLING_OF_COLOR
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
    if: needs.changes.outputs.linux == 'true'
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

# The write and the chmod are in one function, with a nested item between.
WRITE_NESTED_FN_CHMOD = """use std::os::unix::fs::PermissionsExt as _;

#[test]
fn a_stub_runs() {
    let path = dir().join("stub");
    std::fs::write(&path, "#!/bin/sh\\n").expect("write");
    fn mode() -> std::fs::Permissions {
        std::fs::Permissions::from_mode(0o644)
    }
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}
"""

# A multi-line string holding a line that looks like a function.
WRITE_RUST_SOURCE_THEN_CHMOD = """use std::os::unix::fs::PermissionsExt as _;

#[test]
fn a_rust_script_runs() {
    let path = dir().join("script");
    std::fs::write(&path, r#"#!/usr/bin/env rust-script
fn main() {
    println!("}");
}
"#).expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}
"""

DIR_HANDLE_CHMOD_BESIDE_A_WRITE = """use std::os::unix::fs::PermissionsExt as _;
fn runtime_dir(dir: &Path) -> std::io::Result<()> {
    let handle = std::fs::File::open(dir)?;
    std::fs::write(dir.join("config.toml"), "")?;
    handle.set_permissions(std::fs::Permissions::from_mode(0o700))
}
"""

CORE_TOML = """[package]
name = "scoot-core"
description = "Platform-independent window management state and layout for scoot"

[dependencies]

[dev-dependencies]
proptest = "1"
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
        '  meta.platforms = [ "x86_64-linux" ];\n'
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
        self.write("crates/scoot-core/Cargo.toml", CORE_TOML)
        self.write("crates/scoot-core/src/lib.rs", "//! Layout state: no Wayland, no I/O.\npub mod layout;\n")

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

    def test_a_blood_test_that_makes_up_a_name_under_tmp_fails(self):
        for name in ("/tmp/a-${std.sys.Clock.wall().ns}.sock", "/dev/shm/a.${scootkit.sys.Sys.getpid()}"):
            with self.subTest(name=name):
                self.repo.write("blood/scoot/desk_tests.blood", f'test "a" {{\n    let path = "{name}"\n')
                self.assert_fails("blood/scoot/desk_tests.blood:2: a made-up name")

    def test_a_blood_test_with_a_folder_of_its_own_passes(self):
        self.repo.write("blood/scoot/desk_tests.blood", 'let d = "${std.r#test.TempDir.keep(t)}/s"\nlet x = "/tmp/.X${n}-lock"\nlet p = "/tmp/a"\n')
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_what_blood_took_from_others_is_credited(self):
        mit = "<protocol><copyright>\n  Copyright 2024 A\n  Permission is hereby granted,\n  free of charge, to\n</copyright></protocol>\n"
        self.repo.write("blood/a/x/new.xml", mit)
        self.assert_fails("blood/a/x/new.xml: whose work is this?")
        self.repo.write("NOTICE", "blood/a/x/ holds protocols.\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)
        for text in ("<protocol/>\n", mit.replace("free of charge, to", "under the GPL")):
            self.repo.write("blood/a/x/new.xml", text)
            self.assert_fails("blood/a/x/new.xml: no <copyright>")
        self.repo.write("blood/a/x/new.xml", mit)
        self.repo.write("blood/a/icon.SVG", "<svg/>\n")
        self.assert_fails("blood/a/icon.SVG: whose work is this?")

    def test_british_spelling_in_code_fails(self):
        self.repo.write("crates/scoot/src/paint.rs", f"// the background {BRITISH}\n")
        self.assert_fails("crates/scoot/src/paint.rs:1")

    def test_a_capitalized_british_spelling_fails(self):
        for word in (BRITISH.capitalize(), BRITISH.upper()):
            with self.subTest(word=word):
                self.repo.write("crates/scoot/src/paint.rs", f"fn a() {{}}\n// {word} of the bar\n")
                self.assert_fails("crates/scoot/src/paint.rs:2")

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
        self.assert_fails("crates/scoot/src/a.rs:2: `yac_885_timeline_leak`")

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
                self.repo.write("scripts/smoke-test.sh", f"set -euo pipefail\nscoot msg looks | {grep}\n")
                self.assert_fails("scripts/smoke-test.sh:2")

    def test_a_smoke_test_that_searches_captured_output_passes(self):
        self.repo.write("scripts/smoke-test.sh", (
            "set -euo pipefail\n"
            "# Not `producer | grep -q`: under pipefail that can read as no match.\n"
            "looks=$(scoot msg looks) && text_has \"$looks\" linen\n"
            "grep -q linen \"$log\"\n"
            "scoot msg looks | grep -ai linen | head -5\n"
        ))
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    # A pipe into an early-exit grep, and lines that only look like one.
    EARLY = ("a | grep -q x", "a |& grep -Fxq x", "a | LC_ALL=C grep -q x", "a | egrep -m1 x", "a |\n  grep -q x",
             "a \\\n  | grep -q x", "if ! a | b | grep -q x; then c; fi")
    LATE = ("a || grep -q x f", "grep -q x <<<\"$(a)\"", "a | grep -c x", "a | sed x && grep -q x f",
            "# a | grep -q x", "a | grep x | head -1")

    def early_greps(self, path, text):
        """The grep rule's findings in one file. In process: the matrices
        below would start Python hundreds of times."""
        target = self.repo.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
        RULES.read_text.cache_clear()
        return "\n".join(RULES.check_early_grep_pipes(self.repo.root, [path]))

    def test_a_shell_script_is_held_to_the_grep_rule_only_under_pipefail(self):
        pipefail = ("set -euo pipefail", "set -o pipefail", "set -e -o pipefail", "  set -Eeuo pipefail",
                    "docker run i bash -euo pipefail -c '", "sh -o pipefail -c '",
                    "docker run i bash \\\n  -euo pipefail -c '")
        without = ("set -eu", "# set -o pipefail", "set +o pipefail", "echo pipefail", "bash -eu -c '", "# bash -o pipefail -c '",
                   "bash a\n  -euo pipefail")
        for path, shebang in (("scripts/a.sh", ""), ("scripts/a", "#!/usr/bin/env bash\n"), ("nix/a", "#!/bin/bash\n")):
            for option in pipefail + without:
                for line in self.EARLY + self.LATE:
                    with self.subTest(path=path, option=option, line=line):
                        out = self.early_greps(path, f"{shebang}{option}\n{line}\n")
                        self.assertEqual(bool(out), option in pipefail and line in self.EARLY, out)

    def test_the_grep_rule_reads_no_file_that_is_not_a_script(self):
        for path in ("docs/a.md", "scripts/a.py", "dev/benches/app/run.sh", "dev/benchmarks/app/run.sh"):
            self.assertEqual(self.early_greps(path, "set -euo pipefail\na | grep -q x\n"), "")

    def test_a_nix_build_is_held_to_the_grep_rule(self):
        for build, held in (("runCommand \"a\" { } ''", True), ("stdenv.mkDerivation { buildPhase = ''", True),
                            ("writeShellApplication { text = ''", True), ("craneLib.buildPackage { preCheck = ''", True),
                            ("buildRustPackage { postInstall = ''", True), ("a.overrideAttrs (old: { postPatch = ''", True),
                            ("writeShellScript \"a\" ''", False)):
            for line in self.EARLY + self.LATE:
                with self.subTest(build=build, line=line):
                    out = self.early_greps("nix/a.nix", f"{build}\n  {line}\n''\n")
                    self.assertEqual(bool(out), held and line in self.EARLY, out)

    # A step's own `shell:`, its job's default and the workflow's, then
    # whether the step runs under pipefail.
    SHELLS = (
        (None, None, None, False),
        ("bash", None, None, True),
        ('"bash"', None, None, True),
        ("bash  # stops at the first failure", None, None, True),
        ("sh  # no pipefail", None, None, False),
        ("sh", None, None, False),
        ("bash {0}", None, None, False),
        ("nix develop --command bash -euo pipefail {0}", None, None, True),
        (None, "bash", None, True),
        (None, None, "bash", True),
        (None, "sh", "bash", False),
        (None, "bash", "sh", True),
        ("sh", "bash", "bash", False),
        ("bash", "sh", "sh", True),
    )

    def workflow(self, step, job, top, script):
        default = "{0}defaults:\n{0}  run:\n{0}    shell: {1}\n"
        body = "".join(f"          {line}\n" for line in script.split("\n"))
        return (
            "name: Other\n" + (default.format("", top) if top else "")
            + "jobs:\n  before:\n    defaults:\n      run:\n        shell: bash\n"
            "    steps:\n      - run: true\n        shell: bash\n"
            "  held:\n" + (default.format("    ", job) if job else "")
            + "    steps:\n      - shell: bash\n        run: true\n"
            "      - name: the step\n" + (f"        shell: {step}\n" if step else "")
            + f"        run: |\n{body}"
            "      - name: the next\n        shell: bash\n        run: |\n          grep -q x f\n")

    def test_a_workflow_step_is_held_to_the_grep_rule_only_under_pipefail(self):
        for step, job, top, held in self.SHELLS:
            for line in self.EARLY + self.LATE:
                with self.subTest(step=step, job=job, top=top, line=line):
                    out = self.early_greps(".github/workflows/other.yml", self.workflow(step, job, top, line))
                    self.assertEqual(bool(out), held and line in self.EARLY, out)
        for step, script, held in ((None, "set -o pipefail\na | grep -q x", True), ("bash", "cat <<E\n- a | grep -q x\nE", True),
                                   (None, "cat <<E\n- a\n  shell: bash\nE\na | grep -q x", False),
                                   (None, "cat <<E\n- a | grep -q x\nE", False),
                                   (None, "docker run i bash -euo pipefail -c '\n  a | grep -q x'", True),
                                   (None, "docker run i bash -eu -c '\n  a | grep -q x'", False)):
            with self.subTest(step=step, script=script):
                out = self.early_greps(".github/workflows/other.yml", self.workflow(step, None, None, script))
                self.assertEqual(bool(out), held, out)

    def test_a_composite_action_step_is_held_to_the_grep_rule_only_under_pipefail(self):
        for shell, held in (("bash", True), ("sh", False), ("bash -euo pipefail {0}", True)):
            for line in self.EARLY + self.LATE:
                with self.subTest(shell=shell, line=line):
                    body = "".join(f"        {part}\n" for part in line.split("\n"))
                    out = self.early_greps(".github/actions/a/action.yml", "name: a\nruns:\n  using: composite\n"
                                           f"  steps:\n    - shell: {shell}\n      run: |\n{body}")
                    self.assertEqual(bool(out), held and line in self.EARLY, out)

    def test_a_job_missing_from_ci_ok_fails(self):
        self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", "  lint:\n    needs: changes\n  ci-ok:"))
        self.assert_fails("add `lint` to ci-ok's needs")

    def test_a_job_that_only_informs_is_not_waited_for_and_may_fail(self):
        job = "  bloodtest-audit:\n    needs: changes\n    if: needs.changes.outputs.x != 'false'\n    continue-on-error: true\n  ci-ok:"
        self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", job))
        self.assert_passes()
        self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", job.replace("    continue-on-error: true\n", "")))
        self.assert_fails("`bloodtest-audit` only informs, so it needs `continue-on-error: true`")
        self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", job).replace("      - linux\n", "      - linux\n      - bloodtest-audit\n"))
        self.assert_fails("take it out of ci-ok's needs")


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

    def test_a_chmod_after_a_nested_function_fails(self):
        self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_NESTED_FN_CHMOD)
        self.assert_fails("crates/scoot/src/spawn/tests.rs:10: `a_stub_runs`")

    def test_a_chmod_after_a_function_inside_a_string_fails(self):
        self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_RUST_SOURCE_THEN_CHMOD)
        self.assert_fails("crates/scoot/src/spawn/tests.rs:11: `a_rust_script_runs`")

    def test_a_nested_function_is_checked_once_and_on_its_own(self):
        nested = "fn outer() {\n" + WRITE_THEN_CHMOD.split("#[test]\n")[1] + "}\n"
        self.repo.write("crates/scoot/src/spawn/tests.rs", nested)
        self.assert_fails("crates/scoot/src/spawn/tests.rs:5: `a_stub_runs`")
        self.assertEqual(self.repo.check().stdout.count("chmods it executable"), 1)

    def test_code_after_a_nested_function_is_checked_once(self):
        self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_THEN_CHMOD.replace("fn a_stub_runs() {\n", "fn a_stub_runs() {\n    fn nested() {}\n"))
        self.assert_fails("crates/scoot/src/spawn/tests.rs:8: `a_stub_runs`")
        self.assertEqual(self.repo.check().stdout.count("chmods it executable"), 1)

    def test_the_marker_covers_neither_an_outer_nor_a_nested_function(self):
        marker = "    // repo-rules: not-run\n"
        in_nested = WRITE_NESTED_FN_CHMOD.replace("Permissions {\n", "Permissions {\n" + marker)
        in_outer = "fn outer() {\n" + marker + WRITE_THEN_CHMOD.split("#[test]\n")[1] + "}\n"
        for text in (in_nested, in_outer):
            with self.subTest(text=text):
                self.repo.write("crates/scoot/src/spawn/tests.rs", text)
                self.assert_fails("`a_stub_runs` writes a file")

    def test_a_function_whose_signature_holds_braces_fails(self):
        for signature in ("fn a_stub_runs() -> Foo<{ N }> {", "fn a_stub_runs<const N: usize = { 3 }>() {",
                          "fn a_stub_runs<const N: usize = { 3 }, const M: usize = 1>() {",
                          "fn a_stub_runs() -> [u8; { N }] {", "fn a_stub_runs() -> Foo<{ N }\n> {",
                          "fn a_stub_runs<const N: usize>()\nwhere\n    Assert<{ N > 1 }>: IsTrue,\n{"):
            with self.subTest(signature=signature):
                self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_THEN_CHMOD.replace("fn a_stub_runs() {", signature))
                self.assert_fails(f"crates/scoot/src/spawn/tests.rs:{7 + signature.count(chr(10))}: `a_stub_runs`")

    def test_a_write_and_a_chmod_outside_any_function_fail(self):
        body = WRITE_THEN_CHMOD.split("{\n", 1)[1].rsplit("}", 1)[0]
        before = "trait Stub {\n    fn path(&self) -> PathBuf;\n}\nfn a() {}\n"
        for item in ("macro_rules! stub {\n    () => {{\n%s    }};\n}\n",
                     "static STUB: LazyLock<()> = LazyLock::new(|| {\n\n%s});\n"):
            for text in (before + item % body, item % body + before, before.replace("fn a() {}\n", "") + item % body):
                with self.subTest(text=text):
                    self.repo.write("crates/scoot/src/spawn/tests.rs", text)
                    line = text[:text.index("std::fs::set_permissions")].count("\n") + 1
                    self.assert_fails(f"crates/scoot/src/spawn/tests.rs:{line}: code outside any function writes")

    def test_a_function_with_no_body_does_not_take_in_the_code_after_it(self):
        body = WRITE_THEN_CHMOD.split("{\n", 1)[1].rsplit("}", 1)[0]
        self.repo.write("crates/scoot/src/spawn/tests.rs", "trait Stub {\n    fn path(&self) -> PathBuf;\n    const RUN: fn() = || {\n" + body + "    };\n}\n")
        self.assert_fails("crates/scoot/src/spawn/tests.rs:6: code outside any function writes")

    def test_a_marker_outside_any_function_covers_only_the_code_up_to_the_next_function(self):
        body = WRITE_THEN_CHMOD.split("{\n", 1)[1].rsplit("}", 1)[0]
        macro = "macro_rules! stub {\n    () => {{\n%s    }};\n}\n" % body
        marker = "// repo-rules: not-run\n"
        self.repo.write("crates/scoot/src/spawn/tests.rs", marker + macro)
        self.assert_passes()
        self.repo.write("crates/scoot/src/spawn/tests.rs", marker + "fn a() {}\n" + macro)
        self.assert_fails("code outside any function writes")

    def test_a_function_a_macro_names_is_a_function(self):
        stub = WRITE_THEN_CHMOD.split("#[test]\n")[1].replace("a_stub_runs", "$name")
        self.repo.write("crates/scoot/src/spawn/tests.rs", "macro_rules! stub {\n    ($name:ident) => {\n" + stub + "    };\n}\n")
        self.assert_fails("crates/scoot/src/spawn/tests.rs:6: `$name` writes")

    def test_a_commented_out_chmod_passes(self):
        chmod = WRITE_THEN_CHMOD[WRITE_THEN_CHMOD.index("    std::fs::set_permissions"):WRITE_THEN_CHMOD.index("    run(")]
        for comment in ("".join(f"    //{line}\n" for line in chmod.splitlines()), f"    /*\n{chmod}    */\n",
                        f"    /* was /* once */:\n{chmod}    */\n"):
            with self.subTest(comment=comment):
                self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_THEN_CHMOD.replace(chmod, comment))
                self.assert_passes()

    def test_a_chmod_through_a_handle_that_wrote_nothing_passes(self):
        one_call = DIR_HANDLE_CHMOD_BESIDE_A_WRITE.replace("    let handle = std::fs::File::open(dir)?;\n", "").replace("handle.", "std::fs::File::open(dir)?.")
        for text in (DIR_HANDLE_CHMOD_BESIDE_A_WRITE, one_call):
            with self.subTest(text=text):
                self.repo.write("crates/scoot/tests/runtime.rs", text)
                self.assert_passes()

    def test_a_chmod_on_the_source_of_a_copy_passes(self):
        self.repo.write("crates/scootlock/tests/lock.rs", COPY_THEN_CHMOD.replace('set_permissions(dir.join("scootlock")', 'set_permissions(env!("CARGO_BIN_EXE_scootlock")'))
        self.assert_passes()

    def test_an_escaped_quote_in_the_written_content_does_not_hide_the_chmod(self):
        content = '"say \\"), (\\""'
        self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_THEN_CHMOD.replace('"#!/bin/sh\\n"', content))
        self.assert_fails("crates/scoot/src/spawn/tests.rs:7")

    def test_a_write_and_a_chmod_in_functions_of_any_form_pass(self):
        for form in ("async fn", "pub fn", "pub(crate) async fn", "const fn", "unsafe fn", 'extern "C" fn'):
            with self.subTest(form=form):
                self.repo.write("crates/scoot/src/spawn/tests.rs", WRITE_AND_CHMOD_IN_TWO_FUNCTIONS.replace("fn open_up", form + " open_up"))
                self.assert_passes()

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
        for mode in ("0o700", "0o555", "0o711", "0o0755", "0o7_5_5"):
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

    # The one allowlisted function, which pins the hazard itself.
    HAZARD_FILE = "crates/scoot-rt/src/test_support/tests.rs"
    HAZARD_TEST = WRITE_THEN_SET_MODE.replace("fn stub(", "fn a_script_whose_write_descriptor_a_child_holds_is_text_file_busy(")

    def test_the_allowlisted_hazard_test_passes(self):
        self.repo.write(self.HAZARD_FILE, self.HAZARD_TEST)
        self.assert_passes()

    def test_an_allowlisted_name_in_another_file_still_fails(self):
        self.repo.write("crates/scootbar/src/run/tests.rs", self.HAZARD_TEST)
        self.assert_fails("crates/scootbar/src/run/tests.rs:8")

    def test_another_function_in_an_allowlisted_file_still_fails(self):
        self.repo.write(self.HAZARD_FILE, WRITE_THEN_SET_MODE)
        self.assert_fails(f"{self.HAZARD_FILE}:8")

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


@unittest.skipUnless((platform.system(), platform.machine()) == ("Linux", "x86_64"), "update-pnpm-deps-hash runs only on x86_64 Linux")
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


# Built from parts so no file here spells them: the issue key the bare-key
# rule refuses, and GitHub's skip-CI instructions.
ISSUE_KEY = "YAC" + "-1178"
SKIP_INSTRUCTIONS = tuple(
    "[" + a + " " + b + "]"
    for a, b in (("skip", "ci"), ("ci", "skip"), ("no", "ci"), ("skip", "actions"), ("actions", "skip"))
) + ("skip" + "-checks: true", "skip" + "-checks:true")

SMITHAY_REV = "b65cbc5f6b1279e4f03aab950d7ee2a817f4ddfb"
WAYLAND_REV = "70f81e005179463fb4d46ac68045a7f21eb5aff2"
PACKAGING_DOC = "site/src/content/docs/reference/packaging.md"
PACKAGING_FORKS_HEADING = "## Forks: what is pinned and why"


def fork_hash_key(repo, rev):
    return f'"git+https://github.com/scoot-sh/{repo}?rev={rev}#{rev}" =\n  "sha256-AAAA=";\n'


class Case(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def assert_passes(self):
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)
        return result

    def assert_fails(self, *needles):
        result = self.repo.check()
        self.assertEqual(result.returncode, 1, result.stdout)
        for needle in needles:
            self.assertIn(needle, result.stdout)
        return result


class WindowManagerWording(Case):
    """scoot is a compositor, never a "window manager", wherever it says
    what it is."""

    def test_the_readme_calling_scoot_a_window_manager_fails(self):
        self.repo.write("README.md", "# scoot\n\nA scrolling window manager.\n")
        self.assert_fails("README.md:3", "compositor")

    def test_the_cli_help_page_saying_window_manager_fails(self):
        self.repo.write("docs/cli-help.md", "scoot -- a Wayland Window Manager\n")
        self.assert_fails("docs/cli-help.md:1")

    def test_a_crate_description_saying_window_manager_fails(self):
        self.repo.write("crates/scootbar/Cargo.toml", '[package]\nname = "scootbar"\ndescription = "A bar for any Wayland window-manager"\n')
        self.assert_fails("crates/scootbar/Cargo.toml:3")

    def test_help_text_saying_window_manager_fails(self):
        for path in ("crates/scootbar/src/help.rs", "crates/scoot/src/cli.rs", "crates/scootlock/src/main.rs", "crates/scoot/src/cli/msg.rs"):
            with self.subTest(path=path):
                self.repo.write(path, 'const HELP: &str = "\\\nscoot: a scrolling\nwindow manager for Wayland\n";\n')
                self.assert_fails(f"{path}:3")
                (self.repo.root / path).unlink()
                subprocess.run(["git", "rm", "-q", "--cached", path], cwd=self.repo.root, check=True)

    def test_a_help_constant_outside_a_cli_file_fails(self):
        self.repo.write("crates/scootctl/src/look/mod.rs", 'pub const LOOK_USAGE: &str = "\\\n    look list   the looks of your window manager\n";\n')
        self.assert_fails("crates/scootctl/src/look/mod.rs:2")

    def test_a_static_or_a_list_of_help_text_fails(self):
        for item in ("static USAGE: &str =", "pub static LOOK_HELP: &'static str =", "const HELP_LINES: &[&str] = &[",
                     "const HELP_LINES: [&str; 1] = [", "static HELP_ROWS: &'static [(&'static str, &str)] = &["):
            with self.subTest(item=item):
                self.repo.write("crates/scootctl/src/look/mod.rs", f'{item}\n    "the looks of your window manager"\n;\n')
                self.assert_fails("crates/scootctl/src/look/mod.rs:2")

    def test_other_crate_sources_are_not_help_text(self):
        self.repo.write("crates/scootctl/src/look/install.rs", 'warn!("the window manager refused");\n')
        self.assert_passes()

    def test_scoot_core_window_management_passes(self):
        self.repo.write("README.md", "scoot-core holds the window management state.\n")
        self.assert_passes()

    def test_an_x11_window_manager_in_a_comment_or_a_log_line_passes(self):
        self.repo.write("crates/scoot/src/cli.rs", "// XWayland's window manager attaches at READY.\nfn a() {}\n")
        self.repo.write("crates/scoot/src/compositor/xwayland/mod.rs", 'warn!("its window manager could not attach");\n')
        self.repo.write("crates/scoot/src/cli/tests.rs", 'assert!(!help.contains("window manager"));\n')
        self.assert_passes()


class RetiredBakeNames(Case):
    """No doc, workflow or lab file names the retired wallpaper bake."""

    def test_a_name_of_the_bake_fails_wherever_it_is_looked_for(self):
        for path, name in (("docs/nix.md", "verify-bakes"), ("docs/look.toml", "wallpaper.bake.json"),
                           ("site/src/content/docs/looks/index.md", "wallpapers.cjs"),
                           (".github/workflows/ci.yml", "manifest.cjs"), ("lab/README.md", "verify-bakes"),
                           ("lab/src/wallpaper/x.ts", "manifest.cjs"), ("lab/scripts/x.cjs", "wallpapers.cjs"),
                           ("lab/tests/x.test.ts", "verify-bakes"), ("scripts/test_check_ci_filters.py", "verify-bakes")):
            with self.subTest(path=path):
                before = self.repo.read(path) if (self.repo.root / path).exists() else ""
                self.repo.write(path, before + f"run {name}\n")
                self.assert_fails(f"{path}:{before.count(chr(10)) + 1}", "retired wallpaper bake")
                self.repo.write(path, before)

    def test_the_lab_s_own_gone_check_and_other_trees_pass(self):
        self.repo.write("lab/tests/no-wallpaper-bake.test.ts", 'for (const f of ["scripts/wallpapers.cjs"]) {}\n')
        self.repo.write("dev/benchmarks/notes.md", "verify-bakes is gone\n")
        self.repo.write("docs/assets/x.svg", "wallpapers.cjs\n")
        self.assert_passes()


class BareIssueKeys(Case):
    """Code cites an issue by its Linear URL, never by a bare key."""

    def test_a_bare_issue_key_in_code_fails(self):
        for path in ("crates/scootnotify/src/markup/tests.rs", "lab/src/tokens/lab-ext.ts", "lab/tests/engine.test.ts", "scripts/check-x", "nix/modules/x.nix"):
            with self.subTest(path=path):
                self.repo.write(path, f"// {ISSUE_KEY}: CR, VT and FF end a line.\n")
                self.assert_fails(f"{path}:1", "Linear URL")
                (self.repo.root / path).unlink()
                subprocess.run(["git", "rm", "-q", "--cached", path], cwd=self.repo.root, check=True)

    def test_an_issue_key_inside_a_linear_url_passes(self):
        self.repo.write("crates/scoot/src/a.rs", f"// See https://linear.app/yackey-labs/issue/{ISSUE_KEY}/line-breaks.\n")
        self.assert_passes()

    def test_a_bare_issue_key_outside_the_code_trees_passes(self):
        self.repo.write("dev/benchmarks/notes.md", f"{ISSUE_KEY} landed.\n")
        self.repo.write("site/src/content/docs/a.md", f"{ISSUE_KEY}\n")
        self.assert_passes()

    def test_pr_history_in_a_comment_only_warns(self):
        self.repo.write("crates/scoot-core/src/layout.rs", "// PR #243's re-review: 142 ms at n = 1000.\n")
        result = self.assert_passes()
        self.assertIn("warning", result.stdout + result.stderr)
        self.assertIn("crates/scoot-core/src/layout.rs:1", result.stdout + result.stderr)


class CorePlatformIndependence(Case):
    """scoot-core takes events and actions in and gives an arrangement out:
    no dependencies, no I/O, no Wayland."""

    def test_a_new_dependency_fails(self):
        self.repo.write("crates/scoot-core/Cargo.toml", CORE_TOML.replace("[dependencies]\n", '[dependencies]\nserde = "1"\n'))
        self.assert_fails("crates/scoot-core/Cargo.toml", "`serde`")

    def test_a_platform_only_dependency_fails(self):
        self.repo.write("crates/scoot-core/Cargo.toml", CORE_TOML + "\n[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n")
        self.assert_fails("crates/scoot-core/Cargo.toml", "`libc`")

    def test_a_dev_dependency_passes(self):
        self.assert_passes()

    def test_io_threads_processes_or_wayland_in_core_code_fail(self):
        for line in ("use std::fs;", "let s = std::net::TcpStream::connect(a);", "use std::{collections::HashMap, process};",
                     "std::thread::spawn(f);", "use wayland_server::Display;", "use smithay::desktop::Space;",
                     "use ::std::fs::File;"):
            with self.subTest(line=line):
                self.repo.write("crates/scoot-core/src/world/io.rs", f"fn a() {{}}\n{line}\n")
                self.assert_fails("crates/scoot-core/src/world/io.rs:2")

    def test_renaming_or_glob_importing_std_in_core_code_fails(self):
        for line in ("use std as s;", "use ::std as s;", "extern crate std as s;", "use std::{self as s};",
                     "use std::{fmt, self as s};", "use std::{fmt::{self, Write}, self as s};", "use std::{\n    self as s,\n};", "use std::*;",
                     "use std::{*};", "use std::{fmt, *};", "use std::{fmt::{self, Write}, *};"):
            with self.subTest(line=line):
                self.repo.write("crates/scoot-core/src/world/io.rs", f"fn a() {{}}\n{line}\n")
                self.assert_fails("crates/scoot-core/src/world/io.rs:2")

    def test_io_through_an_import_of_std_itself_fails(self):
        for call in ("std::fs::read(p);", "self::std::fs::read(p);"):
            with self.subTest(call=call):
                self.repo.write("crates/scoot-core/src/world/io.rs", f"use std::{{self, fmt}};\n{call}\n")
                self.assert_fails("crates/scoot-core/src/world/io.rs:2")

    def test_importing_std_itself_or_renaming_one_of_its_modules_passes(self):
        self.repo.write("crates/scoot-core/src/world/mod.rs", "use std::{self, fmt::{self as f, Write}};\nuse std::collections::*;\nuse std::{cmp::*, iter::{*}};\n")
        self.assert_passes()

    def test_io_after_a_string_holding_two_slashes_fails(self):
        for text in ('"http://x"', 'r#"a "// b"#', '"\\"//"', "'\"', \"//\""):
            with self.subTest(text=text):
                self.repo.write("crates/scoot-core/src/world/io.rs", f"fn a() {{}}\nfn b() {{ c({text}); std::fs::read(p); }}\n")
                self.assert_fails("crates/scoot-core/src/world/io.rs:2")

    def test_io_named_only_in_a_string_or_a_block_comment_passes(self):
        self.repo.write("crates/scoot-core/src/layout.rs", '/* std::fs\n   std::net */\nconst A: &str = "std::fs";\nfn a<\'a>(b: &\'a str) {}\n')
        self.assert_passes()

    def test_a_brace_in_a_string_does_not_end_an_inline_test_module(self):
        self.repo.write("crates/scoot-core/src/layout.rs", "#[cfg(test)]\nmod tests {\n    const A: &str = \"}\";\n    use std::fs;\n}\n")
        self.assert_passes()

    def test_an_invalid_manifest_is_reported_once(self):
        self.repo.write("crates/scoot-core/Cargo.toml", "[package\n")
        result = self.assert_fails("crates/scoot-core/Cargo.toml: not valid TOML")
        self.assertEqual(result.stdout.count("not valid TOML"), 1, result.stdout)

    def test_a_grouped_import_split_across_lines_fails(self):
        for group in ("use std::{\n    fs,\n};", "use std::{\n    collections::HashMap,\n    thread::spawn,\n};"):
            with self.subTest(group=group):
                self.repo.write("crates/scoot-core/src/lib.rs", "pub mod layout;\n" + group + "\n")
                self.assert_fails("crates/scoot-core/src/lib.rs:2")

    def test_code_after_an_inline_test_module_is_still_checked(self):
        self.repo.write("crates/scoot-core/src/layout.rs", (
            "pub fn a() {}\n\n#[cfg(test)]\nmod tests {\n    use std::fs;\n    fn b() { if x { y() } }\n}\n\n"
            "pub fn spawn() {\n    std::thread::spawn(|| {});\n}\n"))
        result = self.assert_fails("crates/scoot-core/src/layout.rs:10")
        self.assertNotIn("layout.rs:5", result.stdout)

    def test_the_same_use_in_tests_or_a_comment_passes(self):
        self.repo.write("crates/scoot-core/src/world/tests/bench.rs", "use std::time::Instant;\nuse std::fs;\n")
        self.repo.write("crates/scoot-core/src/layout.rs", "// No std::fs or wayland here.\npub fn a() {}\n\n#[cfg(test)]\nmod tests {\n    use std::thread;\n}\n")
        self.assert_passes()

    def test_other_std_modules_pass(self):
        self.repo.write("crates/scoot-core/src/world/mod.rs", "use std::collections::HashMap;\nuse std::fmt;\nuse std::sync::Arc;\n")
        self.assert_passes()


class Forks(Case):
    """A git dependency is one of scoot-sh's forks, recorded in dev/forks.md
    and keyed in flake.nix's outputHashes at the same rev. The packaging
    page's forks table and .cargo/config.toml example name it at that rev,
    on the branch dev/forks.md links."""

    def setUp(self):
        super().setUp()
        self.repo.write("Cargo.toml", f'[workspace]\nmembers = ["crates/*"]\n\n[patch.crates-io]\nwayland-backend = {{ git = "https://github.com/scoot-sh/wayland-rs", rev = "{WAYLAND_REV}" }}\n')
        self.repo.write("crates/scoot/Cargo.toml", f"[package]\nname = \"scoot\"\n\n[target.'cfg(target_os = \"linux\")'.dependencies.smithay]\ngit = \"https://github.com/scoot-sh/smithay\"\nrev = \"{SMITHAY_REV}\"\ndefault-features = false\n")
        self.repo.write("dev/forks.md", self.fork_row("smithay", SMITHAY_REV[:8]) + self.fork_row("wayland-rs", WAYLAND_REV[:8]))
        self.flake = f'{{ inputs.nixpkgs.url = "github:NixOS/nixpkgs/{REV}"; outputHashes = {{\n' + fork_hash_key("smithay", SMITHAY_REV) + fork_hash_key("wayland-rs", WAYLAND_REV) + "}; }\n"
        self.repo.write("flake.nix", self.flake)
        self.repo.write("CLAUDE.md", "Forks: `dev/forks.md`.\n")
        self.write_packaging()

    @staticmethod
    def fork_row(repo, rev, branch=None):
        branch = branch or f"scoot/{repo}-fix"
        return f"| [`scoot-sh/{repo}`](https://github.com/scoot-sh/{repo}/tree/{branch}) | upstream | `0ff00983` | `Cargo.toml` rev `{rev}` | a leak |\n"

    @staticmethod
    def packaging_row(repo, rev, branch=None, why="fixes"):
        branch = branch or f"scoot/{repo}-fix"
        return f"| [scoot-sh/{repo}](https://github.com/scoot-sh/{repo}/tree/{branch}) (`{branch}`, on upstream `0ff00983`) | `{rev}` | {why} |\n"

    def packaging_rows(self, **changed):
        rows = {"smithay": self.packaging_row("smithay", SMITHAY_REV[:8]), "wayland-rs": self.packaging_row("wayland-rs", WAYLAND_REV[:8])}
        rows.update(changed)
        return "".join(rows.values())

    @staticmethod
    def packaging_source(repo, rev, git=None, rev_key=None):
        git = git or f"https://github.com/scoot-sh/{repo}"
        return f'[source."git+https://github.com/scoot-sh/{repo}?rev={rev}"]\ngit = "{git}"\nrev = "{rev_key or rev}"\nreplace-with = "vendored-sources"\n\n'

    def packaging_sources(self):
        return self.packaging_source("smithay", SMITHAY_REV) + self.packaging_source("wayland-rs", WAYLAND_REV)

    CRATES_IO = '[source.crates-io]\nreplace-with = "vendored-sources"\n\n'
    VENDORED = '[source.vendored-sources]\ndirectory = "vendor"\n'

    def write_packaging(self, rows=None, sources=None, after="", crates_io=CRATES_IO, vendored=VENDORED):
        rows = self.packaging_rows() if rows is None else rows
        sources = self.packaging_sources() if sources is None else sources
        self.repo.write(PACKAGING_DOC, f"# Packaging\n\n```toml\n{crates_io}{sources}{vendored}```\n\n{PACKAGING_FORKS_HEADING}\n\n| Fork | Pinned rev | Why |\n|---|---|---|\n{rows}{after}")

    def test_forks_that_agree_pass(self):
        self.assert_passes()

    def test_a_full_rev_in_the_forks_table_passes(self):
        self.repo.write("dev/forks.md", self.fork_row("smithay", SMITHAY_REV) + self.fork_row("wayland-rs", WAYLAND_REV))
        self.assert_passes()

    def test_a_rev_outside_the_forks_own_table_row_fails(self):
        wayland = self.fork_row("wayland-rs", WAYLAND_REV[:8])
        stale = self.fork_row("smithay", "1" * 8)
        for where, text in (
            ("the history", stale + f"\nBefore: scoot-sh/smithay rev `{SMITHAY_REV[:8]}`.\n"),
            ("the commits table", stale + f"| `{SMITHAY_REV[:8]}` | rev `{SMITHAY_REV[:8]}` |\n"),
            ("another fork's row", stale + self.fork_row("smithay-drm-extras", SMITHAY_REV[:8])),
            ("a longer rev that differs", self.fork_row("smithay", SMITHAY_REV[:8] + "0" * 32)),
        ):
            with self.subTest(where=where):
                self.repo.write("dev/forks.md", wayland + text)
                self.assert_fails("`smithay`", "dev/forks.md")

    def test_a_git_dependency_outside_scoot_sh_fails(self):
        self.repo.write("crates/scootbar/Cargo.toml", '[package]\nname = "scootbar"\n\n[dependencies]\nfoo = { git = "https://github.com/someone/foo", rev = "' + "1" * 40 + '" }\n')
        self.assert_fails("crates/scootbar/Cargo.toml", "`foo`", "github.com/scoot-sh/")

    def test_a_git_dependency_with_no_rev_fails(self):
        self.repo.write("crates/scootbar/Cargo.toml", '[package]\nname = "scootbar"\n\n[dependencies]\nfoo = { git = "https://github.com/scoot-sh/foo", branch = "main" }\n')
        self.assert_fails("crates/scootbar/Cargo.toml", "`foo`", "rev")

    def test_a_rev_missing_from_the_forks_doc_fails(self):
        self.repo.write("dev/forks.md", self.fork_row("smithay", SMITHAY_REV[:8]))
        self.assert_fails("Cargo.toml", "`wayland-backend`", "dev/forks.md")

    def test_a_rev_missing_from_the_flake_output_hashes_fails(self):
        self.repo.write("flake.nix", self.flake.replace(f"?rev={SMITHAY_REV}#{SMITHAY_REV}", f"?rev={OTHER}#{OTHER}"))
        self.assert_fails("crates/scoot/Cargo.toml", "`smithay`", "outputHashes")

    def test_a_full_rev_in_the_packaging_row_passes(self):
        self.write_packaging(rows=self.packaging_row("smithay", SMITHAY_REV) + self.packaging_row("wayland-rs", WAYLAND_REV))
        self.assert_passes()

    def test_a_stale_rev_in_a_packaging_row_fails(self):
        for repo, name, rev in (("smithay", "`smithay`", SMITHAY_REV), ("wayland-rs", "`wayland-backend`", WAYLAND_REV)):
            with self.subTest(repo=repo):
                self.write_packaging(rows=self.packaging_rows(**{repo: self.packaging_row(repo, "11111111")}))
                self.assert_fails(name, PACKAGING_DOC, "does not give in its Pinned rev cell")

    def test_a_packaging_row_rev_that_differs_after_eight_characters_fails(self):
        self.write_packaging(rows=self.packaging_rows(smithay=self.packaging_row("smithay", SMITHAY_REV[:8] + "0" * 32)))
        self.assert_fails("`smithay`", "does not give in its Pinned rev cell")

    def test_the_pinned_rev_outside_the_pinned_rev_cell_does_not_count(self):
        row = self.packaging_row("wayland-rs", "11111111", why=f"moving to `{WAYLAND_REV[:8]}`")
        self.write_packaging(rows=self.packaging_rows(**{"wayland-rs": row}))
        self.assert_fails("`wayland-backend`", "does not give in its Pinned rev cell")

    def test_a_missing_packaging_row_fails(self):
        self.write_packaging(rows=self.packaging_row("smithay", SMITHAY_REV[:8]))
        self.assert_fails("`wayland-backend`", "has no row for scoot-sh/wayland-rs")

    def test_a_packaging_row_for_an_unpinned_fork_fails(self):
        self.write_packaging(rows=self.packaging_rows() + self.packaging_row("smithay-drm-extras", SMITHAY_REV[:8]))
        self.assert_fails("row for scoot-sh/smithay-drm-extras, which no Cargo.toml pins")

    def test_a_scoot_sh_row_in_another_table_passes(self):
        other = "\n## Building\n\n| Repo | What |\n|---|---|\n| [scoot-sh/scoot](https://github.com/scoot-sh/scoot) | the compositor |\n"
        self.write_packaging(after=other)
        self.assert_passes()

    def test_a_page_with_no_forks_heading_fails(self):
        self.write_packaging()
        self.repo.write(PACKAGING_DOC, self.repo.read(PACKAGING_DOC).replace(PACKAGING_FORKS_HEADING, "## Forks"))
        self.assert_fails("has no row for scoot-sh/smithay", "has no row for scoot-sh/wayland-rs")

    def test_branch_agreement_matrix(self):
        # The link's branch and the named branch, each this fork's
        # dev/forks.md branch or not. Only both matching passes.
        good = "scoot/wayland-rs-fix"
        for link_ok in (True, False):
            for name_ok in (True, False):
                with self.subTest(link_ok=link_ok, name_ok=name_ok):
                    link = good if link_ok else "scoot/old"
                    name = good if name_ok else "scoot/older"
                    row = f"| [scoot-sh/wayland-rs](https://github.com/scoot-sh/wayland-rs/tree/{link}) (`{name}`, on 0.3.17) | `{WAYLAND_REV[:8]}` | caps |\n"
                    self.write_packaging(rows=self.packaging_rows(**{"wayland-rs": row}))
                    if link_ok and name_ok:
                        self.assert_passes()
                    else:
                        result = self.assert_fails("`wayland-backend`", "names or links branch")
                        if not link_ok:
                            self.assertIn("scoot/old,", result.stdout)
                        if not name_ok:
                            self.assertIn("scoot/older,", result.stdout)

    def test_another_forks_branch_in_a_row_fails(self):
        self.write_packaging(rows=self.packaging_rows(**{"wayland-rs": self.packaging_row("wayland-rs", WAYLAND_REV[:8], branch="scoot/smithay-fix")}))
        self.assert_fails("`wayland-backend`", "names or links branch scoot/smithay-fix")

    def test_a_row_naming_no_branch_fails(self):
        row = f"| [scoot-sh/wayland-rs](https://github.com/scoot-sh/wayland-rs) (on 0.3.17) | `{WAYLAND_REV[:8]}` | caps |\n"
        self.write_packaging(rows=self.packaging_rows(**{"wayland-rs": row}))
        self.assert_fails("`wayland-backend`", "names no branch")

    def test_a_stale_config_source_fails(self):
        for repo, name, rev in (("smithay", "`smithay`", SMITHAY_REV), ("wayland-rs", "`wayland-backend`", WAYLAND_REV)):
            with self.subTest(repo=repo):
                self.write_packaging(sources=self.packaging_sources().replace(rev, OTHER))
                self.assert_fails(name, "has no source for", f"scoot-sh/{repo} at rev {OTHER[:8]}, which no Cargo.toml pins")

    def test_a_stale_rev_key_under_the_right_label_fails(self):
        for repo, name, rev in (("smithay", "`smithay`", SMITHAY_REV), ("wayland-rs", "`wayland-backend`", WAYLAND_REV)):
            with self.subTest(repo=repo):
                other = self.packaging_source("wayland-rs" if repo == "smithay" else "smithay", WAYLAND_REV if repo == "smithay" else SMITHAY_REV)
                self.write_packaging(sources=self.packaging_source(repo, rev, rev_key=OTHER) + other)
                result = self.assert_fails(name, f"says rev = '{OTHER[:8]}'", f"at rev {OTHER[:8]}, which no Cargo.toml pins")
                self.assertNotIn("has no source for", result.stdout)

    def test_a_wrong_git_key_under_the_right_label_fails(self):
        for repo, name, rev in (("smithay", "`smithay`", SMITHAY_REV), ("wayland-rs", "`wayland-backend`", WAYLAND_REV)):
            with self.subTest(repo=repo):
                other = self.packaging_source("wayland-rs" if repo == "smithay" else "smithay", WAYLAND_REV if repo == "smithay" else SMITHAY_REV)
                self.write_packaging(sources=self.packaging_source(repo, rev, git=f"https://github.com/Smithay/{repo}") + other)
                self.assert_fails(name, f"says git = 'https://github.com/Smithay/{repo}'")

    def test_a_source_with_no_replace_with_fails(self):
        self.write_packaging(sources=self.packaging_sources().replace('replace-with = "vendored-sources"\n', "", 1))
        self.assert_fails("`smithay`", "has no replace-with")

    def test_replace_with_must_name_a_source_with_a_directory_key(self):
        # The source replace-with names: there or not, and with a directory
        # key or not. Only a source with one passes.
        for exists in (True, False):
            for directory in (True, False):
                with self.subTest(exists=exists, directory=directory):
                    target = '[source.local]\ndirectory = "vendor"\n' if directory else '[source.local]\nregistry = "sparse+https://example.org/"\n'
                    sources = self.packaging_sources().replace('replace-with = "vendored-sources"', 'replace-with = "local"')
                    self.write_packaging(sources=sources + (target if exists else ""))
                    if exists and directory:
                        self.assert_passes()
                    else:
                        for name in ("`smithay`", "`wayland-backend`"):
                            self.assert_fails(name, "says replace-with = 'local', which names no source with a directory key")

    def test_a_directory_source_in_another_example_does_not_count(self):
        sources = self.packaging_sources().replace('replace-with = "vendored-sources"', 'replace-with = "local"')
        self.write_packaging(sources=sources, after='\n```toml\n[source.local]\ndirectory = "vendor"\n```\n')
        self.assert_fails("`smithay`", "says replace-with = 'local', which names no source with a directory key")

    def test_a_replace_with_that_is_not_a_string_fails(self):
        self.write_packaging(sources=self.packaging_sources().replace('replace-with = "vendored-sources"', 'replace-with = ["vendored-sources"]', 1))
        self.assert_fails("`smithay`", "which names no source with a directory key")

    def test_an_empty_directory_key_does_not_count(self):
        self.write_packaging(vendored='[source.vendored-sources]\ndirectory = ""\n')
        self.assert_fails("`smithay`", "says replace-with = 'vendored-sources', which names no source with a directory key", "replaces crates-io with")

    def test_a_deleted_vendored_sources_table_fails(self):
        self.write_packaging(vendored="")
        result = self.assert_fails("`smithay`", "`wayland-backend`", "says replace-with = 'vendored-sources', which names no source with a directory key")
        self.assertIn("replaces crates-io with 'vendored-sources', which names no source with a directory key", result.stdout)

    def test_crates_io_must_be_replaced_with_a_directory_source(self):
        for where, crates_io in (
            ("deleted", ""),
            ("unknown", '[source.crates-io]\nreplace-with = "nope"\n\n'),
            ("not replaced", '[source.crates-io]\n\n'),
        ):
            with self.subTest(where=where):
                self.write_packaging(crates_io=crates_io)
                result = self.assert_fails("replaces crates-io with")
                self.assertNotIn("`smithay`", result.stdout)

    def test_a_stale_label_alone_is_a_leftover_source(self):
        # git and rev keys at the pin, only the label stale: cargo matches
        # on the keys, but the label still names a rev nothing pins.
        stale = self.packaging_source("wayland-rs", OTHER, rev_key=WAYLAND_REV)
        self.write_packaging(sources=self.packaging_sources() + stale)
        result = self.assert_fails(f"scoot-sh/wayland-rs at rev {OTHER[:8]}, which no Cargo.toml pins")
        self.assertNotIn("has no source for", result.stdout)

    def test_a_git_label_with_no_git_key_is_checked(self):
        # A git+ label alone, no git or rev key: still a source, so the
        # stale rev its label names is a leftover.
        bare = f'[source."git+https://github.com/scoot-sh/wayland-rs?rev={OTHER}"]\nreplace-with = "vendored-sources"\n\n'
        self.write_packaging(sources=self.packaging_sources() + bare)
        self.assert_fails(f"scoot-sh/wayland-rs at rev {OTHER[:8]}, which no Cargo.toml pins")

    def test_a_git_source_under_a_plain_label_is_checked(self):
        # Not a git+ label, but a git key: still a source, so a stale rev
        # in it is a leftover.
        plain = f'[source.my-fork]\ngit = "https://github.com/scoot-sh/wayland-rs"\nrev = "{OTHER}"\nreplace-with = "vendored-sources"\n\n'
        self.write_packaging(sources=self.packaging_sources() + plain)
        self.assert_fails(f"scoot-sh/wayland-rs at rev {OTHER[:8]}, which no Cargo.toml pins")

    def test_an_unparsable_config_example_fails(self):
        self.write_packaging(sources=self.packaging_sources() + "[source\n")
        self.assert_fails("not valid TOML")

    def test_a_leftover_config_source_beside_the_pinned_one_fails(self):
        self.write_packaging(sources=self.packaging_sources() + self.packaging_source("wayland-rs", OTHER))
        result = self.assert_fails(f"scoot-sh/wayland-rs at rev {OTHER[:8]}, which no Cargo.toml pins")
        self.assertNotIn("has no source for", result.stdout)


class ConditionalCiJobs(Case):
    """Every CI job but the four that must always run is gated by an `if:`."""

    def test_a_job_with_no_if_fails(self):
        self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", "  lint:\n    needs: changes\n    runs-on: ubuntu-latest\n  ci-ok:").replace("      - linux\n", "      - linux\n      - lint\n"))
        self.assert_fails("`lint` has no `if:`")

    def test_an_if_on_a_step_does_not_gate_the_job(self):
        steps = "  lint:\n    needs: changes\n    steps:\n      - name: x\n        if: always()\n        run: true\n  ci-ok:"
        self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", steps).replace("      - linux\n", "      - linux\n      - lint\n"))
        self.assert_fails("`lint` has no `if:`")

    def test_a_job_header_with_trailing_space_or_a_comment_is_still_that_job(self):
        for tail in ("  ", "  # why"):
            for job in ("linux", "ci-ok"):
                with self.subTest(tail=tail, job=job):
                    self.repo.write(".github/workflows/ci.yml", CI.replace(f"  {job}:\n", f"  {job}:{tail}\n"))
                    self.assert_passes()

    def test_a_job_with_a_decorated_header_is_held_to_the_rules(self):
        for tail in ("  ", "  # why"):
            with self.subTest(tail=tail):
                self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", f"  lint:{tail}\n    needs: changes\n  ci-ok:"))
                self.assert_fails("add `lint` to ci-ok's needs", "`lint` has no `if:`")

    def test_a_comment_at_job_depth_does_not_end_the_job(self):
        self.repo.write(".github/workflows/ci.yml", CI.replace("    if: needs", "  # Why it is gated.\n    if: needs"))
        self.assert_passes()

    def test_the_always_run_jobs_need_no_if(self):
        always = "  repo-rules:\n    runs-on: ubuntu-latest\n  ci-ok:"
        self.repo.write(".github/workflows/ci.yml", CI.replace("  ci-ok:", always).replace("      - linux\n", "      - linux\n      - repo-rules\n"))
        self.assert_passes()


class CommandLine(Case):
    def test_bad_arguments_print_the_usage_and_exit_2(self):
        for args in (["--skip-ci-text", "extra"], ["extra", "--skip-ci-text"], [str(self.repo.root), "extra"],
                     ["--no-such-flag"], [str(self.repo.root / "no-such-dir")]):
            with self.subTest(args=args):
                result = subprocess.run([str(SCRIPT), *args], input="", capture_output=True, text=True)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn("Usage: scripts/check-repo-rules", result.stderr)
                self.assertNotIn("Traceback", result.stderr)


class SkipCiText(unittest.TestCase):
    """`--skip-ci-text` refuses text that would stop GitHub running CI."""

    def check(self, text):
        return subprocess.run([str(SCRIPT), "--skip-ci-text"], input=text, capture_output=True, text=True)

    def test_each_skip_instruction_fails(self):
        for token in SKIP_INSTRUCTIONS + tuple(t.upper() for t in SKIP_INSTRUCTIONS):
            with self.subTest(token=token):
                result = self.check(f"fix(scoot): a title\n\nbody line {token} here\n")
                self.assertEqual(result.returncode, 1, result.stdout)
                self.assertIn("line 3", result.stdout)

    def test_ordinary_text_passes(self):
        for text in ("", "ci(ci): skip the nightly when nothing changed\n\n[skip] [ci] no CI change\n"):
            with self.subTest(text=text):
                result = self.check(text)
                self.assertEqual(result.returncode, 0, result.stdout)

    def test_no_file_here_spells_an_instruction(self):
        for path in (SCRIPT, Path(__file__), SCRIPT.parents[1] / ".github/workflows/ci.yml"):
            text = path.read_text().lower()
            for token in SKIP_INSTRUCTIONS:
                self.assertNotIn(token, text, path)

    def test_ci_feeds_the_pr_title_body_and_commits_to_it_on_pull_requests(self):
        ci = (SCRIPT.parents[1] / ".github/workflows/ci.yml").read_text()
        step = re.search(r"(?ms)^      - name: No skip-CI instruction.*?^        run: \|\n((?:          [^\n]*\n)+)", ci)
        for needle in ("TITLE: ${{ github.event.pull_request.title }}", "BODY: ${{ github.event.pull_request.body }}"):
            self.assertIn(needle, step.group(0))
        script = "".join(line[10:] for line in step.group(1).splitlines(True))
        token = SKIP_INSTRUCTIONS[0]
        with tempfile.TemporaryDirectory() as tmp:
            origin, clone = Path(tmp) / "origin", Path(tmp) / "clone"

            def git(cwd, *args, text=None):
                return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], cwd=cwd,
                                      input=text, check=True, capture_output=True, text=True).stdout.strip()

            def run(oldest, title="feat: a", body="", commits=2):
                """The step on a pull request, as checkout leaves it."""
                base = git(origin, "commit-tree", tree, text=f"old {token}\n")
                head = git(origin, "commit-tree", tree, "-p", base, text=oldest)
                for n in range(commits - 1):
                    head = git(origin, "commit-tree", tree, "-p", head, text=f"commit {n}\n")
                merge = git(origin, "commit-tree", tree, "-p", base, "-p", head, text="merge\n")
                git(origin, "update-ref", "refs/pull/1/merge", merge)
                shutil.rmtree(clone, ignore_errors=True)
                git(tmp, "init", "-q", str(clone))
                git(clone, "remote", "add", "origin", origin.as_uri())
                git(clone, "fetch", "-q", "--depth=2", "origin", "refs/pull/1/merge")
                git(clone, "checkout", "-q", "FETCH_HEAD")
                env = {**os.environ, "GITHUB_EVENT_NAME": "pull_request", "GITHUB_SHA": merge, "TITLE": title, "BODY": body}
                return subprocess.run(["bash", "-eo", "pipefail", "-c", script], cwd=clone, env=env, capture_output=True, text=True)

            origin.mkdir()
            git(origin, "init", "-q")
            git(origin, "config", "uploadpack.allowFilter", "true")
            git(origin, "config", "uploadpack.allowAnySHA1InWant", "true")
            (origin / "scripts").mkdir()
            for name in ("check-repo-rules", "rust_source.py"):
                shutil.copy2(SCRIPT.parent / name, origin / "scripts" / name)
            git(origin, "add", "-A")
            tree = git(origin, "write-tree")
            good = run("first\n", commits=300)
            self.assertEqual(good.returncode, 0, good.stdout + good.stderr)
            self.assertIn("300 commits", good.stdout)
            for what in ({"oldest": f"first {token}\n", "commits": 300}, {"oldest": "a\n", "title": f"feat: {token}"},
                         {"oldest": "a\n", "body": f"x\n{token}\n"}):
                bad = run(**what)
                self.assertEqual(bad.returncode, 1, bad.stdout + bad.stderr)
                self.assertIn("a GitHub skip-CI instruction", bad.stdout)


class LinkedAgentDocs(Case):
    """Every top-level dev/*.md and every .claude/ file is reachable from
    CLAUDE.md, dev/README.md, an agent or a skill. Claude Code lists the
    agents and skills themselves."""

    def setUp(self):
        super().setUp()
        self.repo.write("CLAUDE.md", "See `dev/README.md` and `dev/forks.md`. Roles: `scoot-reviewer`. The `backlog` skill.\n")
        self.repo.write("dev/README.md", "CI's shape ([ci.md](ci.md)).\n")
        self.repo.write("dev/forks.md", "# Forks\n")
        self.repo.write("dev/ci.md", "# CI\n")
        self.repo.write(".claude/agents/scoot-reviewer.md", "Review.\n")
        self.repo.write(".claude/skills/backlog/SKILL.md", "See [queries](queries.md).\n")
        self.repo.write(".claude/skills/backlog/queries.md", "list_issues\n")
        self.repo.write(".claude/settings.json", "{}\n")

    def test_linked_docs_pass(self):
        self.assert_passes()

    def test_an_orphan_dev_doc_fails(self):
        self.repo.write("dev/agent-pitfalls.md", "# Pitfalls\nSee dev/agent-pitfalls.md.\n")
        self.assert_fails("dev/agent-pitfalls.md", "linked")

    def test_a_dev_doc_linked_only_from_elsewhere_fails(self):
        self.repo.write("dev/kache.md", "# kache\n")
        self.repo.write("site/src/content/docs/a.md", "dev/kache.md\n")
        self.assert_fails("dev/kache.md")

    def test_a_nested_dev_doc_needs_no_link(self):
        self.repo.write("dev/benchmarks/run.md", "# A run\n")
        self.assert_passes()

    def test_an_unlinked_file_beside_a_skill_fails(self):
        self.repo.write(".claude/skills/backlog/old-queries.md", "list_issues\n")
        result = self.assert_fails(".claude/skills/backlog/old-queries.md")
        self.assertNotIn("settings.json", result.stdout)

    def test_a_file_linked_only_from_itself_fails(self):
        self.repo.write(".claude/skills/backlog/notes.md", "See [notes](notes.md).\n")
        self.assert_fails(".claude/skills/backlog/notes.md")

    def test_skills_and_agents_need_no_link(self):
        self.repo.write(".claude/skills/release/SKILL.md", "Release.\n")
        self.repo.write(".claude/agents/scoot-implementer.md", "Implement.\n")
        self.assert_passes()


class CitedNamesExist(Case):
    """Paths, skills, agents and tests that CLAUDE.md, .claude/ and the dev
    docs holding agent rules cite exist."""

    def setUp(self):
        super().setUp()
        self.repo.write("scripts/smoke-test.sh", "#!/bin/sh\n")
        self.repo.write("crates/scoot/src/config/tests.rs", "fn an_unwritable_parent_is_a_loud_refusal() {}\n")
        self.repo.write("crates/scootbar/fuzz/Cargo.lock", "\n")
        self.repo.write(".claude/agents/scoot-reviewer.md", "Read `CLAUDE.md`.\n")
        self.repo.write(".claude/skills/backlog/SKILL.md", "Cite by URL.\n")
        self.repo.write("CLAUDE.md", (
            "Run `scripts/smoke-test.sh` and `crates/*/fuzz/Cargo.lock`, see `crates/scoot/src/`.\n"
            "As `config::tests::an_unwritable_parent_is_a_loud_refusal` does.\n"
            "The `backlog` skill; `scoot-reviewer`; `scoot-core`; `.claude/agents/scoot-reviewer.md`.\n"
            "Skip `~/.cargo/git/checkouts/smithay-*/<rev>`, `/mnt/scoot`, `https://linear.app/x/y`, `.#docs-site`, `$HOME/x`.\n"
            "```sh\ntarget/debug/scoot --headless\n```\n"
        ))

    def test_cited_names_that_exist_pass(self):
        self.assert_passes()

    def test_a_missing_path_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "Run `scripts/gone.sh`.\n")
        self.assert_fails("CLAUDE.md:8: `scripts/gone.sh`")

    def test_a_name_missing_from_a_dev_doc_with_agent_rules_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "See `dev/README.md` and `dev/agent-pitfalls.md`.\n")
        for doc in ("dev/README.md", "dev/agent-pitfalls.md"):
            self.repo.write(doc, "Run `scripts/smoke-test.sh`.\n")
        self.assert_passes()
        for doc in ("dev/README.md", "dev/agent-pitfalls.md"):
            with self.subTest(doc=doc):
                self.repo.write(doc, "Run `scripts/gone.sh`.\nAs `config::tests::a_renamed_away_test` does.\n")
                self.assert_fails(f"{doc}:1: `scripts/gone.sh`", f"{doc}:2: `config::tests::a_renamed_away_test`")
                self.repo.write(doc, "Run `scripts/smoke-test.sh`.\n")

    def test_a_nix_build_output_or_a_bare_relative_directory_passes(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "Run `./result/bin/scoot` or `result/bin/scoot` from `./` or `../`.\n")
        self.assert_passes()

    def test_a_missing_link_target_fails(self):
        self.repo.write(".claude/agents/scoot-reviewer.md", "Read [the forks](../../dev/gone.md).\n")
        self.assert_fails(".claude/agents/scoot-reviewer.md:1: `../../dev/gone.md`")

    def test_a_relative_link_that_resolves_passes(self):
        self.repo.write(".claude/agents/scoot-reviewer.md", "Read [smoke](../../scripts/smoke-test.sh).\n")
        self.assert_passes()

    def test_a_glob_that_matches_nothing_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "And `crates/*/fuzz/Cargo.toml`.\n")
        self.assert_fails("`crates/*/fuzz/Cargo.toml`")

    def test_a_missing_test_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "As `config::tests::a_renamed_away_test` does.\n")
        self.assert_fails("`config::tests::a_renamed_away_test`")

    def test_a_missing_skill_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "The `ghost` skill covers it.\n")
        self.assert_fails("`ghost`", "skill")

    def test_a_plugin_skill_is_not_checked(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "The `yackey:factory` skill.\n")
        self.assert_passes()

    def test_a_missing_role_fails(self):
        self.repo.write(".claude/agents/scoot-reviewer.md", "Then brief a `scoot-tester`.\n")
        self.assert_fails(".claude/agents/scoot-reviewer.md:1: `scoot-tester`")

    def test_a_path_in_a_fence_is_not_checked(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "```sh\nrun `scripts/gone.sh` and [it](scripts/gone.sh)\n```\n")
        self.assert_passes()

    def test_slashed_text_that_is_not_a_repo_path_passes(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + (
            "Use `scoot-sh/scoot`, `and/or`, `origin/main`, `refs/heads/main`, "
            "`target/debug/scoot`, `github.com/scoot-sh/smithay`, `iso/target`, `code/scoot`.\n"))
        self.assert_passes()

    def test_a_missing_path_under_a_real_top_level_directory_still_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "See `scripts/no-such-script` and `crates/scoot/src/gone.rs`.\n")
        self.assert_fails("`scripts/no-such-script`", "`crates/scoot/src/gone.rs`")

    def test_a_missing_relative_path_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "See `./scripts/no-such-script` and `../dev/nothere.md`.\n")
        self.repo.write(".claude/skills/backlog/SKILL.md", "See `./queries-gone.md` and `../backlog/gone.md`.\n")
        self.assert_fails(
            "CLAUDE.md:8: `./scripts/no-such-script`", "CLAUDE.md:8: `../dev/nothere.md`",
            ".claude/skills/backlog/SKILL.md:1: `./queries-gone.md`",
            ".claude/skills/backlog/SKILL.md:1: `../backlog/gone.md`",
        )

    def test_another_repos_paths_in_the_release_skill_pass(self):
        self.repo.write(".claude/skills/release/SKILL.md", "Pins vX.Y.Z (`iso/target`, `tests/patch_consistency.py`, `ci/bump-scoot-vX.Y.Z`).\n")
        self.assert_passes()

    def test_a_path_relative_to_the_citing_doc_passes(self):
        self.repo.write(".claude/skills/backlog/queries.md", "list_issues\n")
        self.repo.write(".claude/skills/backlog/SKILL.md", "See `./queries.md` and `../backlog/queries.md`.\n")
        self.assert_passes()


class DocsBuildPlatforms(Case):
    """The docs site and the lab build only on x86_64-linux: the pnpm deps
    hash differs elsewhere."""

    def test_a_renamed_or_deleted_pin_file_fails(self):
        for pin, _ in PINS:
            with self.subTest(pin=pin):
                text = self.repo.read(pin)
                subprocess.run(["git", "rm", "-qf", pin], cwd=self.repo.root, check=True)
                self.assert_fails(f"{pin}: not found", "x86_64-linux")
                self.repo.write(pin, text)

    def test_both_declaring_x86_64_linux_pass(self):
        self.assert_passes()

    def test_declaring_darwin_or_no_platform_fails(self):
        for pin, lockfile in PINS:
            for platforms in ("  meta.platforms = lib.platforms.linux ++ lib.platforms.darwin;\n", ""):
                with self.subTest(pin=pin, platforms=platforms):
                    lock_text = self.repo.read(lockfile)
                    text = pin_file(sha256(lock_text)).replace('  meta.platforms = [ "x86_64-linux" ];\n', platforms)
                    self.repo.write(pin, text)
                    self.assert_fails(pin, "x86_64-linux")
                    self.repo.write(pin, pin_file(sha256(lock_text)))


class HomePathForms(Case):
    """The home-path rule's other spellings of a real home directory."""

    def test_other_spellings_of_a_home_directory_fail(self):
        for path in ("file://localhost/home/" + MADE_UP + "/a.png", "file:////home/" + MADE_UP + "/a",
                     "/mnt/c/Users/" + MADE_UP + "/x", "C:\\Users\\" + MADE_UP + "\\x", "C:\\\\Users\\\\" + MADE_UP,
                     "/data/home/" + MADE_UP + "/x", "/etc/profiles/per-user/" + MADE_UP + "/bin/fuzzel"):
            with self.subTest(path=path):
                self.repo.write("dev/run.log", path + "\n")
                self.assert_fails("dev/run.log:1: a home directory")

    def test_generic_and_variable_forms_pass(self):
        self.repo.write("dev/run.log", "/etc/profiles/per-user/user/bin/fuzzel\n/etc/profiles/per-user/$user/bin\nfile://localhost/tmp/r\nC:\\Users\\user\\x\n")
        self.assert_passes()


if __name__ == "__main__":
    unittest.main()
