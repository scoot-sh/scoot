#!/usr/bin/env python3
"""Table-driven test for ci.yml's classify case block: filters cannot rot.

Runs the actual `case` block extracted from .github/workflows/ci.yml over a
broad path sample and asserts the expected job set per path. The expectations
encode what each job reads (see scripts/check-ci-filters.py for the
derivation): a change to shared code runs the jobs that read it and nothing
more; unknown paths fail open (everything true); docs-only paths run
nothing.

Run: python3 scripts/test_check_ci_filters.py [repo-root]
"""
import fnmatch
import importlib.machinery
import importlib.util
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import parallel_tests


def repo_root():
    # argv[1] is an optional repo root for both runner and unittest paths.
    for arg in sys.argv[1:]:
        p = Path(arg)
        if p.is_dir() and (p / ".github/workflows/ci.yml").exists():
            return p.resolve()
    return Path(__file__).resolve().parents[1]


ROOT = repo_root()


def _load_checker():
    spec = importlib.util.spec_from_file_location(
        "check_ci_filters", Path(__file__).resolve().parent / "check-ci-filters.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


cf = _load_checker()
CI_YML = (ROOT / ".github/workflows/ci.yml").read_text()

# Every classify variable, from the changes job's outputs: a new output is
# in every "runs nothing" assertion below without an edit here.
JOBS = [v for v in dict.fromkeys(cf.classify_outputs(CI_YML).values())]


def classify(paths):
    """The variables after the real case block sees `paths` in one change."""
    got = {v: "false" for v in JOBS}
    for flags in cf.run_classify(CI_YML, paths).values():
        for v, value in flags.items():
            if value == "true":
                got[v] = "true"
    return got

# Path -> the jobs that must be true (subset assertion: extra true is
# fail-open and allowed, missing true is an under-trigger bug). An empty set
# means every job false.
EVERYTHING = set(JOBS)
CASES = {
    # the programs
    "src/scoot/main.blood": {"blood"},
    "src/scootbar/config.blood": {"blood", "lab"},
    "src/scootui/draw/measure.blood": {"blood", "lab", "docs_site"},
    "src/scoot-look/render_tests.blood": {"blood", "lab"},
    "package.lock": {"blood", "blood_tools", "lab"},
    "scripts/ci-programs": {"nix_flake", "blood_ship", "blood_distro"},
    ".github/actions/programs/action.yml": {"nix_flake", "blood_ship", "blood_distro"},
    "src/link.sh": {"blood", "blood_ship"},
    "bench/package/package.sh": {"blood", "blood_ship"},
    "src/scoot-cursor/mocu/README.md": {"blood", "greeter_vm", "nix_flake"},
    "docs/ARCHITECTURE.md": set(),
    "scripts/blood-trim": {"blood", "blood_tools", "nix_flake"},
    # shared roots and infra: fail open
    "flake.nix": EVERYTHING,
    "flake.lock": EVERYTHING,
    ".github/workflows/ci.yml": EVERYTHING,
    ".github/workflows/nix-build.yml": EVERYTHING,
    "nix/dev-shell.nix": EVERYTHING,
    "nix/lib/look-shipped.nix": EVERYTHING,
    "nix/scootlock-vm-test.nix": EVERYTHING,
    "vm/compositor-deps.nix": EVERYTHING,
    "a/path/nobody/knows": EVERYTHING,
    # owned elsewhere: nothing here
    # the tour poster's caption, which the promo job checks
    "README.md": {"promo"},
    "docs/scootbar/README.md": set(),
    "dev/ci.md": set(),
    "site/content/docs/scoot/index.md": {"docs_site"},
    # what a check asks the finished programs about
    "site/cli-help/scootbar.txt": {"docs_site", "blood_ship"},
    "site/config-keys/look.toml.txt": {"docs_site", "blood_ship"},
    "site/config-keys/lock.toml.txt": {"docs_site", "blood", "blood_ship"},
    "docs/examples/look-targets/README.md": {"greeter_vm", "nix_flake", "blood_ship"},
    "scripts/check-site-copy": {"blood_ship"},
    "scripts/smoke-test.sh": {"blood_ship"},
    "addons/looks/evergreen/look.toml": {"lab", "docs_site", "nix_flake", "blood_ship"},
    "packaging/arch/scoot/PKGBUILD": {"blood_ship"},
    "packaging/deb/scoot.desktop": {"blood", "blood_ship"},
    "packaging/rpm/scoot.spec": {"blood_ship"},
    "packaging/scootgreet/fill-scripts": {"blood_ship"},
    "scripts/release-pr": set(),
    "scripts/blood-sbom": set(),
    # read at flake evaluation by the shipped-looks agreement check, and by
    # the design lab, whose bundle the docs site serves at /lab/
    # (nix/design-lab.nix): what the bundle is built from runs docs_site too
    "docs/examples/afterglow/scoot.toml": {"lab", "docs_site", "nix_flake", "greeter_vm"},
    "docs/examples/afterglow/bar.toml": {"lab", "docs_site", "nix_flake", "greeter_vm"},
    "docs/examples/afterglow/foot.ini": {"lab", "docs_site", "nix_flake", "greeter_vm"},
    "docs/examples/afterglow/launch.toml": {"lab", "docs_site", "nix_flake", "greeter_vm"},
    "docs/examples/afterglow/notify.toml": {"lab", "docs_site", "nix_flake", "greeter_vm"},
    "lab/src/state.ts": {"lab", "docs_site"},
    "lab/package.json": {"lab", "lab_gl", "docs_site"},
    "lab/README.md": set(),
    "lab/tests/bundle.test.ts": {"lab"},
    "lab/scripts/foo.mjs": {"lab"},
    "lab/scripts/check-bundle.mjs": {"lab", "docs_site"},
    # cases that the programs' tests read as well
    "lab/tests/fixtures/minimap-plan.json": {"lab", "blood"},
    "lab/tests/fixtures/from-image/cases.json": {"lab", "blood"},
    # lab assets and their manifest: the lab job's check-assets step, and
    # the /lab/ bundle imports them
    "lab/assets/manifest.json": {"lab", "lab_gl", "docs_site"},
    "lab/assets/kenney-rock-03.glb": {"lab", "lab_gl", "docs_site"},
    "resources/default-bar.toml": {"blood", "lab", "docs_site", "nix_flake"},
    # what decides a baked wallpaper's pixels: the lab job and the GL
    # determinism job (lab-gl); the sources also build the /lab/ bundle
    "lab/src/wallpaper/gl/terrain.ts": {"lab", "lab_gl", "docs_site"},
    "lab/src/tokens/color.ts": {"lab", "lab_gl", "docs_site"},
    "lab/scripts/bake.cjs": {"lab", "lab_gl"},
    "lab/scripts/gl-determinism-scenes.ts": {"lab", "lab_gl"},
    # the engine's tests and their scenes: the lab job only
    "lab/tests/gl-determinism-scenes.test.ts": {"lab"},
    "lab/pnpm-lock.yaml": {"lab", "lab_gl", "docs_site"},
    "looks/afterglow/look.toml": {"blood", "blood_ship", "lab", "docs_site", "nix_flake", "greeter_vm"},
    "looks/afterglow/wallpaper.webp": {"blood", "blood_ship", "lab", "docs_site", "nix_flake", "greeter_vm"},
    # generated leaves pinned by lab/scripts/look-leaves.py --check
    "docs/examples/afterglow/helix/config.toml": {"lab", "nix_flake"},
    "docs/examples/afterglow/btop/btop.conf": {"lab", "nix_flake"},
    "docs/examples/afterglow/starship.toml": {"lab", "nix_flake"},
    "resources/scoot-session": {"session", "nix_flake", "greeter_vm", "blood_ship"},
    "resources/systemd/user/scoot.service": {"session", "nix_flake", "greeter_vm", "blood_ship"},
    "resources/scootgreet/scootgreet-fallback": {"greeter_vm", "nix_flake", "blood_ship"},
    "scripts/scoot-session-test.sh": {"session"},
    "scripts/promo-nixos.sh": {"promo", "nix_flake"},
    "scripts/promo-packages": {"promo", "nix_flake"},
    # what only the flake check reads
    "nix/tests.nix": {"nix_flake"},
    "nix/scootbar-tests.nix": {"nix_flake"},
    "nix/modules/home.nix": {"nix_flake"},
    "nix/modules/lock-images.sh": {"nix_flake"},
    "nix/test-looks/greeter-oak/look.toml": {"nix_flake"},
    "nix/test-look-packs/empty/README.md": {"nix_flake"},
    # and the greeter's VMs
    "nix/scootgreet-vm-test.nix": {"greeter_vm", "nix_flake"},
    "nix/modules/scootgreet-nixos.nix": {"greeter_vm", "nix_flake"},
    # CI's own checks: the repo-rules job, which runs on every change
    "scripts/test_bloodtest_picks.py": set(),
    "scripts/test_check_ci_filters.py": set(),
    "scripts/test_ci_programs.py": set(),
    "scripts/check-ci-filters.py": set(),
    "scripts/check-repo-rules": set(),
    "scripts/test_check_repo_rules.py": set(),
    "scripts/check-pr-title": set(),
    "scripts/test_check_pr_title.py": set(),
    "scripts/pre-push": set(),
    "scripts/night-jobs": set(),
    "scripts/test_night_jobs.py": set(),
    "scripts/scootbar-bench/bench.py": set(),
    ".github/workflows/blood-nightly.yml": set(),
    ".github/workflows/blood-speed.yml": set(),
    ".claude/settings.json": set(),
    ".claude/agents/scoot-reviewer.md": set(),
}


# Jobs a path must NOT run (a narrowing, proven safe in the PR that added it).
NOT_RUN = {
    # on a pull request the programs answer with their own job (and the lab's
    # where it reads them); the queue runs the rest (ClassifyStepTest)
    "src/scoot/main.blood": EVERYTHING - {"blood"},
    "package.lock": EVERYTHING - {"blood", "blood_tools", "lab"},
    "scripts/update-blood": EVERYTHING - {"blood"},
    "scripts/ci-programs": EVERYTHING - {"nix_flake", "blood_ship", "blood_distro"},
    "src/order/scoot.txt": EVERYTHING - {"blood", "blood_ship"},
    "src/licenses/LICENSE": EVERYTHING - {"blood", "blood_ship"},
    "nix/blood-apps.nix": EVERYTHING - {"nix_flake", "lab", "blood", "blood_tools", "blood_ship"},
    "nix/blood-release.json": EVERYTHING - {"nix_flake", "lab", "blood", "blood_tools", "blood_ship"},
    "nix/blood-vm-test.nix": EVERYTHING - {"nix_flake", "blood_ship"},
    # the greeter's VM test: only the scootgreet-vm attribute calls it
    # (GreeterVmTest), and nix-check formats it; no other job, VM or page
    # reads it
    "nix/scootgreet-vm-test.nix": EVERYTHING - {"greeter_vm", "nix_flake"},
    # example files the lab does not read
    "docs/examples/afterglow/README.md": EVERYTHING - {"greeter_vm"},
    # the lab runs its own job and the docs site (which serves its bundle
    # at /lab/), never the catch-all, and the GL determinism job only for
    # what decides a wallpaper's pixels
    "lab/assets/kenney-rock-03.glb": EVERYTHING - {"lab", "lab_gl", "docs_site"},
    "lab/src/state.ts": EVERYTHING - {"lab", "docs_site"},
    "lab/src/wallpaper/gl/terrain.ts": EVERYTHING - {"lab", "lab_gl", "docs_site"},
    "lab/scripts/raster-fuzz.cjs": EVERYTHING - {"lab"},
    "lab/scripts/bake.cjs": EVERYTHING - {"lab", "lab_gl"},
    "lab/src/wallpaper/README.md": EVERYTHING,
    # a look's wallpaper is a credited photo that nothing bakes: the GL
    # determinism job renders the engine's test scenes, never a look's file
    "looks/afterglow/look.toml": {"lab_gl", "session", "promo"},
    "looks/afterglow/wallpaper.webp": {"lab_gl", "session", "promo"},
    # the lab's tests and tools are not in the bundle: lab job only
    "lab/tests/bundle.test.ts": EVERYTHING - {"lab"},
    "lab/scripts/foo.mjs": EVERYTHING - {"lab"},
    "lab/scripts/check-bundle.mjs": EVERYTHING - {"lab", "docs_site"},
    "site/cli-help/scootbar.txt": EVERYTHING - {"docs_site", "blood_ship"},
    "packaging/deb/scoot.desktop": EVERYTHING - {"blood", "blood_ship", "blood_distro"},
}


class ClassifyTest(unittest.TestCase):
    def test_narrowed_paths_stay_narrow(self):
        for path, banned in NOT_RUN.items():
            with self.subTest(path=path):
                got = classify([path])
                ran = {j for j in banned if got.get(j) == "true"}
                self.assertEqual(ran, set(), f"{path} should not run {ran}")

    def test_each_sample_fans_out(self):
        for path, must in CASES.items():
            with self.subTest(path=path):
                got = classify([path])
                true_jobs = {j for j in JOBS if got.get(j) == "true"}
                if not must:
                    self.assertEqual(true_jobs, set(), f"{path} should run nothing, runs {true_jobs}")
                else:
                    missing = set(must) - true_jobs
                    self.assertEqual(missing, set(), f"{path} missing {missing} (runs {true_jobs})")


class NoMacJobTest(unittest.TestCase):
    """scoot is a Linux compositor: CI runs no job on a macOS runner."""

    def test_no_job_runs_on_a_macos_runner(self):
        runners = re.findall(r"(?m)^\s+runs-on:\s*(.+)$", CI_YML)
        self.assertTrue(runners, "no runs-on lines found")
        mac = [r for r in runners if "macos" in r.lower()]
        self.assertEqual(mac, [], f"jobs still run on macOS: {mac}")

    def test_the_classifier_sets_no_macos_output(self):
        self.assertIsNone(re.search(r"(?m)^\s+macos[:=]", CI_YML),
                          "ci.yml still sets or exports a macos output")

    def test_ci_ok_needs_no_macos_job(self):
        m = re.search(r"(?ms)^  ci-ok:\n.*?^    needs:\n((?:      - [\w-]+\n)+)", CI_YML)
        self.assertIsNotNone(m, "ci-ok's needs list not found")
        needs = re.findall(r"- (\S+)", m.group(1))
        self.assertIn("blood", needs)
        self.assertNotIn("macos", needs)


# --- the derivation itself: plant drift in a scratch tree, it must fail ------
def scratch_tree(tmp, ci_yml=CI_YML, files=None):
    """A tree that is ROOT through symlinks, with its own ci.yml and extra
    files ({path from the root: text or bytes}; a top-level directory they
    land in becomes a real one whose entries link to ROOT's)."""
    tmp = Path(tmp)
    for entry in ROOT.iterdir():
        if entry.name not in (".github", ".git"):
            (tmp / entry.name).symlink_to(entry)
    (tmp / ".github/workflows").mkdir(parents=True)
    (tmp / ".github/workflows/ci.yml").write_text(ci_yml)
    for rel, content in (files or {}).items():
        # Unfold every linked directory on the way, and drop a linked file,
        # so the write lands in tmp and never in ROOT.
        here = tmp
        for part in Path(rel).parts[:-1]:
            here = here / part
            if here.is_symlink():
                real = here.resolve()
                here.unlink()
                here.mkdir()
                for child in real.iterdir():
                    (here / child.name).symlink_to(child)
            here.mkdir(exist_ok=True)
        path = tmp / rel
        if path.is_symlink():
            path.unlink()
        assert path.parent.resolve().is_relative_to(Path(tmp).resolve()), path
        if isinstance(content, bytes):
            path.write_bytes(content)
        else:
            path.write_text(content)
    return tmp


def plant_job(ci_yml, name, run, gate=None, if_=None):
    """ci.yml with one more job, gated on `gate` (a changes output) or `if_`."""
    if if_ is None:
        if_ = f"${{{{ !cancelled() && needs.changes.outputs.{gate} != 'false' }}}}"
    job = (f"  {name}:\n    needs: changes\n    if: {if_}\n    runs-on: ubuntu-latest\n"
           f"    steps:\n      - run: {run}\n\n")
    assert "\n  ci-ok:\n" in ci_yml
    return ci_yml.replace("\n  ci-ok:\n", "\n" + job + "  ci-ok:\n", 1)


BASELINE = None


def new_errors(ci_yml=CI_YML, files=None):
    """check()'s messages on a scratch tree, minus the real repo's own."""
    global BASELINE
    if BASELINE is None:
        BASELINE = set(cf.check(ROOT))
    with tempfile.TemporaryDirectory() as tmp:
        return [e for e in cf.check(scratch_tree(tmp, ci_yml, files)) if e not in BASELINE]


def jobs():
    body = CI_YML.split("\njobs:\n", 1)[1]
    parts = re.split(r"(?m)^  ([\w-]+):\n", body)
    return dict(zip(parts[1::2], parts[2::2]))


class RepoPassesTest(unittest.TestCase):
    def test_the_repo_has_no_under_trigger_or_malformed_gate(self):
        self.assertEqual(cf.check(ROOT), [])


class JobsFromCiYmlTest(unittest.TestCase):
    def test_each_probe_is_classified_on_its_own(self):
        got = cf.run_classify(CI_YML, ["flake.nix", "dev/ci.md"])
        self.assertEqual(got["flake.nix"]["blood"], "true")
        self.assertEqual(set(got["dev/ci.md"].values()), {"false"})

    def test_a_new_classify_output_is_simulated_without_an_edit(self):
        ci = CI_YML.replace(
            "      promo: ${{ steps.classify.outputs.promo }}\n",
            "      promo: ${{ steps.classify.outputs.promo }}\n"
            "      widget: ${{ steps.classify.outputs.widget }}\n", 1)
        self.assertIn("widget", cf.classify_outputs(ci).values())
        # nothing sets widget, so a job gated on it runs for no path
        ci = ci.replace("needs.changes.outputs.nix-flake != 'false'", "needs.changes.outputs.widget != 'false'")
        errors = new_errors(ci)
        self.assertTrue(any("job nix-check" in e and "['widget']" in e for e in errors), errors[:3])

    def test_a_job_gated_on_either_of_two_outputs_passes_when_one_is_set(self):
        gate = "${{ !cancelled() && needs.changes.outputs.nix-flake != 'false' }}"
        self.assertIn(gate, cf.job_if(jobs()["nix-check"]))
        either = ("${{ !cancelled() && (needs.changes.outputs.promo != 'false' || "
                  "needs.changes.outputs.nix-flake != 'false') }}")
        self.assertEqual(new_errors(CI_YML.replace(gate, either)), [])

    def test_a_job_gated_on_an_output_the_changes_job_lacks_fails(self):
        errors = new_errors(plant_job(CI_YML, "planted", "true", gate="nosuch"))
        self.assertTrue(any("unknown output" in e and "planted" in e for e in errors), errors)


class JobKeyTest(unittest.TestCase):
    def test_a_job_key_with_a_trailing_comment_is_its_own_job(self):
        ci = plant_job(CI_YML, "planted", "true", if_="always()")
        ci = ci.replace("\n  planted:\n", "\n  planted: # a note\n", 1)
        self.assertIn("planted", cf.jobs(ci))
        errors = new_errors(ci)
        self.assertTrue(errors)
        self.assertTrue(all("planted" in e for e in errors), errors[:3])


class HandProbeTest(unittest.TestCase):
    def test_an_unrouted_hand_probe_fails(self):
        arm = "                addons/*)\n"
        start = CI_YML.index(arm) + len(arm)
        end = CI_YML.index(";;", start) + 2
        body = CI_YML[start:end].replace("docs_site=true", "promo=true")
        ci = CI_YML[:start] + body + CI_YML[end:]
        errors = new_errors(ci)
        self.assertTrue(any("hand probe" in e and "credits.json" in e for e in errors), errors)


class StrictGateTest(unittest.TestCase):
    """A job is switched on by the classify outputs alone, or is one of the
    few that run on every change."""

    def test_an_event_clause_beside_the_outputs_fails(self):
        if_ = ("${{ !cancelled() && (needs.changes.outputs.lab != 'false' || "
               "github.event_name == 'push') }}")
        errors = new_errors(plant_job(CI_YML, "planted", "true", if_=if_))
        self.assertTrue(any("bad gate" in e and "planted" in e for e in errors), errors)

    def test_a_job_that_always_runs_must_be_named(self):
        for if_ in ("always()", "${{ !cancelled() }}"):
            with self.subTest(if_):
                errors = new_errors(plant_job(CI_YML, "planted", "true", if_=if_))
                self.assertTrue(any("bad gate" in e and "planted" in e for e in errors), errors)

    def test_the_jobs_named_so_are_there_and_have_no_gate(self):
        self.assertLessEqual(cf.UNGATED, set(jobs()))
        body = jobs()["ci-ok"]
        gated = body.replace("    if: always()\n", "    if: ${{ !cancelled() && needs.changes.outputs.lab != 'false' }}\n")
        self.assertNotEqual(body, gated)
        errors = new_errors(CI_YML.replace(body, gated))
        self.assertTrue(any("bad gate" in e and "ci-ok" in e for e in errors), errors)


class NixReadsTest(unittest.TestCase):
    def test_what_the_flake_s_nix_reads_needs_nix_check(self):
        at = "nix/planted.nix"
        errors = new_errors(files={at: "  a = ../site/site.yaml;\n"})
        self.assertTrue(any(f"site/site.yaml needs job nix-check ({at}" in e for e in errors), errors)
        self.assertEqual(new_errors(files={at: "  # ../site/site.yaml\n  b = 1; # ../site\n"}), [])

    def test_a_folder_it_reads_probes_every_file_under_it(self):
        probes = cf.expand(ROOT, Path("looks"))
        self.assertIn("looks/afterglow/look.toml", probes)
        self.assertTrue(any(p.startswith("looks/afterglow/wallpaper.") for p in probes), probes)
        self.assertEqual(cf.expand(ROOT, Path("looks/afterglow/look.toml")), ["looks/afterglow/look.toml"])


class LabReadsTest(unittest.TestCase):
    """The lab job runs for every file outside lab/ that a lab source, test
    or script names by a relative path."""

    def test_each_relative_read_needs_the_lab(self):
        body = jobs()["changes"]
        old = "src/scootui/draw/*.blood | src/scootbar/*.blood |"
        self.assertIn(old, body)
        ci = CI_YML.replace(body, body.replace(old, "src/scootui/draw/*.blood |"))
        errors = new_errors(ci_yml=ci, files={
            # a literal path
            "lab/tests/planted-url.test.ts": 'new URL("../../src/scootlock/main.blood", import.meta.url)\n',
            # a helper's path, filled from the file's strings
            "lab/tests/planted-helper.test.ts": 'const text = (rel) => read(`../../src/${rel}`)\ntext("scootlock/README.md")\n',
            # a path native.ts reads
            "lab/tests/planted-native.test.ts": 'drawn("scootlock/cli.blood", "= #")\n',
            # a computed path this cannot fill
            "lab/tests/planted-blind.test.ts": 'const text = (rel) => read(`../../src/none/${rel}`)\ntext(name)\n',
            # a key into a map a glob filled: no read
            "lab/tests/planted-key.test.ts": 'const rs = files[`../../src/scootctl/${rel}`]\n',
        })
        self.assertTrue(any("src/scootbar/config_parse.blood needs job lab" in e
                            and "lab/tests/bar-generator.test.ts reads" in e for e in errors), errors)
        self.assertTrue(any("src/scootlock/main.blood needs job lab" in e
                            and "planted-url.test.ts reads" in e for e in errors), errors)
        self.assertTrue(any("src/scootlock/README.md needs job lab" in e
                            and "planted-helper.test.ts reads" in e for e in errors), errors)
        self.assertTrue(any("src/scootlock/cli.blood needs job lab" in e
                            and "planted-native.test.ts reads" in e for e in errors), errors)
        self.assertTrue(any(e.startswith("unread lab path: lab/tests/planted-blind.test.ts") for e in errors), errors)
        self.assertFalse([e for e in errors if "planted-key" in e], errors)

    def test_a_glob_stays_inside_one_segment(self):
        looks = cf._glob(ROOT, "looks/*/look.toml")
        self.assertTrue(looks)
        self.assertTrue(all(p.count("/") == 2 and p.endswith("/look.toml") for p in looks), looks)
        self.assertEqual(cf._glob(ROOT, "looks/*"), [])


class ScriptsReadByNoJobTest(unittest.TestCase):
    """The paths the classify step runs nothing for are read by no code a
    job builds or tests: a mention under lab/, site/, src/, nix/ or vm/ must
    be a comment, or a reader listed here whose job the path runs."""
    READERS = {}
    COMMENT = re.compile(r"^\s*(#|//|/\*|\*|<!--)")

    def test_nothing_reads_them_but_the_listed_readers(self):
        arm = re.search(r"(?m)^\s+(scripts/check-ci-filters\.py \|[^)]*)\) ;;$", jobs()["changes"]).group(1)
        paths = [p.strip() for p in arm.split("|")] + [".claude/"]
        for path in paths:
            name = path.rstrip("/").rsplit("/", 1)[-1]
            hits = {}
            for top in ("lab", "site", "src", "nix", "vm"):
                for f in cf._walk(ROOT / top):
                    if f.suffix == ".md":
                        continue
                    try:
                        text = f.read_text()
                    except (UnicodeDecodeError, OSError):
                        continue
                    for line in text.splitlines():
                        if name in line and not self.COMMENT.match(line):
                            hits[f.relative_to(ROOT).as_posix()] = line.strip()
            with self.subTest(path=path):
                readers = self.READERS.get(path, {})
                self.assertEqual(set(hits), set(readers), hits)


class ClassifyStepTest(unittest.TestCase):
    """The whole classify step, as CI runs it, in a scratch repository whose
    second commit is the change: what the case block alone does not see."""

    @staticmethod
    def classify_script():
        body = jobs()["changes"]
        script = re.search(r"(?ms)^      - name: Classify the change\n.*?^        run: \|\n((?:^          [^\n]*\n|^\n)+)",
                           body).group(1)
        return "\n".join(line[10:] for line in script.splitlines())

    def test_shellcheck_parses_it(self):
        # shellcheck reads any comment that starts with its name as a
        # directive, and one inside a case item stops it parsing the rest.
        script = self.classify_script()
        directives = [line for line in script.splitlines() if re.match(r"\s*#\s*shellcheck", line)]
        self.assertEqual(directives, [])
        if shutil.which("shellcheck") is None:
            self.skipTest("no shellcheck on PATH (the CI runner image has one)")
        out = subprocess.run(["shellcheck", "-s", "bash", "-S", "error", "-"], input=script,
                             capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stdout)

    def test_these_tests_run_on_every_change_and_no_job_waits_for_them(self):
        body = jobs()["repo-rules"]
        for script in ("test_check_ci_filters.py", "check-ci-filters.py", "test_bloodtest_picks.py"):
            self.assertRegex(body, rf"(?m)^          python3 scripts/{re.escape(script)}$")
            self.assertNotRegex(jobs()["changes"], rf"python3 scripts/{re.escape(script)}")
        # Also when the job that it waits for was skipped, failed or not.
        self.assertEqual(cf.job_if(body), "${{ !cancelled() }}")
        self.assertNotIn("continue-on-error", body)
        self.assertIn("      - repo-rules\n", jobs()["ci-ok"])
        self.assertEqual([n for n, b in jobs().items() if n != "ci-ok"
                          and re.search(r"(?m)^    needs:.*\brepo-rules\b|^      - repo-rules$", b)], [])

    def test_a_check_that_fails_hides_none_after_it(self):
        # What were jobs of their own are steps of one: each says what it finds.
        for job, first in (("repo-rules", 1), ("session-and-promo", 2)):
            steps = re.split(r"(?m)^      - ", jobs()[job].split("    steps:\n", 1)[1])[1 + first:]
            self.assertGreater(len(steps), 1)
            for step in steps:
                with self.subTest(job=job, step=step.splitlines()[0]):
                    self.assertRegex(step, r"(?m)^        if: \$\{\{ !cancelled\(\)( && \(.*\))? \}\}$")

    @classmethod
    def run_step(cls, edit, event="pull_request", only=""):
        """The outputs set true."""
        script = cls.classify_script()
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            git = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a],
                                            cwd=tmp, check=True, capture_output=True)
            git("init", "-q")
            (tmp / "README.md").write_text("base\n")
            git("add", "-A")
            git("commit", "-q", "-m", "base")
            base = ""
            if event == "merge_group":  # it fetches what it compares with
                git("branch", "group-base")
                git("remote", "add", "origin", str(tmp))
                base = git("rev-parse", "HEAD").stdout.decode().strip()
            edit(tmp)
            git("add", "-A")
            git("commit", "-q", "-m", "change")
            out = tmp / "out"
            out.write_text("")
            env = {"PATH": f"{Path(sys.executable).parent}:/usr/bin:/bin", "ONLY": only,
                   "EVENT": event, "MQ_BASE": base if event == "merge_group" else "",
                   "GITHUB_OUTPUT": str(out)}
            subprocess.run(["bash", "-e", "-c", script], cwd=tmp, env=env, check=True,
                           capture_output=True)
            return {k for k, v in (line.split("=", 1) for line in out.read_text().split()) if v == "true"}

    @staticmethod
    def new(rel):
        """An edit that adds this file."""
        def edit(tmp):
            (tmp / rel).parent.mkdir(parents=True, exist_ok=True)
            (tmp / rel).write_text("new\n")
        return edit

    # What the merge queue runs for any change of the programs: their own
    # jobs, their packages, and what runs them as others do.
    QUEUE = {"blood", "blood_tools", "blood_ship", "greeter_vm", "nix_flake"}

    def test_blood_ships_in_the_merge_queue_and_answers_soon_on_a_pull_request(self):
        program = self.new("src/scoot/main.blood")
        self.assertEqual(self.run_step(program), {"blood"})
        self.assertEqual(self.run_step(program, "merge_group"), self.QUEUE)
        self.assertEqual(self.run_step(self.new("nix/blood-distro.nix")), {"nix_flake", "blood_ship", "blood_distro"})
        page = self.new("site/content/docs/planted.md")
        self.assertEqual(self.run_step(page, "merge_group"), {"docs_site"})

    def test_every_night_runs_all_but_the_job_that_the_other_nightly_has(self):
        for rel in ("site/content/docs/planted.md", "src/scoot/main.blood", "a/path/nobody/knows"):
            with self.subTest(rel=rel):
                self.assertEqual(self.run_step(self.new(rel), "schedule"), EVERYTHING - {"blood_distro"})

    def test_the_debian_fedora_and_arch_packages_wait_for_the_night_unless_theirs_changed(self):
        for event in ("pull_request", "merge_group"):
            for rel, want in {"src/scoot/main.blood": False, "src/link.sh": False, "nix/blood-apps.nix": False,
                              "packaging/rpm/planted": True, "packaging/deb/scoot.desktop": True, "nix/blood-distro.nix": True,
                              "nix/blood-portable-cc.nix": True, "bench/package/distro.sh": True,
                              "a/path/nobody/knows": True, "flake.lock": True}.items():
                with self.subTest(event=event, rel=rel):
                    self.assertEqual("blood_distro" in self.run_step(self.new(rel), event), want)
        # What has not been seen there is seen before anybody can install it.
        release = (ROOT / ".github/workflows/release.yml").read_text()
        self.assertIn('bench/package/distro.sh "$RUNNER_TEMP/packages"', cf.jobs(release)["build"])
        self.assertIn("    needs: [resolve, papers, build]\n", cf.jobs(release)["assemble"])
        self.assertIn("    needs: [resolve, assemble, verify]\n", cf.jobs(release)["publish"])


