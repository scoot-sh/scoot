#!/usr/bin/env python3
"""Table-driven test for ci.yml's classify case block: filters cannot rot.

Runs the actual `case` block extracted from .github/workflows/ci.yml over a
broad path sample and asserts the expected job set per path. The expectations
encode the dependency closures (see scripts/check-ci-filters.py for the
derivation): a change to shared code fans out to its dependents and nothing
more; unknown paths fail open (everything true); docs-only paths run
nothing.

Run: python3 scripts/test_check_ci_filters.py [repo-root]
"""
import importlib.util
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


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
JOBS = list(dict.fromkeys(cf.classify_outputs(CI_YML).values()))


def classify(paths):
    """The variables after the real case block sees `paths` in one change."""
    got = {v: "false" for v in JOBS}
    for flags in cf.run_classify(CI_YML, paths).values():
        for v, value in flags.items():
            if value == "true":
                got[v] = "true"
    return got


# Path -> the jobs that must be true (subset assertion: extra true is
# fail-open and allowed, missing true is an under-trigger bug). `all` means
# every job true; `none` means every job false.
CASES = {
    # compositor side
    "crates/scoot/src/compositor/mod.rs": {"scoot"},
    "crates/scoot-core/src/lib.rs": {"scoot", "scootbg", "scootbar", "portal"},
    "crates/scoot-ipc/src/socket.rs": {"scoot", "scootbg", "scootbar", "portal"},
    "crates/scootctl/src/main.rs": {"scoot"},
    "crates/scoot-look/src/schema.rs": {"scoot", "scootbar", "scootlaunch", "scootnotify",
                                        "scootgreet", "look", "lab"},
    "crates/scoot-rt/src/lib.rs": {"scoot", "scootbar", "scootlaunch", "scootnotify",
                                   "scootgreet", "portal"},
    "crates/scoot-dbus/src/conn.rs": {"scoot", "scootbar", "scootlaunch", "scootnotify", "portal"},
    "crates/scootui/src/canvas.rs": {"scoot", "scootbar", "scootlaunch", "scootnotify",
                                     "scootgreet", "scootlock"},
    "crates/scootbg-mem/src/lib.rs": {"scoot", "scootbg", "scootbar", "scootlaunch", "scootnotify",
                                      "scootgreet", "portal"},
    # leaf apps (plus the integration jobs that run on either side).
    # scootbar fans out to scoot too: the look-golden suite runs the real
    # bar beside its headless scoot in the scoot jobs.
    # scootbg runs the look job too (scoot-look pins its MAX_SIDE), and
    # the sample-image path runs scoot (scootctl samples through it).
    "crates/scootbg/src/main.rs": {"scootbg", "look"},
    "crates/scootbg/src/sample.rs": {"scootbg", "look", "scoot"},
    "crates/scootbg/src/sample/tests.rs": {"scootbg", "look", "scoot"},
    "crates/scootbg/src/cli.rs": {"scootbg", "look", "scoot"},
    "crates/scootbar/src/main.rs": {"scoot", "scootbar"},
    "crates/scootlaunch/src/main.rs": {"scootlaunch"},
    "crates/scootnotify/src/main.rs": {"scootnotify"},
    "crates/scootgreet/src/main.rs": {"scootgreet"},
    "crates/scootgreet/fuzz/fuzz_targets/frame.rs": {"scootgreet"},
    "scripts/check-scootgreet-unsafe": {"scootgreet"},
    "scripts/scootgreet-greetd-test": {"scootgreet"},
    "crates/scootlock/src/main.rs": {"scootlock"},
    "crates/scoot-globalshortcuts-portal/src/main.rs": {"portal"},
    "crates/scootbar/Cargo.toml": {"scoot", "scootbar"},
    "crates/scootui/Cargo.toml": {"scoot", "scootbar", "scootlaunch", "scootnotify", "scootgreet"},
    # shared roots and infra: fail open
    "Cargo.toml": {"scoot", "scootbg", "scootbar", "scootlaunch",
                   "scootnotify", "scootgreet", "portal", "look"},
    "Cargo.lock": {"scoot", "scootbg", "scootbar", "scootlaunch",
                   "scootnotify", "scootgreet", "portal", "look"},
    "flake.nix": {"scoot", "scootbg", "scootbar", "scootlaunch",
                  "scootnotify", "scootgreet", "portal", "look"},
    ".github/workflows/ci.yml": {"scoot", "scootbg", "scootbar", "scootlaunch",
                                 "scootnotify", "scootgreet", "portal", "look"},
    # owned elsewhere: nothing here
    # the tour poster's caption, which the promo job checks
    "README.md": {"promo"},
    "docs/scootbar/README.md": set(),
    "dev/ci.md": set(),
    "site/src/content/docs/scoot/index.mdx": {"docs_site"},
    "packaging/arch/PKGBUILD": set(),
    "packaging/deb/control": set(),
    "packaging/rpm/scoot.spec": set(),
    # read at flake evaluation by the shipped-looks agreement check
    "docs/examples/afterglow/scoot.toml": {"scoot", "lab"},
    "docs/examples/afterglow/bar.toml": {"scoot", "lab"},
    "docs/examples/afterglow/foot.ini": {"scoot", "lab"},
    "docs/examples/afterglow/launch.toml": {"lab", "docs_site"},
    "docs/examples/afterglow/notify.toml": {"lab", "docs_site"},
    # the design lab, and what it reads (presets from looks/, their
    # desktops from docs/examples/*/{scoot.toml,bar.toml,foot.ini,
    # launch.toml,notify.toml})
    # The docs site serves the lab's bundle at /lab/ (nix/design-lab.nix),
    # so what the bundle is built from runs docs_site too; the lab's tests
    # and tools are not in it, bar the bundle gate.
    "lab/src/state.ts": {"lab", "docs_site"},
    "lab/package.json": {"lab", "lab_gl", "docs_site"},
    "lab/README.md": set(),
    "lab/tests/bundle.test.ts": {"lab"},
    "lab/scripts/foo.mjs": {"lab"},
    "lab/scripts/check-bundle.mjs": {"lab", "docs_site"},
    # lab assets and their manifest: the lab job's check-assets step, and
    # the /lab/ bundle imports them
    "lab/assets/manifest.json": {"lab", "lab_gl", "docs_site"},
    "lab/assets/kenney-rock-03.glb": {"lab", "lab_gl", "docs_site"},
    "crates/scootbar/default-bar.toml": {"scoot", "scootbar", "lab", "docs_site"},
    "looks/afterglow/look.toml": {"scoot", "look", "scootbg", "lab", "docs_site"},
    # what decides a baked wallpaper's pixels: the lab job and the GL
    # determinism job (lab-gl); the sources also build the /lab/ bundle
    "lab/src/wallpaper/gl/terrain.ts": {"lab", "lab_gl", "docs_site"},
    "lab/src/wallpaper/prims.ts": {"lab", "lab_gl", "docs_site"},
    "lab/src/tokens/color.ts": {"lab", "lab_gl", "docs_site"},
    "lab/src/tokens/delta-e.ts": {"lab", "lab_gl", "docs_site"},
    "lab/scripts/bake.cjs": {"lab", "lab_gl"},
    "lab/scripts/gl-determinism.cjs": {"lab", "lab_gl"},
    "lab/scripts/gl-determinism-scenes.ts": {"lab", "lab_gl"},
    # the engine's tests and their scenes: the lab job only
    "lab/tests/gl-determinism-scenes.test.ts": {"lab"},
    "lab/pnpm-lock.yaml": {"lab", "lab_gl", "docs_site"},
    "looks/afterglow/wallpaper.webp": {"scoot", "look", "scootbg", "scootnotify", "lab", "docs_site"},
    "looks/afterglow/wallpaper.scene.json": {"scoot", "look", "scootbg", "scootnotify", "lab", "docs_site"},
    "flake.lock": {"lab", "lab_gl"},
    "docs/examples/afterglow/regreet.css": {"docs_site", "lab"},
    # generated leaves pinned by lab/scripts/look-leaves.py --check
    "docs/examples/afterglow/helix/config.toml": {"lab"},
    "docs/examples/afterglow/btop/btop.conf": {"lab"},
    "docs/examples/afterglow/starship.toml": {"lab"},
    "vm/compositor-deps.nix": {"scoot", "scootbg", "scootbar", "scootlaunch",
                               "scootnotify", "scootgreet", "portal", "look", "lab"},
    "resources/scoot-session": {"session"},
    # the feature matrix: the jobs that call it
    "scripts/clippy-features": {"scoot", "scootbar", "scootbg", "scootlaunch"},
    "scripts/test_clippy_features.py": set(),
}


