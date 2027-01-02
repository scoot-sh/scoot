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
import sys
import tempfile
import unittest
from pathlib import Path

import parallel_tests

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

CORE_PACKAGE = """/// Platform-independent window management state and layout for scoot
Package {
    name: "scoot_core"
    deps: [Dep { name: "scoot_common", source: .Path { path: "../scoot-common" } }]
    test_deps: [Dep { name: "verify", source: .Blood }]
}
"""


LAB_LOCK = "lockfileVersion: '9.0'\npackages:\n  vite@8.0.0: {}\n"
OLD_HASH = "sha256-k/ju9Gf6S2I2jWzuRUi5hbRpXQe+6hOab1mz/mGskgs="
NEW_HASH = "sha256-iV3rC7sRag7tZWJKGCUH5NDAleVH2ww/46uyoEaHA44="
# The pnpmDeps pin and the lockfile it vendors.
PINS = (("nix/design-lab.nix", "lab/pnpm-lock.yaml"),)
DOCS_SITE = '{\n  meta.platforms = [ "x86_64-linux" ];\n}\n'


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
        self.write("src/scoot/paint.blood", "/// Paint the color.\nfn paint_color() {}\n")
        self.write("lab/pnpm-lock.yaml", LAB_LOCK)
        self.write("nix/docs-site.nix", DOCS_SITE)
        self.write("nix/design-lab.nix", pin_file(sha256(LAB_LOCK)))
        self.write("src/scoot-core/package.blood", CORE_PACKAGE)
        self.write("src/scoot-core/layout.blood", "/// Layout state: no Wayland, no I/O.\npub fn wide() -> i32 { 1 }\n")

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
                self.repo.write("src/scoot/desk_tests.blood", f'test "a" {{\n    let path = "{name}"\n')
                self.assert_fails("src/scoot/desk_tests.blood:2: a made-up name")

    def test_a_blood_test_with_a_folder_of_its_own_passes(self):
        self.repo.write("src/scoot/desk_tests.blood", 'let d = "${std.r#test.TempDir.keep(t)}/s"\nlet x = "/tmp/.X${n}-lock"\nlet p = "/tmp/a"\n')
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_what_blood_took_from_others_is_credited(self):
        mit = "<protocol><copyright>\n  Copyright 2024 A\n  Permission is hereby granted,\n  free of charge, to\n</copyright></protocol>\n"
        self.repo.write("src/a/x/new.xml", mit)
        self.assert_fails("src/a/x/new.xml: whose work is this?")
        self.repo.write("NOTICE", "src/a/x/ holds protocols.\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)
        for text in ("<protocol/>\n", mit.replace("free of charge, to", "under the GPL")):
            self.repo.write("src/a/x/new.xml", text)
            self.assert_fails("src/a/x/new.xml: no <copyright>")
        self.repo.write("src/a/x/new.xml", mit)
        self.repo.write("src/a/icon.SVG", "<svg/>\n")
        self.assert_fails("src/a/icon.SVG: whose work is this?")

    def test_british_spelling_in_code_fails(self):
        self.repo.write("src/scoot/paint.blood", f"// the background {BRITISH}\n")
        self.assert_fails("src/scoot/paint.blood:1")

    def test_a_capitalized_british_spelling_fails(self):
        for word in (BRITISH.capitalize(), BRITISH.upper()):
            with self.subTest(word=word):
                self.repo.write("src/scoot/paint.blood", f"fn a() {{}}\n// {word} of the bar\n")
                self.assert_fails("src/scoot/paint.blood:2")

    def test_british_spelling_in_a_test_fails_too(self):
        self.repo.write("src/scoot/paint_tests.blood", f'parse("{BRITISH} = 1");\n')
        self.assert_fails("src/scoot/paint_tests.blood:1")

    def test_british_spelling_in_a_lockfile_is_allowed(self):
        locked = f"  '@img/{BRITISH}@1.1.0': {{}}\n"
        self.repo.write("lab/pnpm-lock.yaml", locked)
        self.repo.write("nix/design-lab.nix", pin_file(sha256(locked)))
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_a_file_named_after_a_pr_fails(self):
        self.repo.write("src/scootbg/fixtures/pr317-row-fit", "x")
        self.assert_fails("pr317-row-fit")

    def test_a_page_or_a_file_at_the_root_named_after_a_pr_fails(self):
        for path in ("docs/PR-317.md", "docs/scootbg/pr317.md"):
            with self.subTest(path=path):
                self.repo.write(path, "x\n")
                self.assert_fails(f"{path}: name it for what it holds")

    def test_a_file_in_the_folder_of_before_the_move_fails(self):
        for path in ("blood/newpkg/package.blood", "blood/bench/new.sh", "blood/NEW.md", "blood/workspace.blood"):
            with self.subTest(path=path):
                self.repo.write(path, "x\n")
                self.assert_fails(f"{path}: blood/ is gone")
        self.assert_fails("a package goes to src/, blood/bench/ is bench/, blood/*.md is docs/")

    def test_a_name_that_only_begins_like_that_folder_passes(self):
        self.repo.write("bloodtest.rules", "x\n")
        self.repo.write("scripts/blood/a", "x\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_a_bench_run_named_after_a_pr_fails(self):
        self.repo.write("dev/benches/scootbar/m4-asahi-clock-pr367/table.md", "| row |\n")
        self.assert_fails("m4-asahi-clock-pr367")

    def test_a_bench_run_named_for_what_it_measured_passes(self):
        self.repo.write("dev/benches/scootbar/m4-asahi-clock-agent-interface/table.md", "| row |\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_a_function_named_after_an_issue_fails(self):
        self.repo.write("src/scoot/a.blood", "/// A leak.\nfn yac_885_timeline_leak() {}\n")
        self.assert_fails("src/scoot/a.blood:2: `yac_885_timeline_leak`")

    def test_a_number_that_is_not_an_issue_is_allowed(self):
        self.repo.write("src/scoot/a.blood", "fn a_hard_limit_of_1024_changes_nothing() {}\nfn approve_2() {}\n")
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
                            ("writeShellApplication { text = ''", True), ("stdenv.mkDerivation { preCheck = ''", True),
                            ("a.overrideAttrs (old: { postPatch = ''", True),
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


    def test_notice_crediting_a_docs_site_image_under_the_unsplash_license_fails(self):
        self.repo.write("NOTICE", "Intro.\n\nThe lock screen (site/static/images/lock.png) shows a photo\nunder the Unsplash License (https://unsplash.com/license).\n")
        self.assert_fails("NOTICE: site/static/images/lock.png")

    def test_notice_crediting_a_lab_image_under_the_unsplash_license_fails(self):
        self.repo.write("NOTICE", "lab/src/scene/clients/covers/record-x.webp: a photo\nfree to use under the Unsplash License.\n")
        self.assert_fails("NOTICE: lab/src/scene/clients/covers/record-x.webp")

    def test_notice_crediting_a_cc0_photo_from_unsplash_passes(self):
        self.repo.write("NOTICE", "- looks/linen/wallpaper*.webp and site/static/images/linen-preview.webp:\n  published on Unsplash in 2016 under CC0 1.0.\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_notice_crediting_an_add_on_under_the_unsplash_license_passes(self):
        self.repo.write("NOTICE", "addons/looks/evergreen/wallpaper.webp is under the Unsplash License.\n\nsite/static/images/x.png is MIT.\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_notice_crediting_site_screenshots_of_an_add_on_look_under_the_unsplash_license_passes(self):
        self.repo.write("addons/looks/evergreen/look.toml", 'name = "evergreen"\n')
        self.repo.write("NOTICE", "Two screenshots show the evergreen add-on look (addons/looks/evergreen/):\nsite/static/looks/evergreen-480.webp and\nsite/static/images/evergreen-preview.webp, under the Unsplash License.\n")
        self.assertEqual(self.repo.check().returncode, 0, self.repo.check().stdout)

    def test_notice_screenshot_named_after_an_add_on_that_does_not_exist_fails(self):
        self.repo.write("NOTICE", "site/static/images/evergreen-preview.webp shows a photo (addons/looks/evergreen/)\nunder the Unsplash License.\n")
        self.assert_fails("NOTICE: site/static/images/evergreen-preview.webp")

    def test_notice_paragraph_mixing_an_add_on_and_another_site_file_fails_for_the_other_file(self):
        self.repo.write("addons/looks/evergreen/look.toml", 'name = "evergreen"\n')
        self.repo.write("NOTICE", "The evergreen add-on (addons/looks/evergreen/) and the lock screen\n(site/static/images/idle-lock-screen.png, music-desk) show photos under the Unsplash License.\n")
        self.assert_fails("NOTICE: site/static/images/idle-lock-screen.png")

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
        self.repo.write("NOTICE", "site/static/images/moon.png shows moonrise under the Unsplash License; it is not in addons/looks/.\n")
        self.assert_fails("NOTICE: site/static/images/moon.png")

    def test_notice_unsplash_licence_spelled_with_a_c_fails(self):
        self.repo.write("NOTICE", "site/static/images/lock.png shows a photo under the Unsplash Licence.\n")
        self.assert_fails("NOTICE: site/static/images/lock.png")

    def test_notice_unsplash_license_hyphenated_fails(self):
        self.repo.write("NOTICE", "site/static/images/lock.png shows an Unsplash-License photo.\n")
        self.assert_fails("NOTICE: site/static/images/lock.png")

    def test_notice_unsplash_license_named_only_by_its_url_fails(self):
        self.repo.write("NOTICE", "site/static/images/lock.png shows a photo (https://unsplash.com/license).\n")
        self.assert_fails("NOTICE: site/static/images/lock.png")

    def test_notice_site_path_written_with_a_leading_dot_slash_fails(self):
        self.repo.write("NOTICE", "./site/static/images/lock.png shows a photo under the Unsplash License.\n")
        self.assert_fails("NOTICE: site/static/images/lock.png")

    def assert_passes(self):
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)


    # The one allowlisted function, which pins the hazard itself.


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
        self.repo.write("src/scootbg/a_tests.blood", 'image = "file:///home/' + MADE_UP + '/a.png"\n')
        self.assert_fails("src/scootbg/a_tests.blood:1: a home directory")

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
        self.repo.write("src/scoot/paths.blood", "\n".join(lines) + "\n")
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

    def test_a_lab_lockfile_changed_without_a_re_pin_fails_naming_the_script(self):
        self.repo.write("lab/pnpm-lock.yaml", LAB_LOCK + "  vite@8.0.1: {}\n")
        self.assert_fails_with("nix/design-lab.nix", "lab/pnpm-lock.yaml", "scripts/update-pnpm-deps-hash")

    def test_a_pin_with_no_lockfile_record_fails(self):
        self.repo.write("nix/design-lab.nix", pin_file(None))
        self.assert_fails_with("nix/design-lab.nix", "scripts/update-pnpm-deps-hash")

    def test_a_record_that_is_not_directly_above_the_pin_fails(self):
        moved = pin_file(None).replace("{ fetchPnpmDeps }:\n", f"# pnpm-lock sha256: {sha256(LAB_LOCK)}\n{{ fetchPnpmDeps }}:\n")
        self.repo.write("nix/design-lab.nix", moved)
        self.assert_fails_with("nix/design-lab.nix", "scripts/update-pnpm-deps-hash")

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

    def test_re_pinning_after_the_lockfile_changes_records_it_and_the_rules_pass(self):
        lab = LAB_LOCK + "  vite@8.0.1: {}\n"
        self.repo.write("lab/pnpm-lock.yaml", lab)
        result = self.repo.re_pin(NEW_HASH)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.repo.read("nix/design-lab.nix"), pin_file(sha256(lab), NEW_HASH))
        result = self.repo.check()
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_re_pinning_a_pin_with_no_record_adds_exactly_one(self):
        self.repo.write("nix/design-lab.nix", pin_file(None))
        result = self.repo.re_pin(OLD_HASH)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.repo.read("nix/design-lab.nix"), pin_file(sha256(LAB_LOCK)))

    def test_re_pinning_up_to_date_pin_changes_no_byte(self):
        before = self.pins()
        result = self.repo.re_pin(OLD_HASH)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.pins(), before)

    def test_a_failed_build_leaves_the_pin_and_its_record_as_they_were(self):
        self.repo.write("lab/pnpm-lock.yaml", LAB_LOCK + "  vite@8.0.1: {}\n")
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
PACKAGING_DOC = "site/content/docs/reference/packaging.md"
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

    def test_help_text_saying_window_manager_fails(self):
        for path in ("src/scoot/help.blood", "src/scootbar/help_pages.blood"):
            with self.subTest(path=path):
                self.repo.write(path, 'pub let HELP = "scoot: a scrolling\nwindow manager for Wayland\n"\n')
                self.assert_fails(f"{path}:2")
                (self.repo.root / path).unlink()
                subprocess.run(["git", "rm", "-q", "--cached", path], cwd=self.repo.root, check=True)

    def test_scoot_core_window_management_passes(self):
        self.repo.write("README.md", "scoot-core holds the window management state.\n")
        self.assert_passes()

    def test_an_x11_window_manager_in_a_comment_or_a_log_line_passes(self):
        self.repo.write("src/scoot/help.blood", "// XWayland's window manager attaches at READY.\nfn a() {}\n")
        self.repo.write("src/scoot-xwm/manage.blood", "/// The window manager's own window.\n")
        self.repo.write("src/scoot/help_tests.blood", 'assert !help.contains("window manager")\n')
        self.assert_passes()


class RetiredBakeNames(Case):
    """No doc, workflow or lab file names the retired wallpaper bake."""

    def test_a_name_of_the_bake_fails_wherever_it_is_looked_for(self):
        for path, name in (("docs/nix.md", "verify-bakes"), ("docs/look.toml", "wallpaper.bake.json"),
                           ("site/content/docs/looks/index.md", "wallpapers.cjs"),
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
        for path in ("src/scootnotify/markup_tests.blood", "lab/src/tokens/lab-ext.ts", "lab/tests/engine.test.ts", "scripts/check-x", "nix/modules/x.nix",
                     "bench/plants", "docs/PORT.md", "docs/scootbg/README.md", "workspace.blood", "package.lock"):
            with self.subTest(path=path):
                self.repo.write(path, f"// {ISSUE_KEY}: CR, VT and FF end a line.\n")
                self.assert_fails(f"{path}:1", "Linear URL")
                (self.repo.root / path).unlink()
                subprocess.run(["git", "rm", "-q", "--cached", path], cwd=self.repo.root, check=True)

    def test_an_issue_key_inside_a_linear_url_passes(self):
        self.repo.write("src/scoot/a.blood", f"// See https://linear.app/yackey-labs/issue/{ISSUE_KEY}/line-breaks.\n")
        self.assert_passes()

    def test_a_bare_issue_key_outside_the_code_trees_passes(self):
        self.repo.write("dev/benchmarks/notes.md", f"{ISSUE_KEY} landed.\n")
        self.repo.write("site/content/docs/a.md", f"{ISSUE_KEY}\n")
        self.assert_passes()

    def test_pr_history_in_a_comment_only_warns(self):
        self.repo.write("src/scoot-core/layout.blood", "// PR #243's re-review: 142 ms at n = 1000.\n")
        result = self.assert_passes()
        self.assertIn("warning", result.stdout + result.stderr)
        self.assertIn("src/scoot-core/layout.blood:1", result.stdout + result.stderr)


class CorePlatformIndependence(Case):
    """scoot-core takes events and actions in and gives an arrangement out:
    no other package, no I/O, no Wayland."""

    def test_a_new_dependency_fails(self):
        self.repo.write("src/scoot-core/package.blood", CORE_PACKAGE.replace(
            'deps: [Dep { name: "scoot_common"', 'deps: [Dep { name: "scootkit", source: .Path { path: "../scootkit" } },\n        Dep { name: "scoot_common"', 1))
        self.assert_fails("src/scoot-core/package.blood: `scootkit` is a dependency")

    def test_a_dependency_of_the_tests_passes(self):
        self.repo.write("src/scoot-core/package.blood", CORE_PACKAGE.replace('"verify"', '"scoot_prove"'))
        self.assert_passes()

    def test_c_functions_fail(self):
        self.repo.write("src/scoot-core/package.blood", CORE_PACKAGE.replace("    deps:", '    ffi: Ffi { symbols: ["send"] }\n    deps:', 1))
        self.assert_fails("`ffi`")

    def test_the_outside_world_in_core_code_fails(self):
        for use in ("std.os.getpid()", "std.sys.Fs.read_text(p)?", "std.ffi.CStr.of(p)", "f() needs { std.sys.Clock }"):
            with self.subTest(use=use):
                self.repo.write("src/scoot-core/layout.blood", f"/// A.\nfn a() {{\n    {use}\n}}\n")
                self.assert_fails("src/scoot-core/layout.blood:3")

    def test_the_same_in_tests_a_comment_or_the_replay_program_passes(self):
        self.repo.write("src/scoot-core/replay_tests.blood", "let a = std.sys.Fs.read_text(p)?\n")
        self.repo.write("src/scoot-core/replay.blood", "let a = std.os.args()\n")
        self.repo.write("src/scoot-core/layout.blood", "// std.os would be I/O.\nlet a = std.num.max(1, 2)\n")
        self.repo.write("src/scoot/main.blood", "let a = system.args()\n")
        self.assert_passes()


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
            for name in ("check-repo-rules",):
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
        self.repo.write("site/content/docs/a.md", "dev/kache.md\n")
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
    """Paths, skills and agents that CLAUDE.md, .claude/ and the dev
    docs holding agent rules cite exist."""

    def setUp(self):
        super().setUp()
        self.repo.write("scripts/smoke-test.sh", "#!/bin/sh\n")
        self.repo.write("src/scootbar/package.lock", "\n")
        self.repo.write(".claude/agents/scoot-reviewer.md", "Read `CLAUDE.md`.\n")
        self.repo.write(".claude/skills/backlog/SKILL.md", "Cite by URL.\n")
        self.repo.write("CLAUDE.md", (
            "Run `scripts/smoke-test.sh` and `src/*/package.lock`, see `src/scoot/`.\n"
            "The `backlog` skill; `scoot-reviewer`; `scoot-core`; `.claude/agents/scoot-reviewer.md`.\n"
            "Skip `~/.cache/blood/<rev>`, `/mnt/scoot`, `https://linear.app/x/y`, `.#docs-site`, `$HOME/x`.\n"
            "```sh\nresult/bin/scoot --headless\n```\n"
        ))

    def test_cited_names_that_exist_pass(self):
        self.assert_passes()

    def test_a_missing_path_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "Run `scripts/gone.sh`.\n")
        self.assert_fails("CLAUDE.md:7: `scripts/gone.sh`")

    def test_a_name_missing_from_a_dev_doc_with_agent_rules_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "See `dev/README.md` and `dev/agent-pitfalls.md`.\n")
        for doc in ("dev/README.md", "dev/agent-pitfalls.md"):
            self.repo.write(doc, "Run `scripts/smoke-test.sh`.\n")
        self.assert_passes()
        for doc in ("dev/README.md", "dev/agent-pitfalls.md"):
            with self.subTest(doc=doc):
                self.repo.write(doc, "Run `scripts/gone.sh`.\n")
                self.assert_fails(f"{doc}:1: `scripts/gone.sh`")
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
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "And `src/*/fuzz.toml`.\n")
        self.assert_fails("`src/*/fuzz.toml`")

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
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "See `scripts/no-such-script` and `src/scoot/gone.blood`.\n")
        self.assert_fails("`scripts/no-such-script`", "`src/scoot/gone.blood`")

    def test_a_missing_relative_path_fails(self):
        self.repo.write("CLAUDE.md", self.repo.read("CLAUDE.md") + "See `./scripts/no-such-script` and `../dev/nothere.md`.\n")
        self.repo.write(".claude/skills/backlog/SKILL.md", "See `./queries-gone.md` and `../backlog/gone.md`.\n")
        self.assert_fails(
            "CLAUDE.md:7: `./scripts/no-such-script`", "CLAUDE.md:7: `../dev/nothere.md`",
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


class SystemCalls(Case):
    """What differs between systems is asked of src/scoot-system alone."""

    def test_each_kind_elsewhere_fails(self):
        for use in ("std.os.unix_connect(p)?", "std.os.lock_file(p)?", "std.os.list_dir(p)?", "std.os.args()", "std.sys.Fs.symlink(a, b)?", 'start(["/proc/self/exe"])'):
            with self.subTest(use=use):
                self.repo.write("src/scootbar/a.blood", f"/// A.\nfn a() {{\n    {use}\n}}\n")
                self.assert_fails("src/scootbar/a.blood:3")

    def test_the_same_in_that_package_a_test_or_a_comment_passes(self):
        use = "std.os.unix_connect(p)?\n"
        for path in ("src/scoot-system/sockets.blood", "src/scootbar/a_tests.blood", "src/scootbar/pretend_host.blood"):
            self.repo.write(path, use)
        self.repo.write("src/scootbar/a.blood", "// std.os.args() would not do.\nlet a = std.os.env(\"HOME\")\n")
        self.assert_passes()


class DocsBuildPlatforms(Case):
    """The docs site and the lab build only on x86_64-linux: the lab's pnpm
    deps hash differs elsewhere."""

    FILES = ("nix/docs-site.nix", "nix/design-lab.nix")

    def test_a_renamed_or_deleted_pin_file_fails(self):
        for pin in self.FILES:
            with self.subTest(pin=pin):
                text = self.repo.read(pin)
                subprocess.run(["git", "rm", "-qf", pin], cwd=self.repo.root, check=True)
                self.assert_fails(f"{pin}: not found", "x86_64-linux")
                self.repo.write(pin, text)

    def test_both_declaring_x86_64_linux_pass(self):
        self.assert_passes()

    def test_declaring_darwin_or_no_platform_fails(self):
        for pin in self.FILES:
            before = self.repo.read(pin)
            for platforms in ("  meta.platforms = lib.platforms.linux ++ lib.platforms.darwin;\n", ""):
                with self.subTest(pin=pin, platforms=platforms):
                    text = before.replace('  meta.platforms = [ "x86_64-linux" ];\n', platforms)
                    self.repo.write(pin, text)
                    self.assert_fails(pin, "x86_64-linux")
                    self.repo.write(pin, before)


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
    sys.exit(parallel_tests.main(__file__))