class WorkflowJobsTest(unittest.TestCase):
    """A ci.yml edit runs the jobs it changes, not every job: the classify
    step's ci.yml rule and scripts/ci-workflow-jobs, run as CI runs them in a
    scratch repository whose second commit is the edit. Whatever it cannot
    place runs everything."""

    EVERYTHING = EVERYTHING
    SITE_STEP = "          python3 site/scripts/test-look-tokens.py\n"

    # The site's job stands for any that needs only `changes`: here it waits for no other.
    WAITS = "    name: Docs site (redpen + llms.txt)\n    needs: [changes, session-and-promo]\n"
    ALONE = "    name: Docs site (redpen + llms.txt)\n    needs: changes\n"

    @classmethod
    def run_edit(cls, head, base=lambda text: text, files=()):
        """The outputs set true when ci.yml goes from base(real) to head(that)."""
        base_text = base(CI_YML.replace(cls.WAITS, cls.ALONE))
        head_text = head(base_text)
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            git = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a],
                                            cwd=tmp, check=True, capture_output=True)
            git("init", "-q")
            for rel in ["scripts/ci-workflow-jobs"]:
                (tmp / rel).parent.mkdir(parents=True, exist_ok=True)
                (tmp / rel).write_text((ROOT / rel).read_text())
            ci = tmp / ".github/workflows/ci.yml"
            ci.parent.mkdir(parents=True)
            ci.write_text(base_text)
            git("add", "-A")
            git("commit", "-q", "-m", "base")
            ci.write_text(head_text)
            for rel in files:
                (tmp / rel).parent.mkdir(parents=True, exist_ok=True)
                (tmp / rel).write_text("// planted\n")
            git("add", "-A")
            git("commit", "-q", "-m", "change")
            body = cf.jobs(head_text)["changes"]
            step = re.search(r"(?ms)^      - name: Classify the change\n.*?^        run: \|\n((?:^          [^\n]*\n|^\n)+)",
                             body).group(1)
            script = "\n".join(line[10:] for line in step.splitlines())
            out = tmp / "out"
            out.write_text("")
            env = {"PATH": f"{Path(sys.executable).parent}:/usr/bin:/bin",
                   "EVENT": "pull_request", "MQ_BASE": "", "GITHUB_OUTPUT": str(out)}
            subprocess.run(["bash", "-e", "-c", script], cwd=tmp, env=env, check=True,
                           capture_output=True)
            return {k for k, v in (line.split("=", 1) for line in out.read_text().split()) if v == "true"}

    @classmethod
    def edit_site_step(cls, text):
        assert text.count(cls.SITE_STEP) == 1
        return text.replace(cls.SITE_STEP, cls.SITE_STEP + "          echo planted\n")

    @staticmethod
    def plant(text, job):
        """text with job inserted just before ci-ok."""
        return text.replace("\n  ci-ok:\n", "\n" + job + "\n  ci-ok:\n", 1)

    AFTER_SITE = ("  planted-after-site:\n"
                   "    needs: [changes, docs-site]\n"
                   "    if: ${{ !cancelled() && needs.changes.outputs.lab != 'false' }}\n"
                   "    runs-on: ubuntu-latest\n"
                   "    steps:\n"
                   "      - run: echo after\n")

    def test_a_step_only_edit_runs_the_job_ci_ok_and_what_needs_it(self):
        self.assertEqual(self.run_edit(self.edit_site_step), {"docs_site"})
        # An edit to ci-ok alone runs nothing more: it runs on every event.
        ci_ok = jobs()["ci-ok"]
        self.assertEqual(self.run_edit(lambda t: t.replace(ci_ok, ci_ok.replace(
            "      - name: Every job passed or was skipped\n",
            "      - name: Every job passed or was skipped\n        # planted\n", 1), 1)), set())
        # ci-ok runs on every event and collects the site's result.
        self.assertEqual(cf.job_if(jobs()["ci-ok"]), "always()")
        self.assertIn("      - docs-site\n", jobs()["ci-ok"])
        # A job that needs it runs too, and so does one that needs it.
        after_after = ("  planted-after-after:\n"
                       "    needs:\n"
                       "      - planted-after-site\n"
                       "    if: ${{ !cancelled() && needs.changes.outputs.session != 'false' }}\n"
                       "    runs-on: ubuntu-latest\n"
                       "    steps:\n"
                       "      - run: echo after after\n")
        base = lambda t: self.plant(self.plant(t, self.AFTER_SITE), after_after)
        self.assertEqual(self.run_edit(self.edit_site_step, base=base), {"docs_site", "lab", "session"})

    def test_a_dependent_that_reads_the_jobs_context_runs_everything(self):
        for read in ("needs.docs-site.result", "needs.docs-site.outputs.x",
                     # GitHub reads context names in any case.
                     "NEEDS.docs-site.result", "Needs['docs-site'].result", "toJSON(needs)"):
            with self.subTest(read):
                job = self.AFTER_SITE.replace("echo after", f"echo ${{{{ {read} }}}}")
                base = lambda t, job=job: self.plant(t, job)
                self.assertEqual(self.run_edit(self.edit_site_step, base=base), self.EVERYTHING)
        # In a double-quoted scalar GitHub decodes x6e and u006e escapes to n,
        # so each of these reads needs.docs-site without the text saying needs.
        for escape in ("x6e", "u006e"):
            with self.subTest(escape):
                job = self.AFTER_SITE.replace(
                    "      - run: echo after\n",
                    f'      - run: "echo ${{{{ {chr(92) + escape}eeds.docs-site.result }}}}"\n')
                base = lambda t, job=job: self.plant(t, job)
                self.assertEqual(self.run_edit(self.edit_site_step, base=base), self.EVERYTHING)

    def test_an_edit_outside_the_jobs_runs_everything(self):
        for what, head in {
            "env": lambda t: t.replace("\njobs:\n", "\nenv:\n  PLANTED: 1\n\njobs:\n", 1),
            "a comment above the first job": lambda t: t.replace("\njobs:\n", "\njobs:\n  # planted\n", 1),
            "on": lambda t: t.replace("\non:\n", "\non:\n  # planted\n", 1),
        }.items():
            with self.subTest(what):
                self.assertEqual(self.run_edit(head), self.EVERYTHING)

    def test_an_edit_to_the_changes_job_runs_everything(self):
        head = lambda t: t.replace("    name: Changed paths\n", "    name: Changed paths\n    # planted\n", 1)
        self.assertEqual(self.run_edit(head), self.EVERYTHING)
        # Also where no job that needs it says needs anywhere else, so only
        # the rule on the changes job itself can catch it.
        wj = self.script_module()
        base = ("on: push\njobs:\n  changes:\n    runs-on: a\n"
                "  only:\n    needs: changes\n    runs-on: a\n")
        with self.assertRaisesRegex(wj.Unsure, "the changes job changed"):
            wj.touched(base, base.replace("    runs-on: a\n", "    runs-on: b\n", 1))

    def test_a_yaml_anchor_alias_merge_key_or_tag_runs_everything(self):
        for what, line in {
            "anchor": "    env: &planted\n      A: b\n",
            "alias": "    env: *planted\n",
            "merge key": "    env:\n      <<: *planted\n",
            "list anchor": "    env:\n      - &planted a\n",
            # bmVlZHM= is base64 for needs.
            "binary tag": "    env:\n      A: !!binary bmVlZHM=\n",
            "verbatim tag": "    env:\n      A: !<tag:yaml.org,2002:str> a\n",
        }.items():
            with self.subTest(what):
                head = lambda t, line=line: self.edit_site_step(
                    t.replace("  docs-site:\n    name: Docs site (redpen + llms.txt)\n", "  docs-site:\n    name: Docs site (redpen + llms.txt)\n" + line, 1))
                self.assertEqual(self.run_edit(head), self.EVERYTHING)

    def test_a_new_job_runs_on_its_own_gate(self):
        job = self.AFTER_SITE.replace("planted-after-site", "planted-new").replace("[changes, docs-site]", "changes")
        self.assertEqual(self.run_edit(lambda t: self.plant(t, job)), {"lab"})

    def test_another_change_in_the_same_diff_still_runs_its_jobs(self):
        self.assertEqual(self.run_edit(self.edit_site_step, files=["src/scoot/planted.blood"]),
                         {"blood", "docs_site"})

    def test_when_the_script_cannot_run_everything_runs(self):
        # The base has no jobs: block the script can read.
        broken = lambda t: t.replace("\njobs:\n", "\njobz:\n", 1)
        self.assertEqual(self.run_edit(lambda t: self.edit_site_step(CI_YML), base=broken),
                         self.EVERYTHING)

    def test_a_top_level_key_after_the_jobs_runs_everything(self):
        for what, tail in {
            "defaults": "\ndefaults:\n  run:\n    shell: bash\n",
            "env": "\nenv:\n  PLANTED: 1\n",
        }.items():
            with self.subTest(what):
                head = lambda t, tail=tail: self.edit_site_step(t) + tail
                self.assertEqual(self.run_edit(head), self.EVERYTHING)
                self.assertEqual(self.run_edit(lambda t, tail=tail: t + tail), self.EVERYTHING)

    SITE_IF = "    if: ${{ !cancelled() && needs.changes.outputs.docs-site != 'false' }}\n"

    @classmethod
    def site_if(cls, text, new):
        start = text.index("\n  docs-site:\n")
        at = text.index(cls.SITE_IF, start)
        return text[:at] + new + text[at + len(cls.SITE_IF):]

    def test_an_if_only_edit_runs_the_job_on_its_new_gate(self):
        # Only the if: changes, and the gate forced is HEAD's, not BASE's.
        head = lambda t: self.site_if(t, "    if: ${{ !cancelled() && needs.changes.outputs.lab != 'false' }}\n")
        self.assertEqual(self.run_edit(head), {"lab"})
        either = ("    if: ${{ !cancelled() && (needs.changes.outputs.lab != 'false' || "
                  "needs.changes.outputs.session != 'false') }}\n")
        self.assertEqual(self.run_edit(lambda t: self.site_if(t, either)), {"lab", "session"})

    def test_an_and_gate_sets_each_of_its_outputs(self):
        both = ("    if: ${{ !cancelled() && needs.changes.outputs.lab != 'false' && "
                "needs.changes.outputs.session != 'false' }}\n")
        self.assertEqual(self.run_edit(lambda t: self.site_if(t, both)), {"lab", "session"})

    def test_an_if_it_cannot_force_runs_everything(self):
        for what, new in {
            "multi-line": "    if: ${{ !cancelled() &&\n      needs.changes.outputs.docs-site != 'false' }}\n",
            "multi-line, the gate on its second line": ("    if: github.event_name == 'push' ||\n"
                                                        "      needs.changes.outputs.docs-site != 'false'\n"),
            "quoted multi-line": "    if: \"${{ !cancelled() &&\n      needs.changes.outputs.docs-site != 'false' }}\"\n",
            "block scalar": "    if: >-\n      ${{ needs.changes.outputs.docs-site != 'false' }}\n",
            "bracket form": "    if: ${{ !cancelled() && needs.changes.outputs['docs-site'] != 'false' }}\n",
            "negated": "    if: ${{ !cancelled() && needs.changes.outputs.docs-site == 'false' }}\n",
            "beside an event test": ("    if: ${{ !cancelled() && needs.changes.outputs.docs-site != 'false' && "
                                     "github.event_name == 'push' }}\n"),
            "an unknown output": "    if: ${{ !cancelled() && needs.changes.outputs.planted != 'false' }}\n",
            "multi-line, a blank line before the rest": ("    if: github.event_name == 'push' ||\n\n"
                                                         "      needs.changes.outputs.docs-site != 'false'\n"),
            "folded block, a blank line first": "    if: >\n\n      ${{ needs.changes.outputs.docs-site == 'false' }}\n",
            "a whole gate that goes on, past its line, with no needs": (
                "    if: ${{ !cancelled() && needs.changes.outputs.docs-site != 'false' }}\n"
                "      && github.event_name == 'push'\n"),
            "quoted, a blank line inside": ("    if: \"${{ !cancelled() &&\n\n"
                                            "      needs.changes.outputs.docs-site == 'false' }}\"\n"),
        }.items():
            with self.subTest(what):
                self.assertEqual(self.run_edit(lambda t, new=new: self.site_if(t, new)), self.EVERYTHING)

    def test_an_escaped_quoted_or_capitalised_if_runs_everything(self):
        # GitHub decodes a double-quoted x6e or u006e escape to n and reads
        # NEEDS as needs, so each of these is the site's real gate in a form the
        # script would not read.
        gate = "!cancelled() && {}eeds.changes.outputs.docs-site != 'false'"
        for what, new in {
            "x6e escape in double quotes": f'    if: "${{{{ {gate.format(chr(92) + "x6e")} }}}}"\n',
            "u006e escape in double quotes": f'    if: "${{{{ {gate.format(chr(92) + "u006e")} }}}}"\n',
            "double-quoted": f'    if: "${{{{ {gate.format("n")} }}}}"\n',
            "single-quoted": "    if: '${{ !cancelled() && needs.changes.outputs.docs-site != ''false'' }}'\n",
            "capitalised": f"    if: ${{{{ {gate.format('N').replace('Needs', 'NEEDS')} }}}}\n",
        }.items():
            with self.subTest(what):
                self.assertEqual(self.run_edit(lambda t, new=new: self.site_if(t, new)), self.EVERYTHING)

    BEFORE_SITE = ("  planted-before-site:\n"
                    "    needs: changes\n"
                    "    if: ${{ !cancelled() && needs.changes.outputs.session != 'false' }}\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: echo before\n")

    @staticmethod
    def in_site(text, anchor, new):
        """text with new just before the first anchor in the docs-site job."""
        at = text.index(anchor, text.index("\n  docs-site:\n"))
        return text[:at] + new + text[at:]

    def test_a_running_job_that_reads_needs_past_its_gate_runs_everything(self):
        # Only the outputs a job-level if: names are forced, so a step that
        # reads another output sees it unset. Here it would skip the step,
        # ci-ok would pass, and main would go red.
        tests_step = "      - name: Site look tokens (fresh, AA, site.css uses only tokens)\n"
        esc = chr(92) + "x6e"
        steps = {
            "a step's if:": "      - if: ${{ needs.changes.outputs.lab != 'false' }}\n        run: exit 1\n",
            "a step's bare if:": "      - if: needs.changes.outputs.lab != 'false'\n        run: exit 1\n",
            "a step's env:": ("      - env:\n          LAB: ${{ needs.changes.outputs.lab }}\n"
                              "        run: test \"$LAB\" = false\n"),
            "an escaped step if:": (f"      - if: \"${{{{ {esc}eeds.changes.outputs.lab != 'false' }}}}\"\n"
                                    "        run: exit 1\n"),
            "a capitalised step if:": "      - if: ${{ NEEDS.changes.outputs.lab != 'false' }}\n        run: exit 1\n",
            "an escape on a quoted value's second line": (
                f"      - env:\n          LAB: \"${{{{\n            {esc}eeds.changes.outputs.lab }}}}\"\n"
                "        run: test \"$LAB\" = false\n"),
            "an escaped line break": ("      - if: \"${{ nee" + chr(92) + "\n            ds.changes.outputs.lab != 'false' }}\"\n"
                                      "        run: exit 1\n"),
            "a comment": "      # The next step needs ffmpeg.\n",
        }
        for what, step in steps.items():
            with self.subTest(what):
                head = lambda t, step=step: self.in_site(t, tests_step, step)
                self.assertEqual(self.run_edit(head), self.EVERYTHING)
        with self.subTest("a matrix"):
            matrix = ("    strategy:\n      matrix:\n"
                      "        lab: ${{ fromJSON(needs.changes.outputs.lab != 'false' && '[1]' || '[]') }}\n")
            self.assertEqual(self.run_edit(lambda t: self.in_site(t, "    steps:\n", matrix)), self.EVERYTHING)
        with self.subTest("in a job a running job needs"):
            reads = self.BEFORE_SITE.replace(
                "      - run: echo before\n",
                "      - if: ${{ needs.changes.outputs.lab != 'false' }}\n        run: exit 1\n")
            needs_it = lambda t: t.replace("  docs-site:\n    name: Docs site (redpen + llms.txt)\n    needs: changes\n",
                                           "  docs-site:\n    name: Docs site (redpen + llms.txt)\n    needs: [changes, planted-before-site]\n", 1)
            base = lambda t: needs_it(self.plant(t, reads))
            self.assertEqual(self.run_edit(self.edit_site_step, base=base), self.EVERYTHING)

    def test_the_site_s_job_as_it_is_brings_the_one_that_it_waits_for(self):
        self.assertIn(self.WAITS, CI_YML)
        wait = lambda t: t.replace(self.ALONE, self.WAITS)
        self.assertEqual(self.run_edit(self.edit_site_step, base=wait), {"docs_site", "session", "promo"})

    def test_what_an_edited_job_needs_runs_too(self):
        # docs-site needs a job gated on session; GitHub skips docs-site if it skips
        # that, and ci-ok counts a skipped job as passing.
        needs_it = lambda t: t.replace("  docs-site:\n    name: Docs site (redpen + llms.txt)\n    needs: changes\n",
                                       "  docs-site:\n    name: Docs site (redpen + llms.txt)\n    needs: [changes, planted-before-site]\n", 1)
        base = lambda t: needs_it(self.plant(t, self.BEFORE_SITE))
        self.assertEqual(self.run_edit(self.edit_site_step, base=base), {"docs_site", "session"})
        # One it cannot force (an event test) runs everything.
        event = self.BEFORE_SITE.replace(
            "${{ !cancelled() && needs.changes.outputs.session != 'false' }}", "github.event_name == 'push'")
        base = lambda t: needs_it(self.plant(t, event))
        self.assertEqual(self.run_edit(self.edit_site_step, base=base), self.EVERYTHING)
        # So does one written on one flow-style line, whose if: it cannot read.
        flow = "  planted-before-site: {runs-on: ubuntu-latest, if: \"github.event_name == 'push'\", steps: [{run: exit 0}]}"
        base = lambda t: needs_it(self.plant(t, flow))
        self.assertEqual(self.run_edit(self.edit_site_step, base=base), self.EVERYTHING)

    def test_a_needs_list_reads_past_comments_and_fails_on_anything_else(self):
        listed = self.AFTER_SITE.replace("    needs: [changes, docs-site]\n",
                                          "    needs:\n      - changes\n      # why\n\n      - docs-site\n")
        base = lambda t: self.plant(t, listed)
        self.assertEqual(self.run_edit(self.edit_site_step, base=base), {"docs_site", "lab"})
        odd = self.AFTER_SITE.replace("    needs: [changes, docs-site]\n",
                                       "    needs:\n      - changes\n      - ${{ 'docs-site' }}\n")
        base = lambda t: self.plant(t, odd)
        self.assertEqual(self.run_edit(self.edit_site_step, base=base), self.EVERYTHING)

    @staticmethod
    def script_module():
        loader = importlib.machinery.SourceFileLoader("ci_workflow_jobs", str(ROOT / "scripts/ci-workflow-jobs"))
        spec = importlib.util.spec_from_loader(loader.name, loader)
        module = importlib.util.module_from_spec(spec)
        loader.exec_module(module)
        return module

    def test_the_real_ci_yml_is_inside_the_grammar(self):
        # So the grammar cannot drift from the file: every job of ci.yml
        # parses, with its needs: and if:, and no Unsure.
        wj = self.script_module()
        _, parsed = wj.split(CI_YML)
        self.assertEqual(list(parsed), list(jobs()))
        for name, job in parsed.items():
            with self.subTest(job=name):
                wj.needs(job)
                wj.gate(job)
        self.assertEqual(wj.touched(CI_YML, CI_YML), [])

    def test_a_line_outside_the_grammar_runs_everything(self):
        for what, line in {
            "a flow-style job": ("  planted: {needs: changes, if: \"${{ always() }}\", "
                                 "steps: [{run: exit 1}]}\n"),
            "a key at an odd indent": "   planted: 1\n",
            "a list at job-key depth": "    - planted\n",
            "a tab-indented line": "\tplanted: 1\n",
            # New key names, so no job already has the key.
            "a flow mapping value": "    planted-env: {A: b}\n",
            "a flow list that is not needs": "    planted-runs-on: [self-hosted, linux]\n",
            "a block scalar value": "    planted-text: |\n      a\n",
            "a quoted value past its line": "    planted-name: \"a\n      b\"\n",
            "a plain value that is a mapping": "    planted-key: a: b\n",
        }.items():
            with self.subTest(what):
                head = lambda t, line=line: self.edit_site_step(t).replace(
                    "\n  ci-ok:\n", "\n" + line + "\n  ci-ok:\n", 1)
                self.assertEqual(self.run_edit(head), self.EVERYTHING)

    def test_the_step_sets_only_classify_variables(self):
        body = jobs()["changes"]
        arm = re.search(r'for v in \$\{forced:-\}; do\n\s*case "\$v" in\n\s*([^)]+)\)', body)
        self.assertIsNotNone(arm)
        self.assertEqual(set(arm.group(1).replace(" ", "").split("|")), set(JOBS))