# Jobs a path must NOT run (a narrowing, proven safe in the PR that added it).
NOT_RUN = {
    # the greeter is a leaf: nothing else builds on it
    "crates/scootgreet/src/main.rs": {"scoot", "scootbg", "scootbar", "scootlaunch",
                                      "scootnotify", "portal", "look", "lab"},
    # example prose and assets nothing evaluates
    "docs/examples/afterglow/README.md": {"scoot", "lab"},
    "docs/examples/afterglow/launch.toml": {"scoot"},
    "docs/examples/afterglow/helix/config.toml": {"scoot"},
    # the lab runs its own job and the docs site (which serves its bundle
    # at /lab/), never the catch-all, and the GL determinism job only for
    # what decides a wallpaper's pixels
    "lab/assets/kenney-rock-03.glb": {"scoot", "scootbg", "scootbar", "scootlaunch",
                                      "scootnotify", "portal", "look",
                                      "release_config", "session"},
    "lab/src/state.ts": {"scoot", "scootbg", "scootbar", "scootlaunch",
                         "scootnotify", "scootgreet", "portal", "look",
                         "release_config", "session", "lab_gl"},
    "lab/src/wallpaper/gl/terrain.ts": {"scoot", "scootbg", "scootbar",
                                        "scootlaunch", "scootnotify", "scootgreet", "portal", "look",
                                        "release_config", "session"},
    "lab/scripts/raster-fuzz.cjs": {"lab_gl", "docs_site"},
    "lab/scripts/bake.cjs": {"docs_site"},
    "lab/README.md": {"lab_gl"},
    "lab/src/wallpaper/README.md": {"lab_gl"},
    "looks/afterglow/look.toml": {"lab_gl"},
    # a look's wallpaper is a credited photo that nothing bakes: the GL
    # determinism job renders the engine's test scenes, never a look's file
    "looks/afterglow/wallpaper.webp": {"lab_gl"},
    "looks/afterglow/apps/foot.ini": {"lab_gl"},
    # the lab's tests and tools are not in the bundle: lab job only
    "lab/tests/bundle.test.ts": {"scoot", "scootbg", "scootbar", "scootlaunch",
                                 "scootnotify", "scootgreet", "portal", "look",
                                 "release_config", "docs_site", "session", "lab_gl"},
    "lab/scripts/foo.mjs": {"scoot", "scootbg", "scootbar", "scootlaunch",
                            "scootnotify", "scootgreet", "portal", "look",
                            "release_config", "docs_site", "session", "lab_gl"},
    "lab/scripts/check-bundle.mjs": {"scoot", "scootbg", "scootbar", "scootlaunch",
                                     "scootnotify", "scootgreet", "portal", "look",
                                     "release_config", "session", "lab_gl"},
    "crates/scootbar/default-bar.toml": {"scootbg", "scootlaunch", "scootgreet",
                                         "portal", "look", "release_config",
                                         "session"},
    "docs/examples/afterglow/notify.toml": {"scoot", "scootbg", "scootbar",
                                         "scootlaunch", "scootnotify", "scootgreet", "portal", "look",
                                         "release_config", "session"},
    # the feature matrix runs in the linux, scootbar, scootbg and scootlaunch
    # jobs; its tests in repo-rules, which runs on every change
    "scripts/clippy-features": {"scootnotify", "scootgreet", "scootlock",
                                "portal", "look", "lab", "release_config", "session"},
    "scripts/test_clippy_features.py": {"scoot", "scootbg", "scootbar", "scootlaunch",
                                        "scootnotify", "scootgreet", "portal", "look", "lab",
                                        "release_config", "session"},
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
        self.assertIn("linux", needs)
        self.assertNotIn("macos", needs)



# --- the derivation itself: plant drift in a scratch tree, it must fail ------
def scratch_tree(tmp, ci_yml=CI_YML, crates=None, files=None):
    """A tree that is ROOT through symlinks, with its own ci.yml, extra
    crates ({dir: {relative path: text}}) and extra files ({path from the
    root: text or bytes}; a top-level directory they land in becomes a real
    one whose entries link to ROOT's)."""
    tmp = Path(tmp)
    for entry in ROOT.iterdir():
        if entry.name not in (".github", "crates", ".git", "target"):
            (tmp / entry.name).symlink_to(entry)
    (tmp / ".github/workflows").mkdir(parents=True)
    (tmp / ".github/workflows/ci.yml").write_text(ci_yml)
    (tmp / "crates").mkdir()
    for crate in (ROOT / "crates").iterdir():
        if crate.is_dir():
            (tmp / "crates" / crate.name).symlink_to(crate)
    for dirname, files in (crates or {}).items():
        for rel, text in files.items():
            path = tmp / "crates" / dirname / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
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


def crate(name, lib="", tests=None, deps=()):
    manifest = f'[package]\nname = "{name}"\nversion = "0.0.0"\nedition = "2021"\n'
    if deps:
        manifest += "\n[dependencies]\n" + "".join(f'{d} = {{ path = "../{d}" }}\n' for d in deps)
    files = {"Cargo.toml": manifest, "src/lib.rs": lib}
    if tests is not None:
        files["src/tests.rs"] = tests
    return files


BASELINE = None


def new_errors(ci_yml=CI_YML, crates=None, files=None, **kw):
    """check()'s messages on a scratch tree, minus the real repo's own."""
    global BASELINE
    if BASELINE is None:
        BASELINE = set(cf.check(ROOT))
    with tempfile.TemporaryDirectory() as tmp:
        tree = scratch_tree(tmp, ci_yml, crates, files)
        return [e for e in cf.check(tree, **kw) if e not in BASELINE]


class RepoPassesTest(unittest.TestCase):
    def test_the_repo_has_no_under_trigger_or_malformed_gate(self):
        self.assertEqual(cf.check(ROOT), [])


class JobsFromCiYmlTest(unittest.TestCase):
    def test_a_narrower_arm_for_one_crate_file_is_held_to_the_crates_fan_out(self):
        arm = "crates/scoot/src/compositor/test_hotplug.rs)\n"
        start = CI_YML.index(arm) + len(arm)
        end = CI_YML.index(";;", start) + 2
        ci = CI_YML[:start] + "                  scoot=true ;;" + CI_YML[end:]
        errors = new_errors(ci)
        self.assertTrue(any("test_hotplug.rs must run job scootlock" in e for e in errors), errors)

    def test_each_probe_is_classified_on_its_own(self):
        got = cf.run_classify(CI_YML, ["Cargo.toml", "dev/ci.md"])
        self.assertEqual(got["Cargo.toml"]["scoot"], "true")
        self.assertEqual(set(got["dev/ci.md"].values()), {"false"})

    def test_a_planted_job_the_filters_do_not_cover_fails(self):
        # scootlaunch changes run the scootlaunch job, never `look`.
        ci = plant_job(CI_YML, "planted", "cargo nextest run -p scootlaunch", gate="look")
        errors = new_errors(ci)
        self.assertTrue(any("job planted" in e and "crates/scootlaunch/" in e for e in errors), errors)
        # its dependencies too: scoot-rt is in scootlaunch's closure
        self.assertTrue(any("job planted" in e and "crates/scoot-rt/" in e for e in errors), errors)

    def test_a_planted_job_the_filters_cover_passes(self):
        ci = plant_job(CI_YML, "planted", "cargo nextest run -p scoot-look", gate="look")
        self.assertEqual(new_errors(ci), [])

    def test_a_job_gated_on_either_of_two_outputs_passes_when_one_is_set(self):
        if_ = ("${{ !cancelled() && (needs.changes.outputs.promo != 'false' || "
               "needs.changes.outputs.look != 'false') }}")
        ci = plant_job(CI_YML, "planted", "cargo nextest run -p scoot-look", if_=if_)
        self.assertEqual(new_errors(ci), [])

    def test_a_new_classify_output_is_simulated_without_an_edit(self):
        ci = CI_YML.replace(
            "      promo: ${{ steps.classify.outputs.promo }}\n",
            "      promo: ${{ steps.classify.outputs.promo }}\n"
            "      widget: ${{ steps.classify.outputs.widget }}\n", 1)
        self.assertIn("widget", cf.classify_outputs(ci).values())
        # nothing sets widget, so a cargo job gated on it is an under-trigger
        ci = plant_job(ci, "planted", "cargo test -p scootgreet", gate="widget")
        errors = new_errors(ci)
        self.assertTrue(any("job planted" in e and "['widget']" in e for e in errors), errors)

    def test_a_job_gated_on_an_output_the_changes_job_lacks_fails(self):
        ci = plant_job(CI_YML, "planted", "cargo test -p scootgreet", gate="nosuch")
        errors = new_errors(ci)
        self.assertTrue(any("unknown output" in e and "planted" in e for e in errors), errors)

    def test_the_derived_variables_include_every_output(self):
        self.assertIn("promo", JOBS)
        self.assertIn("scootlock", JOBS)
        self.assertIn("release_config", JOBS)

    def test_only_cargo_commands_name_a_jobs_crates(self):
        packages = {"scoot", "scootbg", "scoot-look"}
        text = ('        run: mkdir -p scoot\n'
                '      # cargo build -p scootbg\n'
                '          cargo nextest run -p scoot-look --package=scoot\n'
                '          scripts/ci-cargo-test -p scootbg\n')
        self.assertEqual(cf.job_packages(text, packages), {"scoot-look", "scoot", "scootbg"})
        self.assertEqual(cf.job_packages("run: mkdir -p scoot\n# cargo build -p scootbg\n", packages),
                         set())


class ClippyFeaturesTest(unittest.TestCase):
    """scripts/clippy-features PKG... lints the crates it names, and a
    change to the script runs every job that calls it."""

    def test_the_scripts_words_are_the_jobs_crates_and_its_tests_are_compiled(self):
        packages = {"scootbar", "scootui", "scootbg-mem"}
        text = "          scripts/clippy-features scootbar scootui && echo done\n"
        self.assertEqual(cf.job_packages(text, packages), {"scootbar", "scootui"})
        self.assertEqual(cf.job_packages(text, packages, tested_only=True), {"scootbar", "scootui"})

    def test_a_comment_after_the_call_names_no_crate(self):
        packages = {"scootbar", "scoot"}
        for comment in ("# not scoot yet", "# scoot's sets: later", "&& true  # scripts/clippy-features scoot"):
            with self.subTest(comment=comment):
                text = f"          scripts/clippy-features scootbar {comment}\n"
                self.assertEqual(cf.job_packages(text, packages), {"scootbar"})

    def test_list_and_names_build_nothing(self):
        packages = {"scootbar"}
        for text in ("modules=$(scripts/clippy-features --names scootbar)\n",
                     "scripts/clippy-features --list scootbar\n"):
            with self.subTest(text=text):
                self.assertEqual(cf.job_packages(text, packages), set())
                self.assertFalse(cf.runs_cargo(text))

    def test_a_case_pattern_naming_the_script_is_no_call(self):
        self.assertFalse(cf.runs_cargo("                scripts/clippy-features)\n"))
        self.assertFalse(cf.runs_cargo("                scripts/clippy-features | other)\n"))

    def test_a_planted_job_calling_the_script_is_held_to_its_crates(self):
        errors = new_errors(plant_job(CI_YML, "planted", "scripts/clippy-features scootlaunch",
                                      gate="look"))
        self.assertTrue(any("job planted" in e and "crates/scootlaunch/" in e for e in errors), errors)

    def test_a_call_naming_no_crate_is_unattributed(self):
        errors = new_errors(plant_job(CI_YML, "planted", 'scripts/clippy-features "$PKG"', gate="look"))
        self.assertTrue(any("unattributed" in e and "planted" in e for e in errors), errors)

    def test_a_script_change_must_run_every_job_that_calls_it(self):
        errors = new_errors(plant_job(CI_YML, "planted", "scripts/clippy-features scoot-look",
                                      gate="look"))
        self.assertTrue(any("scripts/clippy-features must run job planted" in e for e in errors),
                        errors)
        arm = "                scripts/clippy-features)\n"
        start = CI_YML.index(arm) + len(arm)
        end = CI_YML.index(";;", start) + 2
        errors = new_errors(CI_YML[:start] + "                  scootbar=true ;;" + CI_YML[end:])
        self.assertTrue(any("scripts/clippy-features must run job scootbg" in e for e in errors),
                        errors)


class DevDependencyTest(unittest.TestCase):
    """Cargo builds dev-dependencies only for a crate whose tests it compiles."""

    NORMAL = {"a": {"b"}, "b": set(), "c": set(), "d": set()}
    DEV = {"a": {"c"}, "b": {"d"}, "c": set(), "d": set()}

    def test_a_tested_crates_dev_deps_count_but_not_its_deps_dev_deps(self):
        self.assertEqual(cf.closure({"a"}, self.NORMAL, {"a"}, self.DEV), {"a", "b", "c"})

    def test_a_crate_only_built_brings_no_dev_deps(self):
        self.assertEqual(cf.closure({"a"}, self.NORMAL, set(), self.DEV), {"a", "b"})

    def test_scootlock_does_not_build_scootctls_dev_dep_scoot_dbus(self):
        _dirs, normal, dev = cf.workspace(ROOT)
        self.assertIn("scoot-dbus", dev["scootctl"])
        text = cf.jobs(CI_YML)["scootlock"]
        packages = set(normal)
        tested = cf.job_packages(text, packages, tested_only=True)
        self.assertNotIn("scoot", tested)
        crates = cf.closure(cf.job_packages(text, packages), normal, tested, dev)
        self.assertIn("scootctl", crates)
        self.assertNotIn("scoot-dbus", crates)


class UnattributedCommandTest(unittest.TestCase):
    def test_a_cargo_command_naming_no_crate_fails(self):
        for run in ("cargo nextest run -p $PKG", "cargo test --workspace"):
            with self.subTest(run=run):
                ci = plant_job(CI_YML, "planted", f"{run} && cargo build -p scoot-look", gate="look")
                errors = new_errors(ci)
                self.assertTrue(any("unattributed" in e and "planted" in e for e in errors), errors)

    def test_the_allowed_commands_say_why(self):
        for pattern, why in cf.UNATTRIBUTED:
            with self.subTest(pattern=pattern):
                self.assertTrue(why)
        lines = [l for t in cf.jobs(CI_YML).values() for l in cf._lines(t)]
        for pattern, _why in cf.UNATTRIBUTED:
            with self.subTest(pattern=pattern):
                self.assertTrue(any(re.search(pattern, l) for l in lines), f"{pattern} matches nothing")

    def test_a_continued_line_is_one_command(self):
        job = ("  planted:\n    needs: changes\n"
               "    if: ${{ !cancelled() && needs.changes.outputs.look != 'false' }}\n"
               "    runs-on: ubuntu-latest\n    steps:\n      - run: |\n"
               "          cargo nextest run \\\n            -p scootlaunch\n\n")
        ci = CI_YML.replace("\n  ci-ok:\n", "\n" + job + "  ci-ok:\n", 1)
        errors = new_errors(ci)
        self.assertTrue(any("job planted" in e and "crates/scootlaunch/" in e for e in errors), errors)


class NoCrateJobTest(unittest.TestCase):
    """A job whose cargo commands name no crate is still checked."""

    def test_a_workspace_only_job_run_always_fails_twice(self):
        ci = plant_job(CI_YML, "wsonly", "cargo nextest run --workspace", if_="${{ always() }}")
        errors = new_errors(ci)
        self.assertTrue(any("bad gate" in e and "wsonly" in e for e in errors), errors)
        self.assertTrue(any("unattributed" in e and "wsonly" in e for e in errors), errors)

    def test_a_gated_workspace_only_job_is_unattributed(self):
        for run in ("cargo nextest run --workspace", "cargo test --workspace",
                    "cargo doc --workspace", 'cargo test -p "$PKG"'):
            with self.subTest(run=run):
                errors = new_errors(plant_job(CI_YML, "wsonly", run, gate="look"))
                self.assertTrue(any("unattributed" in e and "wsonly" in e for e in errors), errors)

    def test_a_quoted_crate_is_attributed(self):
        errors = new_errors(plant_job(CI_YML, "quoted", 'cargo nextest run -p "scootlaunch"', gate="look"))
        self.assertFalse(any("unattributed" in e for e in errors), errors)
        self.assertTrue(any("job quoted" in e and "crates/scootlaunch/" in e for e in errors), errors)

    def test_an_allowed_command_alone_still_needs_the_strict_gate(self):
        ci = plant_job(CI_YML, "fuzzonly", "cargo fuzz run frame", if_="${{ always() }}")
        errors = new_errors(ci)
        self.assertTrue(any("bad gate" in e and "fuzzonly" in e for e in errors), errors)
        self.assertFalse(any("unattributed" in e for e in errors), errors)


class ReadExemptionTest(unittest.TestCase):
    SHOTS = ("crates/scootlock/tests/shots.rs", "addons/looks")

    def test_the_exemption_hides_a_real_read(self):
        errors = cf.check(ROOT, read_exemptions={})
        self.assertTrue(any("job scootlock" in e and "addons/looks" in e for e in errors), errors)

    def test_an_exemption_for_a_read_that_is_gone_is_stale(self):
        exemptions = dict(cf.READ_EXEMPTIONS)
        exemptions[("crates/scootlock/tests/shots.rs", "looks/nope")] = ("SCOOTLOCK_SHOTS", "x")
        errors = cf.check(ROOT, read_exemptions=exemptions)
        self.assertTrue(any("stale exemption" in e and "looks/nope" in e for e in errors), errors)

    def test_an_exemption_is_stale_once_a_workflow_sets_its_variable(self):
        job = ("  shots:\n    runs-on: ubuntu-latest\n    env:\n"
               "      SCOOTLOCK_SHOTS: /tmp/shots\n    steps:\n      - run: true\n\n")
        ci = CI_YML.replace("\n  ci-ok:\n", "\n" + job + "  ci-ok:\n", 1)
        errors = new_errors(ci)
        self.assertTrue(any("stale exemption" in e and "names it" in e and "ci.yml" in e
                            for e in errors), errors)

    def test_a_comment_or_a_longer_name_does_not_set_the_variable(self):
        job = ("  shots:\n    runs-on: ubuntu-latest\n    env:\n"
               "      SCOOTLOCK_SHOTS_PICTURE: /tmp/me.png\n    steps:\n"
               "      # SCOOTLOCK_SHOTS=dir would write the shots\n      - run: true\n\n")
        ci = CI_YML.replace("\n  ci-ok:\n", "\n" + job + "  ci-ok:\n", 1)
        self.assertEqual(new_errors(ci), [])

    SETTINGS = {
        "nix/set-env.nix": 'makeWrapper $src $out/bin/x --set-env SCOOTLOCK_SHOTS /tmp/shots\n',
        "nix/wrap.nix": 'wrapProgram $out/bin/x --set SCOOTLOCK_SHOTS /tmp/shots\n',
        "scripts/environ.py": 'os.environ["SCOOTLOCK_SHOTS"] = out\n',
        "scripts/env-dict.py": 'subprocess.run(cmd, env={**os.environ, "SCOOTLOCK_SHOTS": out})\n',
        "scripts/export.sh": 'SCOOTLOCK_SHOTS=/tmp/shots\nexport SCOOTLOCK_SHOTS\n',
        ".cargo/config.toml": '[env]\nSCOOTLOCK_SHOTS = "/tmp/shots"\n',
        "devenv-extra.nix": '{ env.SCOOTLOCK_SHOTS = "/tmp/shots"; }\n',
        ".config/nextest.toml": '[env]\nSCOOTLOCK_SHOTS = "/tmp/shots"\n',
        ".github/actions/shots/action.yml":
            'runs:\n  using: composite\n  steps:\n    - run: SCOOTLOCK_SHOTS=/tmp/shots cargo test\n',
        "packaging/arch/shots.install": 'export SCOOTLOCK_SHOTS=/tmp/shots\n',
        # A setting beside a `#` that starts no comment, or before a real one.
        "scripts/quoted-hash.sh": 'run "a # b" SCOOTLOCK_SHOTS=/tmp/shots\n',
        "scripts/quoted-hash-single.sh": "run 'a # b' SCOOTLOCK_SHOTS=/tmp/shots\n",
        "scripts/inner-hash.sh": 'run a#b SCOOTLOCK_SHOTS=/tmp/shots\n',
        "scripts/then-comment.sh": 'export SCOOTLOCK_SHOTS=/tmp/shots # write the shots\n',
        # Echoed text can be a setting, with the redirect lines away, so
        # every echo of the name counts.
        "scripts/github-env.sh":
            '{\n  echo "SCOOTLOCK_SHOTS=/tmp/shots"\n} >>"$GITHUB_ENV"\n',
    }
    NOT_SETTINGS = {
        "scripts/__pycache__/test_check_ci_filters.cpython-313.pyc":
            b"\x00\x01SCOOTLOCK_SHOTS: /tmp/shots",
        "scripts/__pycache__/notes.txt": "SCOOTLOCK_SHOTS=/tmp/shots\n",
        "scripts/blob.bin": b"SCOOTLOCK_SHOTS=1\x00",
        "scripts/comment.sh": "# SCOOTLOCK_SHOTS=dir writes the shots\n",
        "scripts/trailing.sh": 'run "a b" # SCOOTLOCK_SHOTS=dir writes the shots\n',
        ".github/actions/noted/action.yml": "name: noted # not SCOOTLOCK_SHOTS\n",
        "scripts/longer.sh": "FOO_SCOOTLOCK_SHOTS=1\nSCOOTLOCK_SHOTS_PICTURE=me.png\n",
        "crates/scootplant/build.sh": "SCOOTLOCK_SHOTS=1\n",
    }

    def test_each_way_of_setting_the_variable_is_found(self):
        with tempfile.TemporaryDirectory() as tmp:
            tree = scratch_tree(tmp, files=self.SETTINGS)
            self.assertEqual(sorted(cf._names_variable(tree, "SCOOTLOCK_SHOTS")),
                             sorted(self.SETTINGS))

    def test_bytecode_binaries_comments_and_longer_names_are_not_settings(self):
        with tempfile.TemporaryDirectory() as tmp:
            tree = scratch_tree(tmp, files=self.NOT_SETTINGS)
            self.assertEqual(cf._names_variable(tree, "SCOOTLOCK_SHOTS"), [])

    def test_a_cached_test_module_leaves_the_repo_passing(self):
        errors = new_errors(files={
            "scripts/__pycache__/test_check_ci_filters.cpython-313-pytest-9.1.1.pyc":
                b"\xe3\x00\x00SCOOTLOCK_SHOTS: /tmp/shots\x00"})
        self.assertEqual(errors, [])

    def test_a_planted_setting_makes_the_exemption_stale(self):
        errors = new_errors(files={".cargo/config.toml": '[env]\nSCOOTLOCK_SHOTS = "/tmp"\n'})
        self.assertTrue(any("stale exemption" in e and ".cargo/config.toml names it" in e
                            for e in errors), errors)

    def test_an_exemption_whose_source_no_longer_names_its_variable_is_stale(self):
        exemptions = {self.SHOTS: ("SCOOTLOCK_SHOTS_GONE", "x")}
        errors = cf.check(ROOT, read_exemptions=exemptions)
        self.assertTrue(any("stale exemption" in e and "no longer reads it" in e for e in errors), errors)

    def test_only_code_that_reads_the_variable_keeps_the_exemption(self):
        read = 'const LOOKS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../addons/looks");\n'
        source = "crates/scootplant/tests/shots.rs"
        exemptions = {**cf.READ_EXEMPTIONS, (source, "addons/looks"): ("PLANT_SHOTS", "x")}
        for code, stale in (
            ('fn f() { std::env::var_os("PLANT_SHOTS"); }', False),
            ('fn f() { env::var( "PLANT_SHOTS" ); }', False),
            ('//! Runs only when `PLANT_SHOTS=DIR` is set.', True),
            ('// was: var_os("PLANT_SHOTS")', True),
            ('/* was: /* nested */ var_os("PLANT_SHOTS") */', True),
            ('fn f() { panic!("set PLANT_SHOTS"); }', True),
            ('fn f() { std::env::var_os("PLANT_SHOTS_PICTURE"); }', True),
            ('fn f() { std::env::remove_var("PLANT_SHOTS"); }', True),
        ):
            with self.subTest(code=code):
                plant = {**crate("scootplant"), "tests/shots.rs": read + code + "\n"}
                errors = new_errors(crates={"scootplant": plant}, read_exemptions=exemptions)
                self.assertEqual(any("stale exemption" in e and "no longer reads it" in e
                                     for e in errors), stale, errors)

    def test_the_addons_arm_does_not_run_scootlock(self):
        self.assertIn(self.SHOTS, cf.READ_EXEMPTIONS)
        self.assertEqual(classify(["addons/looks/evergreen/look.toml"])["scootlock"], "false")


class JobKeyTest(unittest.TestCase):
    def test_a_job_key_with_a_trailing_comment_is_its_own_job(self):
        ci = plant_job(CI_YML, "planted", "cargo nextest run -p scootlaunch", gate="look")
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


# A `cargo test` a shell line runs: at the start of a line or a `run:`,
# after variable assignments or after `;`, `&amp;` or `|`. Not a step name, a
# comment or scripts/ci-cargo-test.
BARE_CARGO_TEST = re.compile(
    r"(?m)^(?:[ \t]*(?:run:)?|[^#\n]*[;&amp;|])[ \t]*(?:\w+=\S*[ \t]+)*cargo test\b")


class StrictGateTest(unittest.TestCase):
    """A job that runs cargo is switched on by the classify outputs alone."""

    def test_an_event_clause_beside_the_outputs_fails(self):
        if_ = ("${{ !cancelled() && (needs.changes.outputs.look != 'false' || "
               "github.event_name == 'push') }}")
        ci = plant_job(CI_YML, "planted", "cargo test -p scoot-look", if_=if_)
        errors = new_errors(ci)
        self.assertTrue(any("bad gate" in e and "planted" in e for e in errors), errors)

    def test_a_bare_cargo_test_job_run_always_fails(self):
        ci = plant_job(CI_YML, "planted", "cargo test -p scootgreet", if_="always()")
        errors = new_errors(ci)
        self.assertTrue(any("bad gate" in e and "planted" in e for e in errors), errors)

    def test_only_the_linux_job_calls_cargo_test_directly(self):
        # Every other job takes the one-process pass through
        # scripts/ci-cargo-test, which skips it on a pull request; a bare
        # `cargo test` runs it there too. `linux`'s call sits in the step
        # OneProcessGateTest holds to the same gate.
        bare = sorted(name for name, text in cf.jobs(CI_YML).items()
                      if BARE_CARGO_TEST.search(text))
        self.assertEqual(bare, ["linux"])
        for name in bare:
            with self.subTest(job=name):
                self.assertIsNotNone(cf.GATED_IF.fullmatch(cf.job_if(cf.jobs(CI_YML)[name]) or ""))

    def test_a_bare_cargo_test_is_found_after_a_variable_or_a_separator(self):
        for line in ("cargo test -p scootgreet", "FOO=1 cargo test -p scootgreet",
                     "cargo build &amp;&amp; cargo test -p scootgreet"):
            with self.subTest(line=line):
                self.assertTrue(BARE_CARGO_TEST.search(f"        run: |\n          {line}\n"))
        for line in ("- name: cargo nextest and cargo test", "# cargo test shares one",
                     "scripts/ci-cargo-test -p scootgreet"):
            with self.subTest(line=line):
                self.assertFalse(BARE_CARGO_TEST.search(f"      {line}\n"))


class FixtureExemptionTest(unittest.TestCase):
    def test_a_stale_exemption_fails(self):
        exemptions = dict(cf.FIXTURE_EXEMPTIONS)
        exemptions[("look", "scootgreet")] = "look never builds the greeter"
        errors = [e for e in cf.check(ROOT, exemptions=exemptions)]
        self.assertTrue(any("stale exemption" in e and "(look, scootgreet)" in e for e in errors), errors)

    def test_each_exemption_hides_a_real_fixture_build(self):
        for pair in cf.FIXTURE_EXEMPTIONS:
            with self.subTest(pair=pair):
                rest = {k: v for k, v in cf.FIXTURE_EXEMPTIONS.items() if k != pair}
                errors = cf.check(ROOT, exemptions=rest)
                self.assertTrue(any(f"job {pair[0]} " in e and f"crates/{pair[1]}/" in e
                                    for e in errors), errors)


# A crate that reads two files outside itself, and a crate built on it.
PLANT = crate(
    "scootplant",
    lib='pub const SWEEP: &str = include_str!("../../../lab/tests/fixtures/ring-tint-sweep.json");\n',
    tests='const SHOTS: &str = include_str!("../../../scripts/promo-shots.sh");\n')
PLANT_USER = crate("scootplant-user", deps=["scootplant"])
PLANT_JOBS = plant_job(
    plant_job(CI_YML, "plant-primary", "cargo nextest run -p scootplant", gate="look"),
    "plant-dependent", "cargo nextest run -p scootplant-user", gate="promo")


class OutsideReadsTest(unittest.TestCase):
    def test_a_crate_reading_a_file_outside_itself_without_a_filter_fails(self):
        errors = new_errors(PLANT_JOBS, {"scootplant": PLANT, "scootplant-user": PLANT_USER})
        # The library's read compiles into every dependent: ring-tint-sweep
        # runs look and lab, not promo, which the dependent's job needs.
        self.assertTrue(any("job plant-dependent" in e and "ring-tint-sweep.json" in e
                            for e in errors), errors)
        # The test's read must reach the job that tests the crate...
        self.assertTrue(any("job plant-primary" in e and "promo-shots.sh" in e for e in errors), errors)
        # ...and not a dependent's job, which never runs those tests.
        self.assertFalse(any("job plant-dependent" in e and "promo-shots.sh" in e for e in errors), errors)
        # The library's read does run the crate's own job (look).
        self.assertFalse(any("job plant-primary" in e and "ring-tint-sweep" in e for e in errors), errors)

    def test_a_crate_whose_reads_are_routed_passes(self):
        plant = crate("scootplant", lib='const L: &str = include_str!("../../../looks/afterglow/look.toml");\n')
        ci = plant_job(CI_YML, "plant-primary", "cargo nextest run -p scootplant", gate="look")
        self.assertEqual(new_errors(ci, {"scootplant": plant}), [])

    def test_each_read_form_is_found(self):
        lib = """
const A: &[u8] = include_bytes!(
    "../../../looks/afterglow/look.toml"
);
#[path = "../../scoot-version/build_label.rs"]
mod label;
const B: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../addons");
fn c() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("lab/tests/fixtures/bound-text.json")
}
fn d(name: &str) -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples").join(name) }
fn root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..") }
const OWN: &str = include_str!("../Cargo.toml");
fn gone() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../looks/afterglow/no-such.toml") }
fn later() { let root = root(); let src = root.join("docs/examples/look-targets"); }
fn fmt(name: &str) -> String { format!("{}/../../looks/{name}/look.toml", env!("CARGO_MANIFEST_DIR")) }
fn list() { for p in ["../../packaging/deb/scoot.desktop", "../../packaging/rpm/scoot.desktop"] {} }
fn noise() { let _ = ("kitty/colors.conf", "/tmp/out", "look", "{}/x"); }
"""
        with tempfile.TemporaryDirectory() as tmp:
            tree = scratch_tree(tmp, crates={"scootplant": crate("scootplant", lib=lib)})
            reads = cf.crate_reads(tree, tree / "crates/scootplant")
        got = sorted({r.as_posix() for _src, r, _t in reads})
        self.assertEqual(got, sorted({
            "looks/afterglow/look.toml",
            "crates/scoot-version/build_label.rs",
            "addons",
            "lab/tests/fixtures/bound-text.json",
            "docs/examples",
            "looks/afterglow",  # the missing file, cut back to what exists
            "docs/examples/look-targets",  # a root joined later
            "looks",  # format!("{}/../../looks/{name}/...")
            "packaging/deb/scoot.desktop",  # a list of paths
            "packaging/rpm/scoot.desktop",
        }))

    def test_reads_built_from_a_repo_root_or_a_format_fail_when_unrouted(self):
        tests = """
fn root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..") }
fn a() { let sweep = root().join("lab/tests/fixtures/ring-tint-sweep.json"); }
fn b() -> String { format!("{}/../../scripts/promo-shots.sh", env!("CARGO_MANIFEST_DIR")) }
"""
        ci = plant_job(CI_YML, "plant-primary", "cargo nextest run -p scootplant", gate="session")
        errors = new_errors(ci, {"scootplant": crate("scootplant", tests=tests)})
        self.assertTrue(any("job plant-primary" in e and "ring-tint-sweep.json" in e for e in errors), errors)
        self.assertTrue(any("job plant-primary" in e and "promo-shots.sh" in e for e in errors), errors)

    def test_a_read_inside_an_inline_test_module_is_a_test_read(self):
        lib = """
const LIB: &str = include_str!("../../../looks/afterglow/look.toml");
#[cfg(test)]
mod tests {
    // a brace in a comment: {
    const BRACE: char = '{';
    fn pin() {
        let s = format!("{}", "}");
        site_export::pin(env!("CARGO_MANIFEST_DIR"), "site/cli-help/scoot-look.txt", &s);
    }
}
fn after() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../addons") }
"""
        with tempfile.TemporaryDirectory() as tmp:
            tree = scratch_tree(tmp, crates={"scootplant": crate("scootplant", lib=lib)})
            reads = {r.as_posix(): t for _src, r, t in cf.crate_reads(tree, tree / "crates/scootplant")}
        self.assertEqual(reads, {"looks/afterglow/look.toml": False,
                                 "site/cli-help/scoot-look.txt": True,
                                 "addons": False})

    def planted_reads(self, lib):
        """{read path: is_test} of a planted crate's src/lib.rs."""
        with tempfile.TemporaryDirectory() as tmp:
            tree = scratch_tree(tmp, crates={"scootplant": crate("scootplant", lib=lib)})
            return {r.as_posix(): t for _src, r, t in cf.crate_reads(tree, tree / "crates/scootplant")}

    # Text that is not code, each with one unmatched brace inside.
    NOT_CODE = {
        "line comment": "// %s\n",
        "block comment": "/* %s */",
        "nested block comment": "/* /* a */ %s */",
        "string": 'let s = "%s";',
        "string after an escaped quote": 'let s = "\\" %s";',
        "raw string": 'let s = r#"a " %s"#;',
    }

    def test_braces_outside_code_do_not_move_the_end_of_a_test_module(self):
        texts = {name: form % "{" for name, form in self.NOT_CODE.items()}
        texts["char"] = "let c = '{';"
        texts["unicode escape"] = r"""let c = ['\u{41}','"','{'];"""
        for name, text in texts.items():
            for brace, text in (("{", text), ("}", text.replace("{", "}"))):
                if name == "unicode escape" and brace == "}":
                    continue
                with self.subTest(form=name, brace=brace):
                    self.assertEqual(self.planted_reads(f"""
#[cfg(test)]
mod tests {{
    fn pin() {{ {text} }}
    const IN: &str = include_str!("../../../looks/afterglow/look.toml");
}}
const AFTER: &str = include_str!("../../../lab/tests/fixtures/bound-text.json");
"""), {"looks/afterglow/look.toml": True, "lab/tests/fixtures/bound-text.json": False})

    def test_a_test_module_named_outside_code_starts_none(self):
        for name, form in self.NOT_CODE.items():
            with self.subTest(form=name):
                text = form % "#[cfg(test)] mod x {"
                # No closing brace after it: one would end a false module.
                self.assertEqual(self.planted_reads(f"""
{text}
const LIB: &str = include_str!("../../../looks/afterglow/look.toml");
"""), {"looks/afterglow/look.toml": False})

    def test_test_files_are_told_from_library_files(self):
        for rel, is_test in (("src/lib.rs", False), ("src/tests.rs", True), ("tests/shots.rs", True),
                             ("src/foo/tests/mod.rs", True), ("src/picker_tests.rs", True),
                             ("benches/draw.rs", True), ("src/testsuite.rs", False)):
            with self.subTest(rel=rel):
                self.assertEqual(cf._is_test_file(Path(rel)), is_test)

    def test_a_read_directory_probes_every_file_under_it(self):
        probes = cf.expand(ROOT, Path("looks"))
        self.assertIn("looks/afterglow/look.toml", probes)
        self.assertTrue(any(p.startswith("looks/afterglow/wallpaper.") for p in probes), probes)
        self.assertEqual(cf.expand(ROOT, Path("looks/afterglow/look.toml")), ["looks/afterglow/look.toml"])

    def test_the_hand_probes_stay(self):
        probes = dict(cf.HAND_PROBES)
        self.assertEqual(probes.get("scripts/promo-shots.sh"), "promo")
        self.assertEqual(probes.get("addons/looks/evergreen/credits.json"), "docs_site")


# The one-process `cargo test` pass (scripts/ci-cargo-test and the `linux`
# job's gated step) and the workflow-level SCOOT_CI_ONE_PROCESS_TESTS that
# switches it. A PR run cannot exercise merge_group, schedule or dispatch,
# so the gate expression is evaluated here for every event ci.yml takes.
EVENTS = ["pull_request", "merge_group", "push", "schedule", "workflow_dispatch"]


def one_process_gate():
    m = re.search(r"(?m)^env:\n  SCOOT_CI_ONE_PROCESS_TESTS: \$\{\{ (.+?) \}\}$", CI_YML)
    assert m, "workflow-level SCOOT_CI_ONE_PROCESS_TESTS not found"
    return m.group(1)


def evaluate_gate(expr, event):
    """Evaluate an `&&`/`||` chain of `github.event_name ==/!= 'x'` atoms."""
    def atom(m):
        equal = m.group(1) == "=="
        return str((event == m.group(2)) == equal)
    py = re.sub(r"github\.event_name\s*(==|!=)\s*'([\w-]+)'", atom, expr)
    py = py.replace("&&", " and ").replace("||", " or ")
    leftover = re.sub(r"\b(True|False|and|or)\b|[()\s]", "", py)
    assert not leftover, f"gate uses more than event_name tests: {leftover!r}"
    return "true" if eval(py) else "false"  # only True/False/and/or remain


def jobs():
    body = CI_YML.split("\njobs:\n", 1)[1]
    parts = re.split(r"(?m)^  ([\w-]+):\n", body)
    return dict(zip(parts[1::2], parts[2::2]))


def runs_one_process_pass(job_body):
    return ("scripts/ci-cargo-test" in job_body
            or "env.SCOOT_CI_ONE_PROCESS_TESTS" in job_body)


_OUTPUT = r"needs\.changes\.outputs\.[\w-]+ != 'false'"
# `${{ !cancelled() && X }}` where X is one output test, or a parenthesised
# `||` of output tests: nothing else may switch a one-process job on.
GATED_IF = re.compile(
    r"\$\{\{ !cancelled\(\) && "
    rf"({_OUTPUT}|\({_OUTPUT}(?: \|\| {_OUTPUT})+\))"
    r" \}\}")


def classify_gates(job_body):
    m = re.search(r"(?m)^    if: (.+)$", job_body)
    return m.group(1) if m else None


class OneProcessGateTest(unittest.TestCase):
    def test_the_merge_queue_runs_the_one_process_pass(self):
        self.assertEqual(evaluate_gate(one_process_gate(), "merge_group"), "true")

    def test_pull_requests_skip_the_one_process_pass(self):
        self.assertEqual(evaluate_gate(one_process_gate(), "pull_request"), "false")

    def test_main_nightly_and_dispatch_run_the_one_process_pass(self):
        for event in ("push", "schedule", "workflow_dispatch"):
            with self.subTest(event=event):
                self.assertEqual(evaluate_gate(one_process_gate(), event), "true")

    def test_ci_yml_takes_exactly_these_events(self):
        on = re.search(r"(?ms)^on:\n(.*?)^\S", CI_YML).group(1)
        self.assertEqual(sorted(re.findall(r"(?m)^  (\w+):", on)), sorted(EVENTS))

    def test_the_linux_step_skips_only_on_an_explicit_false(self):
        steps = re.findall(r"(?m)^\s+if: (.*SCOOT_CI_ONE_PROCESS_TESTS.*)$", CI_YML)
        self.assertEqual(steps, ["env.SCOOT_CI_ONE_PROCESS_TESTS != 'false'"])

    def test_every_one_process_job_is_gated_on_a_changed_package(self):
        gated = {name: body for name, body in jobs().items() if runs_one_process_pass(body)}
        self.assertIn("linux", gated)
        for name, body in gated.items():
            with self.subTest(job=name):
                cond = classify_gates(body)
                self.assertIsNotNone(cond, f"{name} runs on every event")
                # The whole condition, not just one atom in it: a clause
                # OR-ed beside the outputs (an event test, always()) would
                # run the job when nothing it builds changed.
                m = GATED_IF.fullmatch(cond)
                self.assertIsNotNone(m, f"{name} is not gated only by the classify job: {cond}")
                for out in re.findall(r"outputs\.([\w-]+)", m.group(1)):
                    self.assertIn(out.replace("-", "_"), JOBS)

    def test_a_docs_only_merge_group_runs_no_cargo_test(self):
        flags = classify(["CLAUDE.md", "dev/ci.md", "docs/versioning.md",
                          "crates/scootbar/TESTING.md"])
        for name, body in jobs().items():
            if not runs_one_process_pass(body) and "cargo test" not in body:
                continue
            with self.subTest(job=name):
                cond = classify_gates(body) or ""
                outputs = re.findall(r"needs\.changes\.outputs\.([\w-]+) != 'false'", cond)
                self.assertTrue(outputs, f"{name} runs cargo test ungated")
                running = [o for o in outputs if flags.get(o.replace("-", "_")) != "false"]
                self.assertEqual(running, [], f"{name} would run on a docs-only group")


class ScootuiCoveredLegsTest(unittest.TestCase):
    # scootbar-test skips four scootui "alone" runs because another run
    # there covers every test in them on the same compiled code. These are
    # that proof's premises: if one breaks, the skipped run is needed again.
    # alone feature -> (the run that covers it, the features it adds)
    COVERED = {"locked-secret": ("auth-screen", {"surfaces", "keyboard", "wayland", "auth-screen"}),
               "wayland": ("--no-default-features", {"wayland"}),
               "test-support": ("keyboard,test-support", {"keyboard"}),
               "control": ("frost", {"frost"})}
    CRATE = ROOT / "crates" / "scootui"
    # Where an extra feature may appear, each gating a whole item that no
    # test of the skipped run reaches: lib.rs's out-of-line module
    # declarations, blur.rs's one const (blur itself is built only with
    # frost or auth-screen), and the keyboard test file's crate-level cfg
    # (it is empty without both keyboard and test-support).
    LIB_MOD = re.compile(r"(pub )?mod [a-z_]+;")
    ALLOWED = (("src/blur.rs", '#[cfg(feature = "frost")]', "pub const MAX_RADIUS: u32 = 128;"),
               ("tests/keyboard.rs", '#![cfg(all(feature = "keyboard", feature = "test-support"))]', None))
    LOOP = 'cargo nextest run -p scootui --no-default-features --features "$feature" "${run[@]}"'

    def features(self):
        import tomllib
        return tomllib.loads((self.CRATE / "Cargo.toml").read_text())["features"]

    def closure(self, names):
        features, seen, todo = self.features(), set(), list(names)
        while todo:
            name = todo.pop()
            if name in features and name not in seen:
                seen.add(name)
                todo.extend(features[name])
        return seen

    def loop_body(self):
        m = re.search(r"(?ms)^(\s+)for feature in \$SCOOTUI_FEATURES; do\n(.*?)^\1done$", jobs()["scootbar-test"])
        self.assertIsNotNone(m, "no scootui feature loop")
        return m.group(2)

    def test_the_skipped_runs_are_the_covered_ones(self):
        body = self.loop_body()
        m = re.search(r"(?m)^\s+([\w|-]+)\)\n\s+echo \"--- scootui \$feature alone: covered[^\n]*\n\s+continue ;;\n", body)
        self.assertIsNotNone(m, "the scootui loop has no covered-run case")
        self.assertEqual(set(m.group(1).split("|")), set(self.COVERED))
        # That case is the loop's only way past a feature.
        code = "\n".join(l for l in body.splitlines() if not l.strip().startswith("#"))
        self.assertEqual(len(re.findall(r"\b(continue|break|exit|return)\b", code)), 1, body)

    def test_each_covering_run_still_runs(self):
        step = jobs()["scootbar-test"]
        body = self.loop_body()
        # The loop's run is the whole crate under one feature: no filter.
        runs = [l.strip() for l in body.splitlines() if "cargo nextest" in l]
        self.assertEqual(runs, [self.LOOP])
        # The loop takes every feature but default (clippy-features --names).
        self.assertRegex(step, r"(?m)^\s+features=\$\(scripts/clippy-features --names scootui\)$")
        self.assertRegex(step, r'(?m)^\s+echo "SCOOTUI_FEATURES=\$features" >>"\$GITHUB_ENV"$')
        loop_features = set(self.features()) - {"default"}
        for alone, (cover, _) in self.COVERED.items():
            with self.subTest(alone=alone):
                if cover.startswith("--"):
                    line = 'cargo nextest run -p scootui --no-default-features "${run[@]}"'
                elif "," in cover:
                    line = f'cargo nextest run -p scootui --no-default-features --features {cover} "${{run[@]}}"'
                else:
                    self.assertIn(cover, loop_features)
                    self.assertNotIn(cover, self.COVERED)
                    continue
                self.assertTrue(re.search(rf"(?m)^\s+{re.escape(line)}$", step), f"no run: {line}")

    def test_each_covering_run_is_the_skipped_one_plus_the_extras(self):
        for alone, (cover, extras) in self.COVERED.items():
            with self.subTest(alone=alone):
                mine = self.closure([alone])
                theirs = set() if cover.startswith("--") else self.closure(cover.split(","))
                if cover.startswith("--"):
                    self.assertEqual(mine - theirs, extras)
                else:
                    self.assertLessEqual(mine, theirs)
                    self.assertEqual(theirs - mine, extras)

    @staticmethod
    def cfgs(text):
        """Each #[cfg], #![cfg], #[cfg_attr] and cfg!() in text, however it
        is spread over lines: (offset, the attribute or call, its predicate)."""
        for m in re.finditer(r"#!?\[\s*cfg(?:_attr)?\s*\(|\bcfg!\s*\(", text):
            depth, i = 1, m.end()
            while depth and i < len(text):
                depth += {"(": 1, ")": -1}.get(text[i], 0)
                i += 1
            end = text.find("]", i) + 1 if m.group(0).startswith("#") else i
            yield m.start(), text[m.start():end], text[m.end():i - 1]

    def test_the_extra_features_gate_only_whole_items(self):
        # An extra feature only on whole items no test of the skipped run
        # reaches, and no negated feature anywhere in the crate (not(feature),
        # not(any(..)), not(all(..))): then a test the skipped run would run
        # compiles to the same code in the covering run.
        extras = set().union(*(e for _, e in self.COVERED.values()))
        names = "|".join(re.escape(n) for n in sorted(extras))
        bad = []
        for path in sorted(self.CRATE.rglob("*.rs")):
            rel = path.relative_to(self.CRATE).as_posix()
            text = path.read_text()
            for start, whole, pred in self.cfgs(text):
                where = f"{rel}:{text.count(chr(10), 0, start) + 1}: {' '.join(whole.split())}"
                # A lint-only cfg_attr (allow/expect) changes no code.
                lint_only = re.fullmatch(r"#!?\[\s*cfg_attr\s*\(.*,\s*(allow|expect)\s*\([^()]*\)\s*\)\s*\]", whole, re.S)
                flat = re.sub(r"\s+", "", pred)
                if "not(" in flat and "feature" in flat and not lint_only:
                    bad.append(where)
                if not re.search(rf'feature\s*=\s*"({names})"', pred):
                    continue
                at_col0 = start == 0 or text[start - 1] == "\n"
                item = text[start + len(whole):].lstrip("\n").split("\n", 1)[0]
                if at_col0 and rel == "src/lib.rs" and whole.startswith("#[cfg(") and self.LIB_MOD.fullmatch(item):
                    continue
                if at_col0 and any(rel == f and whole == a and i in (None, item) for f, a, i in self.ALLOWED):
                    continue
                bad.append(where)
        self.assertEqual(bad, [])


class CiCargoTestScriptTest(unittest.TestCase):
    """scripts/ci-cargo-test: skip only on an exact `false`, otherwise exec cargo."""

    def run_script(self, value):
        import os
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            stub = Path(tmp, "cargo")
            stub.write_text('#!/bin/sh\necho "stub-cargo $*"\n')
            stub.chmod(0o755)
            env = {"PATH": f"{tmp}:{os.environ['PATH']}"}
            if value is not None:
                env["SCOOT_CI_ONE_PROCESS_TESTS"] = value
            out = subprocess.run([str(ROOT / "scripts/ci-cargo-test"), "-p", "scoot-core"],
                                 capture_output=True, text=True, env=env)
        self.assertEqual(out.returncode, 0, out.stderr)
        return out.stdout

    def test_false_prints_a_skip_line_naming_where_the_pass_runs(self):
        out = self.run_script("false")
        self.assertNotIn("stub-cargo", out)
        self.assertIn("skipped: cargo test -p scoot-core", out)
        self.assertIn("merge queue", out)

    def test_anything_else_runs_cargo_test(self):
        for value in ("true", None, "", "1"):
            with self.subTest(value=value):
                self.assertIn("stub-cargo test -p scoot-core", self.run_script(value))


if __name__ == "__main__":
    unittest.main(argv=[sys.argv[0]])