class NixFlakeOnlyTest(unittest.TestCase):
    """The nix/ files that run only nix-check are evaluated by nothing else:
    flake.nix names them only in `checks`, `homeModules` and
    `nixosModules`, which only `nix flake check` and `nix flake show`
    evaluate; no other Nix file but one of them imports one; every other
    reader is listed with the job it runs; and no other job evaluates
    those flake attributes."""
    FLAKE_ONLY = ("checks", "homeModules", "nixosModules")
    # What the programs in Blood are packed and tried in: the jobs behind
    # blood_ship build them, and blood-nightly.yml.
    BLOOD_VMS = ("legacyPackages.x86_64-linux.scoot-blood-vm", "legacyPackages.aarch64-linux.scoot-blood-vm",
                 "legacyPackages.aarch64-linux.scoot-blood-vm-slow",
                 "legacyPackages.x86_64-linux.scoot-blood-distro", "legacyPackages.aarch64-linux.scoot-blood-distro")
    # Readers outside nix/ and flake.nix: the output their job needs, or None
    # for code no CI job runs (and the reason that holds is checked below).
    READERS = {
        "lab/scripts/check-nix-export.sh": None,
        "lab/scripts/check-nix-export.nix": None,
        "lab/tests/nix-export.test.ts": None,
        # plants bugs in a copy, at night (blood-nightly.yml)
        "bench/package/package-plants.py": None,
        # a path planted in a scratch repository, not this repo's file
        "scripts/test_check_repo_rules.py": None,
        # names folders for bloodtest, which picks tests; what is in them is not read
        "bloodtest.rules": None,
    }
    NAMES = re.compile(r"nix/tests\.nix|nix/modules/|\b[\w-]+-tests\.nix|test-looks\b|test-look-packs|"
                       r"test-look-retired|nixos-fonts-check|scootgreet-vm-test\.nix")
    COMMENT = re.compile(r"^\s*(#|//|/\*|\*|<!--)")

    @staticmethod
    def narrowed():
        """{tracked file: outputs} for the arms that set only nix_flake
        (and docs_site), from ci.yml. What the blood job builds as well is
        not one of them."""
        arms = re.findall(r"(?m)^\s+((?:nix/[^\s|)]+(?: \| )?)+)\)\n((?:\s+\w+=true(?: ;;)?\n)+)",
                          jobs()["changes"])
        files = subprocess.run(["git", "ls-files", "nix"], cwd=ROOT, capture_output=True,
                               text=True, check=True).stdout.split()
        out = {}
        for patterns, sets in arms:
            outputs = set(re.findall(r"(\w+)=true", sets))
            if "blood" in outputs:
                continue
            for f in files:
                if any(fnmatch.fnmatchcase(f, p) for p in patterns.split(" | ")) and f not in out:
                    out[f] = outputs
        return out

    def test_the_arms_run_nix_check_and_nothing_else(self):
        narrowed = self.narrowed()
        self.assertIn("nix/tests.nix", narrowed)
        self.assertIn("nix/modules/home.nix", narrowed)
        for f, outputs in narrowed.items():
            # greeter_vm only for what the greeter's VMs read (GreeterVmTest)
            # blood_ship only for the switch to the programs in Blood and
            # what packs those (BloodJobsTest)
            self.assertLessEqual(outputs, {"nix_flake", "docs_site", "greeter_vm", "blood_ship", "blood_distro"}, f)
            self.assertIn("nix_flake", outputs, f)

    def flake_ranges(self):
        lines = (ROOT / "flake.nix").read_text().splitlines()
        heads = [(i, re.match(r"^ {6}([A-Za-z][\w.-]*) =", l).group(1)) for i, l in enumerate(lines)
                 if re.match(r"^ {6}[A-Za-z][\w.-]* =", l)]
        ranges = {}
        for (i, name), nxt in zip(heads, heads[1:] + [(len(lines), None)]):
            ranges[name] = range(i, nxt[0])
        return lines, ranges

    def test_flake_nix_names_them_only_where_nix_check_alone_looks(self):
        lines, ranges = self.flake_ranges()
        inside = {i for name in self.FLAKE_ONLY + (GreeterVmTest.ATTR,) + self.BLOOD_VMS for i in ranges[name]}
        narrowed = self.narrowed()
        for i, line in enumerate(lines):
            code = line.split("#", 1)[0]
            refs = [r.lstrip("./") for r in re.findall(r"\./nix/[\w./-]+", code)]
            hits = [r for r in refs if any(f == r or f.startswith(r.rstrip("/") + "/") for f in narrowed)]
            if hits or re.search(r"\b(self\.)?(checks|homeModules|nixosModules)\b", code):
                with self.subTest(line=i + 1):
                    self.assertIn(i, inside, line)

    def test_only_narrowed_nix_files_import_them(self):
        narrowed = self.narrowed()
        tracked = subprocess.run(["git", "ls-files", "*.nix"], cwd=ROOT, capture_output=True,
                                 text=True, check=True).stdout.split()
        for f in tracked:
            if f == "flake.nix" or f in narrowed:
                continue
            here = (ROOT / f).parent
            for line in (ROOT / f).read_text().splitlines():
                for ref in re.findall(r"(?<![\w/])\.{1,2}/[\w./-]+", line.split("#", 1)[0]):
                    target = os.path.relpath(os.path.normpath(here / ref), ROOT)
                    with self.subTest(file=f, ref=ref):
                        self.assertFalse(any(n == target or n.startswith(target + "/") for n in narrowed),
                                         f"{f} reads {target}, which runs only nix-check")

    def test_every_other_reader_is_listed_and_its_job_runs(self):
        tracked = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True,
                                 check=True).stdout.split()
        hits = set()
        for f in tracked:
            if (f.startswith(("nix/", ".github/", ".claude/", "docs/", "dev/", "site/content/"))
                    or f.endswith(".md") or f in ("flake.nix", "scripts/test_check_ci_filters.py")):
                continue
            try:
                text = (ROOT / f).read_text()
            except (UnicodeDecodeError, OSError):
                continue
            if any(self.NAMES.search(l) and not self.COMMENT.match(l) for l in text.splitlines()):
                hits.add(f)
        self.assertEqual(hits, set(self.READERS))
        narrowed = self.narrowed()
        for reader, output in self.READERS.items():
            if output:
                for f, outputs in narrowed.items():
                    if f.startswith("nix/test-looks/"):
                        self.assertIn(output, outputs, f)
        # The lab's export check runs only with NIX_EXPORT_CHECK=1, which no
        # workflow sets.
        workflows = "".join(p.read_text() for p in (ROOT / ".github/workflows").glob("*.yml"))
        self.assertNotIn("NIX_EXPORT_CHECK", workflows)
        self.assertIn('process.env.NIX_EXPORT_CHECK === "1"',
                      (ROOT / "lab/tests/nix-export.test.ts").read_text())
        self.assertIn('"nix/modules/x.nix"', (ROOT / "scripts/test_check_repo_rules.py").read_text())

    def test_no_job_but_nix_check_evaluates_the_flake_only_attributes(self):
        for name, body in jobs().items():
            code = "\n".join(l for l in cf._lines(body) if not l.strip().startswith("- name:"))
            with self.subTest(job=name):
                if re.search(r"\bnix flake (check|show)\b", code):
                    self.assertIn("needs.changes.outputs.nix-flake != 'false'", cf.job_if(body) or "")
                    continue
                if name == GreeterVmTest.JOB:
                    # its one flake attribute, held to its own gate there
                    for attr in GreeterVmTest.ATTRS:
                        code = code.replace(".#" + attr, "")
                if name in BloodJobsTest.JOBS:
                    # held to their own gates there
                    code = BloodJobsTest.OWN.sub("", code)
                if name == "lab":
                    # the program its parity check asks: nix/blood*.nix run it
                    code = code.replace(" .#legacyPackages.x86_64-linux.scoot-alone.scootlook", "")
                self.assertNotRegex(code, r"\bnix (eval|run|repl)\b")
                for attr in re.findall(r"(?<![\w])\.#([\w.-]+)", code):
                    self.assertEqual(attr, "docs-site")
                self.assertNotRegex(code, r"\b(checks|homeModules|nixosModules)\b")

    def test_the_docs_site_s_nix_fmt_is_nix_check_s(self):
        fmt = lambda body: [l.strip() for l in cf._lines(body) if "nix fmt" in l and "--check" in l]
        self.assertTrue(fmt(jobs()["docs-site"]))
        self.assertLessEqual(set(fmt(jobs()["docs-site"])), set(fmt(jobs()["nix-check"])))


class GreeterVmTest(unittest.TestCase):
    """The scootgreet-nixos job boots the greeter's VMs from
    `legacyPackages.x86_64-linux.scootgreet-vm`, which evaluates the NixOS
    modules. So every nix/ file those VMs read that an arm narrows to
    nix-check sets greeter_vm too, and no other narrowed file does."""
    JOB = "scootgreet-nixos"
    ATTR = "legacyPackages.x86_64-linux.scootgreet-vm"
    # The two programs of it, which the job starts first, and the VMs.
    ATTRS = ["legacyPackages.x86_64-linux.scoot-alone.scootgreet",
             "legacyPackages.x86_64-linux.scoot-alone.scootlook", ATTR]
    # What the attribute hands the VM test, as flake.nix says it.
    ENTRY = {
        "./nix/scootgreet-vm-test.nix": "nix/scootgreet-vm-test.nix",
        "self.nixosModules.scoot;": "nix/modules/nixos.nix",
        "self.nixosModules.scootgreet;": "nix/modules/scootgreet-nixos.nix",
    }
    REF = re.compile(r"(?<![\w/])\.{1,2}/[\w./-]+")

    def attr_text(self):
        lines, ranges = NixFlakeOnlyTest().flake_ranges()
        return "\n".join(lines[i] for i in ranges[self.ATTR])

    def reached(self):
        text = self.attr_text()
        for needle in self.ENTRY:
            self.assertIn(needle, text)
        flake = (ROOT / "flake.nix").read_text()
        self.assertRegex(flake, r"imports = \[\s+\./nix/modules/nixos\.nix\s+\./nix/modules/blood\.nix\s+\];")
        self.assertRegex(flake, r"imports = \[\s+\./nix/modules/scootgreet-nixos\.nix\s+\./nix/modules/blood\.nix\s+\];")
        seen, todo = set(), [*self.ENTRY.values(), "nix/modules/blood.nix"]
        while todo:
            f = todo.pop()
            if f in seen:
                continue
            seen.add(f)
            path = ROOT / f
            if path.is_dir():
                todo += [str(p.relative_to(ROOT)) for p in path.rglob("*") if p.is_file()]
                continue
            if not path.is_file() or not f.endswith(".nix"):
                continue
            for line in path.read_text().splitlines():
                for ref in self.REF.findall(line.split("#", 1)[0]):
                    todo.append(os.path.relpath(os.path.normpath(path.parent / ref), ROOT))
        return {f for f in seen if (ROOT / f).exists()}

    def test_the_vms_read_files_set_greeter_vm_and_only_those(self):
        reached = self.reached()
        self.assertIn("nix/modules/scootnotify-nixos.nix", reached)
        narrowed = NixFlakeOnlyTest.narrowed()
        for f, outputs in narrowed.items():
            with self.subTest(file=f):
                self.assertEqual("greeter_vm" in outputs, f in reached)

    def test_every_other_file_the_vms_read_sets_greeter_vm(self):
        """Outside nix/: the example tree the shipped looks' records read,
        the session's launcher and units the desktop module installs."""
        tracked = set(subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True,
                                     text=True, check=True).stdout.split())
        others = sorted(f for f in self.reached() if f in tracked
                        and not f.startswith("nix/") and f != "flake.nix")
        self.assertIn("resources/systemd/user/scoot.service", others)
        self.assertIn("docs/examples/afterglow/scoot.toml", others)
        for f, flags in cf.run_classify(CI_YML, others).items():
            with self.subTest(file=f):
                self.assertEqual(flags.get("greeter_vm"), "true")

    def test_the_job_is_gated_on_greeter_vm_and_builds_only_the_vms(self):
        body = jobs()[self.JOB]
        self.assertIn("needs.changes.outputs.greeter-vm != 'false'", cf.job_if(body) or "")
        code = "\n".join(l for l in cf._lines(body) if not l.strip().startswith("- name:"))
        self.assertEqual(re.findall(r"(?<![\w])\.#([\w.-]+)", code), self.ATTRS)
        self.assertIn(".#" + self.ATTR, code)


class LockVmTest(unittest.TestCase):
    """The blood-packages job boots `legacyPackages.x86_64-linux.scootlock-vm`
    with the scootlock and the compositor it has built. So the merge queue runs
    it for any change of the programs (ClassifyStepTest), and the VM's own nix/
    files run it through the catch-all."""
    ATTR = ".#legacyPackages.x86_64-linux.scootlock-vm"

    def test_the_packages_job_boots_it_and_fails_with_it(self):
        body = jobs()["blood-packages"]
        step = next(s for s in re.split(r"(?m)^      - ", body) if s.startswith("name: A login and a lock on NixOS\n"))
        # The first line of a script that ends with its first failure.
        self.assertRegex(step, r"(?m)^        run: \|\n          nix build [^|&;\n]*" + re.escape(self.ATTR) + "$")
        self.assertIn("\n        if: ${{ matrix.part == 'machines' }}\n", step)
        self.assertNotIn("continue-on-error", body)
        # On each event, where there is KVM.
        self.assertIn("        arch: [x86-64]\n        part: [packages, machines]\n", body)

    def test_the_vm_s_files_run_it(self):
        files = ["nix/scootlock-vm-test.nix", "nix/lib/atspi-client.nix", "flake.nix"]
        for f, flags in cf.run_classify(CI_YML, files).items():
            with self.subTest(file=f):
                self.assertTrue((ROOT / f).is_file())
                self.assertEqual(flags.get("blood_ship"), "true")


class BloodJobsTest(unittest.TestCase):
    """The jobs of the programs in Blood: each has a gate that only their own
    paths open, builds nothing else, is waited for by ci-ok, and what they download is all that is kept."""
    JOBS = {"blood": "blood", "blood-packages": "blood-ship", "blood-distro": "blood-distro",
            "blood-tools": "blood-tools"}
    OWN = re.compile(r"\.#(scoot|blood-ci|legacyPackages\.(x86_64-linux\.(scoot-blood|scootlock)-vm|"
                     r"(?:\$\(uname -m\)|\$\{\{ matrix\.arch == 'arm64' && 'aarch64' \|\| 'x86_64' \}\})-linux\.scoot-blood-distro\."
                     r"(?:\$DEB|\$\{\{ matrix\.deb \}\})))(?![\w-])")

    def test_each_has_its_gate_and_builds_only_blood(self):
        for name, output in self.JOBS.items():
            with self.subTest(job=name):
                body = jobs()[name]
                self.assertEqual(cf.job_if(body), "${{ !cancelled() && needs.changes.outputs."
                                 + output + " != 'false' }}")
                self.assertIn(f"      - {name}\n", jobs()["ci-ok"])
                self.assertNotRegex(self.OWN.sub("", body), r"\.#\w")
                self.assertNotRegex(body, r"\bcargo\b|secrets\.")

    def test_only_downloads_are_cached(self):
        nightly = (ROOT / ".github/workflows/blood-nightly.yml").read_text()
        self.assertNotIn("actions/cache", nightly)
        for name in self.JOBS:
            for step in re.findall(r"(?s)uses: actions/cache.*?key:", jobs()[name]):
                self.assertEqual(re.findall(r"(?m)^\s+path: (.*)$", step), ["~/.cache/blood/v1/pkgs"])

    def test_both_halves_run_on_both_processors_but_on_a_pull_request(self):
        body = jobs()["blood"]
        # By the event alone: an output of `changes` that is empty, as when that
        # job failed, would be an error here, and ci-ok takes a skipped job for good.
        self.assertIn("""        arch: ${{ fromJSON(github.event_name == 'pull_request' && '["arm64"]' || '["arm64", "x86-64"]') }}\n"""
                      "        half: [1, 2]\n", body)
        self.assertIn('scripts/blood-fresh scripts/blood-test --half "$HALF"', body)
        self.assertIn("    runs-on: ${{ matrix.arch == 'arm64' && 'ubuntu-24.04-arm' || 'ubuntu-24.04' }}\n", body)

    def run_the_tests(self, picked, log):
        """What blood-test is given when the step that asks bloodtest ended so."""
        steps = {re.search(r"(?m)^(?:name|uses): (.*)$", s).group(1): s for s in re.split(r"(?m)^      - ", jobs()["blood"])[1:]}
        script = re.sub(r"(?m)^ {10}", "", steps["The tests"].split("        run: |\n", 1)[1])
        self.assertIn("          PICKED: ${{ steps.picks.outcome }}\n", steps["The tests"])
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "scripts").mkdir()
            for name, text in (("blood", ""), ("scripts/blood-fresh", f'printf "%s\\n" "$*"; exit {log}\n')):
                Path(tmp, name).write_text("#!/bin/bash\n" + text)
                Path(tmp, name).chmod(0o755)
            return subprocess.run(["bash", "-euo", "pipefail", "-c", script], cwd=tmp, capture_output=True, text=True,
                                  env={"PATH": f"{tmp}:/usr/bin:/bin", "HALF": "1", "PICKED": picked, "RUNNER_TEMP": tmp})

    def test_only_an_answer_of_bloodtest_leaves_a_test_out(self):
        for outcome in ("success", "failure", "cancelled", "skipped", ""):
            with self.subTest(outcome=outcome):
                r = self.run_the_tests(outcome, 0)
                self.assertEqual(r.returncode, 0, r.stderr)
                self.assertEqual(" --without " in r.stdout, outcome == "success", r.stdout)
                self.assertIn("scripts/blood-test --half 1 ", r.stdout)
                # And the tests' own verdict goes through the pipe.
                self.assertEqual(self.run_the_tests(outcome, 1).returncode, 1)

    def test_bloodtest_chooses_on_a_pull_request_alone_and_turns_no_job_red(self):
        steps = re.split(r"(?m)^      - ", jobs()["blood"])
        asks = [s for s in steps if "bloodtest-picks ask" in s]
        self.assertEqual([re.search(r"(?m)^        if: (.*)$", s).group(1) for s in asks],
                         ["${{ github.event_name == 'pull_request' }}",
                          "${{ !cancelled() && github.event_name == 'merge_group' && steps.tests.outcome == 'failure' }}"])
        self.assertIn("        id: picks\n", asks[0])
        # A pull request's run is of its merge, whose first parent is the base.
        self.assertIn("          fetch-depth: 2\n", steps[1])
        self.assertIn(""" ask 'HEAD^1' "$RUNNER_TEMP/bloodtest"\n""", asks[0])
        self.assertIn(' ask "$BASE" "$RUNNER_TEMP/bloodtest" || ', asks[1])
        self.assertNotRegex(jobs()["blood"], r"(?m)^    continue-on-error")
        for step in asks:
            self.assertRegex(step, r"\n        continue-on-error: true\n        timeout-minutes: \d\n")
        tests = next(s for s in steps if "scripts/blood-test --half" in s)
        self.assertNotIn("continue-on-error", tests)
        self.assertNotRegex(tests, r"(?m)^        if:")
        # All that compiles does so whatever was picked.
        check = next(s for s in steps if s.startswith("name: blood check\n"))
        self.assertIn("        if: ${{ matrix.half == 2 }}\n", check)

    # What scripts/test_blood_test.sh, test_blood_build.sh and test_blood_trim.sh
    # read, with the compiler and the shell that they run in.
    TOOLS = ("scripts/blood-test", "scripts/blood-build", "scripts/blood-trim", "scripts/test_blood_test.sh",
             "scripts/test_blood_build.sh", "scripts/test_blood_trim.sh", "nix/blood-release.json",
             "nix/blood-apps.nix", "flake.nix", "flake.lock", "package.lock")

    def test_the_tests_of_the_tools_run_when_they_change_and_with_blood_off_a_pull_request(self):
        body = jobs()["blood-tools"]
        self.assertNotIn("continue-on-error", body)
        for test in (f for f in self.TOOLS if "/test_" in f):
            self.assertRegex(body, rf"(?m)^          {re.escape(test)}$")
            # Every file of this repository that it names is one of them.
            named = set(re.findall(r"(?:/|\b)(blood-(?:test|build|trim|fresh))\b", (ROOT / test).read_text()))
            self.assertLessEqual({f"scripts/{n}" for n in named}, set(self.TOOLS) | {"scripts/blood-fresh"}, test)
        for f, flags in cf.run_classify(CI_YML, [*self.TOOLS, "scripts/blood-fresh"]).items():
            with self.subTest(changed=f):
                self.assertTrue((ROOT / f).is_file(), f)
                self.assertEqual(flags.get("blood_tools"), "true")

    def test_the_jobs_that_swap_programs_know_each_other(self):
        """A name that no job has, or an order that differs, and every job compiles all of it."""
        named = {}
        for job in ("nix-check", "nix-show", "blood-packages", "blood-distro"):
            body = jobs()[job]
            self.assertIn("    permissions:\n      contents: read\n      actions: read\n", body)
            step = next(s for s in re.split(r"(?m)^      - ", body) if "./.github/actions/programs" in s)
            me = re.search(r"(?m)^          me: (.*)$", step).group(1)
            self.assertEqual(me, re.search(r"(?m)^    name: (.*)$", body).group(1))
            peers = re.search(r"(?m)^          peers: \|\n((?:            .*\n)+)", step).group(1)
            parts = [("x86-64", "")] if job.startswith("nix-") else [
                (a, p) for a, ps in ({"x86-64": ("packages", "machines"), "arm64": ("packages", "clients")} if job == "blood-packages"
                                     else {a: ("upgrade", "systems") for a in ("x86-64", "arm64")}).items() for p in ps]
            for arch, part in parts:
                def fill(text):
                    text = re.sub(r"\$\{\{ matrix\.arch == 'x86-64' && '([^']*)' \|\| '([^']*)' \}\}", lambda m: m.group(1 if arch == "x86-64" else 2), text)
                    text = text.replace("${{ matrix.arch }}", arch).replace("${{ matrix.part }}", part)
                    self.assertNotIn("${{", text)
                    return text
                named[fill(me)] = [x.strip() for x in fill(peers).splitlines() if x.strip()]
        self.assertEqual(len(named), 10)
        for me, peers in named.items():
            with self.subTest(job=me):
                plain = [re.sub(r" \+\d+$", "", p) for p in peers]
                self.assertIn(me, plain)
                self.assertGreater(len(peers), 1)
                for p in plain:
                    self.assertEqual(named.get(p), peers)

    def test_what_the_packages_are_made_of_opens_their_gate(self):
        files = ["nix/blood-release.json", "nix/blood-apps.nix", "nix/blood-distro.nix", "nix/blood-portable-cc.nix",
                 "nix/blood-rust-packages.nix", "nix/blood-upgrade-check.nix", "nix/blood-vm-test.nix", "nix/modules/blood.nix", "flake.nix", "src/link.sh", "src/label.sh",
                 *(str(p.relative_to(ROOT)) for pattern in ("src/order/*", "bench/package/package.sh", "bench/package/order*", "bench/package/distro*", "bench/package/processor.sh")
                   for p in ROOT.glob(pattern))]
        for f, flags in cf.run_classify(CI_YML, files).items():
            with self.subTest(file=f):
                self.assertEqual(flags.get("blood_ship"), "true")


class BloodReadsTest(unittest.TestCase):
    def test_what_blood_s_packages_bring_runs_their_jobs(self):
        reads = {path for _nix, path in cf.blood_package_reads(ROOT)}
        self.assertLessEqual({"resources/scoot-session", "NOTICE", "resources/scootgreet",
                              "packaging/deb/scoot.desktop", "packaging/arch/scootbar/bar.toml.example"}, reads)
        # A folder with a name counts by what is taken from it, and whole when
        # that cannot be told.
        self.assertFalse(reads & {"packaging", "resources"}, reads)
        at = "nix/blood-planted.nix"
        for text, want in (('  site = ../site;\n  a = "${site}/site.yaml";\n', "site/site.yaml"),
                           ('  site = ../site;\n  a = "${site}/site.yaml" + site;\n', "site/README.md")):
            errors = new_errors(files={at: text})
            self.assertTrue(any(f"{want} needs blood_ship=true ({at}" in e for e in errors), errors)
        self.assertEqual(new_errors(files={at: "  # ../site\n"}), [])
        # A fileset without documents; with them they are asked for.
        self.assertIn("packaging/rpm/scoot.spec", reads)
        self.assertNotIn("packaging/deb/README.md", reads)
        errors = new_errors(files={at: "  a = ../packaging/deb;\n"})
        self.assertTrue(any("packaging/deb/README.md needs blood_ship=true" in e for e in errors), errors)
        cut = CI_YML.replace("                  nix_flake=true\n                  blood_ship=true ;;\n                scripts/scoot-session-test.sh)",
                             "                  nix_flake=true ;;\n                scripts/scoot-session-test.sh)")
        self.assertNotEqual(cut, CI_YML)
        self.assertTrue(any("resources/scoot-session needs blood_ship=true" in e for e in new_errors(cut)))

    def test_what_blood_s_tests_read_beside_blood_runs_the_blood_job(self):
        at = 'let path = "${std.sys.Env.var("LOOKS") ?? "../looks"}/${name}/look.toml"'
        # Nothing at the root has these names: bad input, or a package.
        noise = 'for bad in ["../x", "..", "../nowhere/", "/a/../looks"] {}'
        blood = {"src/scootui/planted.blood": at + "\n" + noise + "\n"}
        with tempfile.TemporaryDirectory() as tmp:
            reads = cf.blood_reads(scratch_tree(tmp, files=blood))
        self.assertEqual({r for s, r in reads if s.endswith("planted.blood")}, {"looks"})
        self.assertEqual(new_errors(files=blood), [])
        cut = re.sub(r"(?m)^( +looks/\*\)\n(?: +(?!blood=)\w+=true\n)*) +blood=true\n", r"\1", CI_YML)
        self.assertNotEqual(cut, CI_YML)
        errors = new_errors(cut, files=blood)
        self.assertTrue(any("looks/linen/look.toml needs blood=true" in e for e in errors), errors)
        # The scenes of bench/ run in no job of a pull request.
        scene = {"/".join(("bench", "planted.blood")): '"../lab/README.md"\n'}
        self.assertEqual(new_errors(files=scene), [])
        self.assertTrue(new_errors(files={"src/scoot/planted.blood": '"../lab/README.md"\n'}))

    def test_the_hand_probes_stay(self):
        probes = dict(cf.HAND_PROBES)
        self.assertEqual(probes.get("scripts/promo-shots.sh"), "promo")
        self.assertEqual(probes.get("addons/looks/evergreen/credits.json"), "docs_site")


class EventsTest(unittest.TestCase):
    def test_ci_yml_takes_exactly_these_events(self):
        on = re.search(r"(?ms)^on:\n(.*?)^\S", CI_YML).group(1)
        self.assertEqual(sorted(re.findall(r"(?m)^  (\w+):", on)),
                         ["merge_group", "pull_request", "schedule", "workflow_dispatch"])


class CiOkTest(unittest.TestCase):
    def test_only_jobs_that_passed_or_were_skipped_let_it_pass(self):
        self.assertIn("          RESULTS: ${{ join(needs.*.result, ' ') }}\n", jobs()["ci-ok"])
        self.assertIn("          RULES: ${{ needs.repo-rules.result }}\n", jobs()["ci-ok"])
        script = jobs()["ci-ok"].split("        run: |\n")[1]
        passes = lambda results, rules: subprocess.run(
            ["bash", "-e", "-c", script], capture_output=True,
            env={"PATH": "/usr/bin:/bin", "RESULTS": results, "RULES": rules}).returncode == 0
        for end in ("success", "skipped", "failure", "cancelled", "a word that is new"):
            with self.subTest(end):
                self.assertEqual(passes(f"success skipped {end} success", "success"), end in ("success", "skipped"))
                # The rules are asked of every change, so none may skip them.
                self.assertEqual(passes("success success", end), end == "success")


class BloodNightTest(unittest.TestCase):
    def test_every_system_is_tried_each_night_on_both_processors(self):
        # Before a release nothing else tries a change of the programs there.
        night = (ROOT / ".github/workflows/blood-nightly.yml").read_text()
        self.assertRegex(night, r"(?m)^  schedule:\n    - cron: '\d+ \d+ \* \* \*'$")
        job = cf.jobs(night)["distro"]
        known = set(re.findall(r"(?m)^        (\w+)\) image=", (ROOT / "bench/package/distro.sh").read_text()))
        self.assertLessEqual({"debian12", "fedora43", "arch"}, known)
        parts = re.findall(r"(?m)^          - arch: (.+)\n            runner: (.+)\n            deb: (.+)\n            systems: (.+)$", job)
        # Arch has no image for arm64.
        self.assertEqual({(*p[:3], frozenset(p[3].split())) for p in parts},
                         {("arm64", "ubuntu-24.04-arm", "arm64", frozenset(known - {"arch"})),
                          ("x86-64", "ubuntu-24.04", "amd64", frozenset(known))})
        self.assertIn("    runs-on: ${{ matrix.runner }}\n", job)
        self.assertNotIn("continue-on-error", job)
        # The build, the upgrade check and the systems, as ci.yml's job has them.
        for line in jobs()["blood-distro"].split("        run: |\n", 2)[2].split("\n\n")[0].splitlines():
            self.assertIn(line.strip(), [l.strip() for l in job.splitlines()])
        step = re.search(r"(?ms)^      - name: Build, install, use, remove\n.*?(?=^      - )", job)[0]
        self.assertNotRegex(step, r"(?m)^        if:")
        self.assertIn("          SYSTEMS: ${{ matrix.systems }}\n", step)
        # Left out only by the job that says what runs tonight.
        self.assertIn("    needs: changed\n", job)
        self.assertEqual(cf.job_if(job), "${{ !cancelled() && needs.changed.outputs.distro != 'false' }}")
        self.assertIn("      distro: ${{ steps.look.outputs.distro }}\n", cf.jobs(night)["changed"])


class NoDiffEventsRunEverythingTest(unittest.TestCase):
    """The nightly, a dispatch, and a merge group whose base can't be
    fetched classify no diff, so every job runs. That rests on each
    output's starting value in the classify step being `true`: one that
    started `false` would skip its jobs on those events with nothing else
    failing, since a pull request's diff resets every value before the arms
    run."""

    EVENTS = {
        "schedule": "",
        "workflow_dispatch": "",
        # The group's base can't be fetched: the scratch repository has no
        # `origin`, as when the fetch fails in CI.
        "merge_group": "0123456789abcdef0123456789abcdef01234567",
    }

    @staticmethod
    def mapped_outputs():
        """The classify outputs the `changes` job maps to its own."""
        return set(re.findall(r"\$\{\{ steps\.classify\.outputs\.(\w+) \}\}", jobs()["changes"]))

    @staticmethod
    def run_event(event, mq_base, script=None, only=""):
        script = ClassifyStepTest.classify_script() if script is None else script
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            git = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a],
                                            cwd=tmp, check=True, capture_output=True)
            git("init", "-q")
            # Two commits, so a diff would have something to read.
            (tmp / "a.md").write_text("a\n")
            git("add", "-A")
            git("commit", "-q", "-m", "base")
            (tmp / "a.md").write_text("b\n")
            git("commit", "-q", "-am", "change")
            out = tmp / "out"
            out.write_text("")
            env = {"PATH": f"{Path(sys.executable).parent}:/usr/bin:/bin",
                   "EVENT": event, "MQ_BASE": mq_base, "ONLY": only, "GITHUB_OUTPUT": str(out)}
            subprocess.run(["bash", "-e", "-c", script], cwd=tmp, env=env, check=True,
                           capture_output=True)
            return dict(line.split("=", 1) for line in out.read_text().split())

    @staticmethod
    def off(event):
        """The night has the Debian, Fedora and Arch packages in blood-nightly.yml."""
        return {"blood_distro"} if event == "schedule" else set()

    def test_every_output_is_true_on_each_event_with_no_diff(self):
        mapped = self.mapped_outputs()
        self.assertGreater(len(mapped), 8, "the changes job's output mapping")
        for event, mq_base in self.EVENTS.items():
            with self.subTest(event=event):
                got = self.run_event(event, mq_base)
                self.assertEqual(set(got), mapped, "the step writes exactly the mapped outputs")
                self.assertEqual({k for k, v in got.items() if v != "true"}, self.off(event))

    def test_the_arm64_packages_that_the_schedule_leaves_out_are_in_the_night_of_blood(self):
        here = jobs()["blood-packages"]
        self.assertIn("""include: ${{ fromJSON(github.event_name == 'schedule' && '[]' || """
                      """'[{"arch":"arm64","part":"packages"},{"arch":"arm64","part":"clients"}]') }}\n""", here)
        night = cf.jobs((ROOT / ".github/workflows/blood-nightly.yml").read_text())
        self.assertIn("        run: bench/package/package.sh\n", night["walks"])
        for job in ("walks", "machine"):
            self.assertIn("    runs-on: ubuntu-24.04-arm\n", night[job])
        self.assertIn("for storm in number-storm request-storm; do\n", here)
        for storm in ("number-storm", "request-storm"):
            seconds = re.search(rf"/{storm}\.py \"\$scoot\" --seconds (\d+)", night["machine"]).group(1)
            self.assertGreater(int(seconds), int(re.search(r"seconds=(\d+); ", here).group(1)))
        self.assertIn("far-hostile.py", night["machine"])
        # What else an arm64 runner does there would be lost.
        steps = re.findall(r"(?m)^      - name: (.*)\n(?:        if: (.*)\n)?", here)
        self.assertEqual([n for n, cond in steps if "== 'machines'" not in cond],
                         ["The packages, and hostile clients"])

    def test_a_dispatch_for_blood_runs_its_jobs_alone(self):
        got = self.run_event("workflow_dispatch", "", only="blood")
        self.assertEqual({k for k, v in got.items() if v == "true"}, {"blood", "blood_tools", "blood_ship", "blood_distro"})
        # Whoever asks for everything gets it, and no other event is narrowed.
        for event, only in (("workflow_dispatch", "everything"), ("schedule", "blood")):
            with self.subTest(event=event, only=only):
                got = self.run_event(event, "", only=only)
                self.assertEqual({k for k, v in got.items() if v != "true"}, self.off(event))

    def test_a_pull_request_with_the_same_change_runs_nothing(self):
        # The control: the same scratch change, read as a pull request's
        # diff, is a docs-only change and starts no job, so the test above
        # sees the starting values and not the arms.
        got = self.run_event("pull_request", "")
        self.assertEqual({k for k, v in got.items() if v == "true"}, set())

    def test_a_starting_value_of_false_fails_the_check(self):
        script = ClassifyStepTest.classify_script()
        for name in ("greeter_vm", "nix_flake", "lab"):
            with self.subTest(name=name):
                line = f"\n{name}=true\n"
                self.assertTrue(line in script, f"no {line.strip()!r} line in the classify step")
                planted = script.replace(line, f"\n{name}=false\n", 1)
                got = self.run_event("workflow_dispatch", "", planted)
                self.assertEqual({k for k, v in got.items() if v != "true"}, {name})


if __name__ == "__main__":
    sys.exit(parallel_tests.main(__file__))
