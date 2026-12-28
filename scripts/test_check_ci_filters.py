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
import fnmatch
import importlib.machinery
import os
import importlib.util
import re
import shlex
import shutil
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
    "crates/scootui/src/canvas.rs": {"scoot_goldens", "scootbar", "scootlaunch", "scootnotify",
                                     "scootgreet", "scootlock"},
    "crates/scootbg-mem/src/lib.rs": {"scoot", "scootbg", "scootbar", "scootlaunch", "scootnotify",
                                      "scootgreet", "portal"},
    # leaf apps (plus the integration jobs that run on either side).
    # scootbar fans out to scoot_goldens: scoot's integration tests (the
    # look-golden suite) run the real bar beside their headless scoot.
    # scootbg runs the look job too (scoot-look pins its MAX_SIDE), and
    # the sample-image path runs scoot (scootctl samples through it).
    "crates/scootbg/src/main.rs": {"scootbg", "look"},
    "crates/scootbg/src/sample.rs": {"scootbg", "look", "scoot"},
    "crates/scootbg/src/sample/tests.rs": {"scootbg", "look", "scoot"},
    "crates/scootbg/src/cli.rs": {"scootbg", "look", "scoot"},
    "crates/scootbar/src/main.rs": {"scoot_goldens", "scootbar"},
    "crates/scoot-xdg/src/lib.rs": {"scoot_goldens", "scootbar", "scootlaunch", "scootgreet"},
    "crates/scootlaunch/src/main.rs": {"scootlaunch", "nix_flake"},
    "crates/scootnotify/src/main.rs": {"scootnotify", "nix_flake"},
    "crates/scootgreet/src/main.rs": {"scootgreet"},
    "crates/scootgreet/fuzz/fuzz_targets/frame.rs": {"scootgreet"},
    "scripts/check-scootgreet-unsafe": {"scootgreet"},
    "scripts/scootgreet-greetd-test": {"scootgreet"},
    "crates/scootlock/src/main.rs": {"scootlock"},
    "crates/scoot-globalshortcuts-portal/src/main.rs": {"portal", "nix_flake"},
    # the flake check builds no locker or greeter, but reads their manifests
    "crates/scootlock/Cargo.toml": {"scootlock", "nix_flake"},
    "crates/scootgreet/Cargo.toml": {"scootgreet", "nix_flake"},
    # what the design lab's twins read of the crates
    "crates/scootbar/src/config.rs": {"scoot_goldens", "scootbar", "scootnotify", "lab"},
    "crates/scootlaunch/src/looks/paint.rs": {"scootlaunch", "nix_flake", "lab"},
    "crates/scootnotify/src/look.rs": {"scootnotify", "nix_flake", "lab"},
    "crates/scootgreet/src/screen/flow.rs": {"scootgreet", "lab"},
    "lab/tests/fixtures/wallpaper-aspects.json": {"scootbg", "look", "lab"},
    "lab/tests/fixtures/wallpaper-variants.json": {"scootbg", "look", "lab"},
    "lab/tests/fixtures/minimap-plan.json": {"scootbar", "lab"},
    "lab/tests/fixtures/tether-plan.json": {"scootnotify", "lab"},
    "crates/scootbar/Cargo.toml": {"scoot_goldens", "scootbar"},
    "crates/scootui/Cargo.toml": {"scoot_goldens", "scootbar", "scootlaunch", "scootnotify",
                                  "scootgreet"},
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
    "packaging/arch/PKGBUILD": {"blood_ship"},
    "packaging/deb/control": {"blood_ship"},
    "packaging/rpm/scoot.spec": {"blood_ship"},
    "packaging/release-programs": set(),
    "scripts/blood-sbom": set(),
    # read at flake evaluation by the shipped-looks agreement check
    "docs/examples/afterglow/scoot.toml": {"scoot", "lab"},
    "docs/examples/afterglow/bar.toml": {"scoot", "lab"},
    "docs/examples/afterglow/foot.ini": {"scoot", "lab"},
    "docs/examples/afterglow/launch.toml": {"lab", "docs_site", "nix_flake"},
    "docs/examples/afterglow/notify.toml": {"lab", "docs_site", "nix_flake"},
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
    "resources/default-bar.toml": {"scoot_goldens", "scootbar", "lab", "docs_site"},
    "looks/afterglow/look.toml": {"scoot", "look", "scootbg", "lab", "docs_site", "blood"},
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
    "looks/afterglow/wallpaper.webp": {"scoot", "look", "scootbg", "scootnotify", "lab", "docs_site", "blood"},
    "looks/afterglow/wallpaper.scene.json": {"scoot", "look", "scootbg", "scootnotify", "lab", "docs_site"},
    "flake.lock": {"lab", "lab_gl"},
    # generated leaves pinned by lab/scripts/look-leaves.py --check
    "docs/examples/afterglow/helix/config.toml": {"lab", "nix_flake"},
    "docs/examples/afterglow/btop/btop.conf": {"lab", "nix_flake"},
    "docs/examples/afterglow/starship.toml": {"lab", "nix_flake"},
    "vm/compositor-deps.nix": {"scoot", "scootbg", "scootbar", "scootlaunch",
                               "scootnotify", "scootgreet", "portal", "look", "lab"},
    "resources/scoot-session": {"session", "nix_flake"},
    "resources/systemd/user/scoot.service": {"session", "nix_flake"},
    "scripts/scoot-session-test.sh": {"session"},
    "scripts/promo-nixos.sh": {"promo", "nix_flake"},
    "nix/test-look-packs/empty/README.md": {"nix_flake"},
    # the feature matrix: the jobs that call it
    "scripts/clippy-features": {"scoot", "scootbar", "scootbg", "scootlaunch"},
    "scripts/test_clippy_features.py": set(),
    # CI's own checks: the always-run ci-filters, repo-rules and pr-title jobs
    "scripts/test_check_ci_filters.py": set(),
    "scripts/check-ci-filters.py": set(),
    "scripts/ci-lock-packages": set(),
    # what only the flake check reads
    "nix/tests.nix": {"nix_flake"},
    "nix/scootbar-tests.nix": {"nix_flake"},
    "nix/modules/home.nix": {"nix_flake"},
    "nix/modules/lock-images.sh": {"nix_flake"},
    "nix/test-looks/greeter-oak/look.toml": {"nix_flake"},
    "scripts/rust_source.py": set(),
    "scripts/test_rust_source.py": set(),
    "scripts/check-repo-rules": set(),
    "scripts/test_check_repo_rules.py": set(),
    "scripts/check-pr-title": set(),
    "scripts/test_check_pr_title.py": set(),
    ".claude/settings.json": set(),
    ".claude/agents/scoot-reviewer.md": set(),
    # the greeter's VMs: every crate the greeter binary is built from, its
    # scripts, the looks it renders, and its Nix (the catch-all)
    "resources/scootgreet/scootgreet-fallback": {"scootgreet", "greeter_vm"},
    "crates/scootgreet/src/screen.rs": {"scootgreet", "greeter_vm"},
    "crates/scootui/src/auth_screen.rs": {"scootgreet", "greeter_vm"},
    "crates/scoot-xdg/src/lib.rs": {"scootgreet", "greeter_vm"},
    "crates/scoot-rt/src/lib.rs": {"scootgreet", "greeter_vm"},
    "crates/scoot-dbus/src/lib.rs": {"scootgreet", "greeter_vm"},
    "crates/scootbg-mem/src/lib.rs": {"scootgreet", "greeter_vm"},
    "crates/scoot-look/src/render.rs": {"scootgreet", "greeter_vm"},
    "looks/linen/look.toml": {"greeter_vm"},
    "nix/scootgreet-vm-test.nix": {"greeter_vm", "nix_flake"},
    "nix/modules/scootgreet-nixos.nix": {"greeter_vm"},
    "flake.nix": {"greeter_vm"},
}


# Jobs a path must NOT run (a narrowing, proven safe in the PR that added it).
_ALL_BUT_BLOOD = {"scoot", "scoot_goldens", "scootbg", "scootbar", "scootlaunch", "scootnotify",
                  "scootgreet", "greeter_vm", "scootlock", "portal", "look",
                  "docs_site", "session", "lab", "lab_gl", "promo", "nix_flake", "unsafe_gate_tests"}
NOT_RUN = {
    # the programs in Blood: no crate, page or VM of the Rust ones reads them,
    # and no Rust change reaches them
    "blood/scoot/main.blood": _ALL_BUT_BLOOD | {"blood_ship"},
    "blood/package.lock": (_ALL_BUT_BLOOD | {"blood_ship"}) - {"lab"},
    "scripts/update-blood": _ALL_BUT_BLOOD | {"blood_ship"},
    "blood/order/scoot.txt": _ALL_BUT_BLOOD,
    "blood/licenses/LICENSE": _ALL_BUT_BLOOD,
    "nix/blood-apps.nix": _ALL_BUT_BLOOD - {"nix_flake", "lab"},
    "nix/blood.nix": _ALL_BUT_BLOOD - {"nix_flake", "lab"},
    "nix/blood-vm-test.nix": (_ALL_BUT_BLOOD - {"nix_flake"}) | {"blood"},
    "blood/ARCHITECTURE.md": _ALL_BUT_BLOOD | {"blood", "blood_ship"},
    ".github/workflows/blood-nightly.yml": _ALL_BUT_BLOOD | {"blood", "blood_ship"},
    "crates/scoot/src/main.rs": {"blood", "blood_ship"},
    "crates/scootbar/src/lib.rs": {"blood", "blood_ship"},
    # the greeter's VM test: only the scootgreet-vm attribute calls it
    # (GreeterVmTest), and nix-check formats it; no cargo job, VM or page
    # reads it
    "nix/scootgreet-vm-test.nix": {"scoot", "scoot_goldens", "scootbg", "scootbar", "scootlaunch",
                                   "scootnotify", "scootgreet", "scootlock", "portal", "look", "docs_site", "session", "lab", "lab_gl",
                                   "promo", "unsafe_gate_tests"},
    # the greeter's VMs run stand-ins for the compositor and its programs,
    # so no compositor or bar path boots them
    "crates/scoot/src/compositor/mod.rs": {"greeter_vm", "nix_flake"},
    "crates/scootctl/src/main.rs": {"greeter_vm", "nix_flake"},
    "crates/scoot-core/src/lib.rs": {"greeter_vm"},
    "crates/scoot-ipc/src/socket.rs": {"greeter_vm"},
    "vm/compositor-deps.nix": {"greeter_vm"},
    "crates/scootbar/src/main.rs": {"greeter_vm"},
    "crates/scootlaunch/src/main.rs": {"greeter_vm"},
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
                                      "scootnotify", "portal", "look", "session"},
    "lab/src/state.ts": {"scoot", "scootbg", "scootbar", "scootlaunch",
                         "scootnotify", "scootgreet", "portal", "look", "session", "lab_gl"},
    "lab/src/wallpaper/gl/terrain.ts": {"scoot", "scootbg", "scootbar",
                                        "scootlaunch", "scootnotify", "scootgreet", "portal", "look", "session"},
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
                                 "scootnotify", "scootgreet", "portal", "look", "docs_site", "session", "lab_gl"},
    "lab/scripts/foo.mjs": {"scoot", "scootbg", "scootbar", "scootlaunch",
                            "scootnotify", "scootgreet", "portal", "look", "docs_site", "session", "lab_gl"},
    "lab/scripts/check-bundle.mjs": {"scoot", "scootbg", "scootbar", "scootlaunch",
                                     "scootnotify", "scootgreet", "portal", "look", "session", "lab_gl"},
    "resources/default-bar.toml": {"scootbg", "scootlaunch", "scootgreet",
                                         "portal", "look",
                                         "session"},
    "docs/examples/afterglow/notify.toml": {"scoot", "scootbg", "scootbar",
                                         "scootlaunch", "scootnotify", "scootgreet", "portal", "look", "session"},
    # the feature matrix runs in the linux, scootbar, scootbg and scootlaunch
    # jobs; its tests in repo-rules, which runs on every change
    "scripts/clippy-features": {"scootnotify", "scootgreet", "scootlock",
                                "portal", "look", "lab", "session"},
    "scripts/test_clippy_features.py": {"scoot", "scootbg", "scootbar", "scootlaunch",
                                        "scootnotify", "scootgreet", "portal", "look", "lab", "session"},
    # the bar and what only the bar builds on run scoot-goldens, not the
    # compositor jobs: nothing those test reaches the bar (FIXTURE_EXEMPTIONS
    # and COVERED_BY in scripts/check-ci-filters.py)
    "crates/scootbar/src/main.rs": {"scoot", "scootbg"},
    "crates/scootbar/Cargo.toml": {"scoot", "scootbg"},
    "crates/scootui/src/canvas.rs": {"scoot"},
    "crates/scootui/Cargo.toml": {"scoot"},
    "crates/scoot-xdg/src/lib.rs": {"scoot"},
    # and the compositor runs its own jobs, which run the goldens too
    "crates/scoot/src/compositor/mod.rs": {"scoot_goldens"},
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

    def test_scootlock_builds_scoot_dbus_for_itself_not_for_scootctls_tests(self):
        _dirs, normal, dev = cf.workspace(ROOT)
        self.assertIn("scoot-dbus", dev["scootctl"])
        # scootlock's own screen-reader bridge.
        self.assertIn("scoot-dbus", normal["scootlock"])
        text = cf.jobs(CI_YML)["scootlock"]
        packages = set(normal)
        tested = cf.job_packages(text, packages, tested_only=True)
        self.assertNotIn("scoot", tested)
        crates = cf.closure(cf.job_packages(text, packages), normal, tested, dev)
        self.assertIn("scootctl", crates)
        self.assertIn("scoot-dbus", crates)
        # Without scootlock's own edge, the built (not tested) scootctl
        # brings no dev-dependency.
        own = {name: deps - {"scoot-dbus"} if name == "scootlock" else deps
               for name, deps in normal.items()}
        crates = cf.closure(cf.job_packages(text, packages), own, tested, dev)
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


# A `cargo test` the workflow runs, wherever it sits on a shell line
# (`- run:`, `if`, `time`, `env`, `nix develop -c`, `$(...)`, a toolchain
# such as `+nightly`, any spacing). Comment lines and step names are dropped
# first, so they may say `cargo test`; scripts/ci-cargo-test never matches.
CARGO_TEST = re.compile(r"\bcargo\s+(?:\+\S+\s+)?test\b")
NOT_CODE = re.compile(r"^\s*(?:#|(?:-\s+)?name:)")


def calls_cargo_test(text):
    return any(CARGO_TEST.search(line) for line in text.splitlines()
               if not NOT_CODE.match(line))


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

    def test_no_job_calls_cargo_test_directly(self):
        # Every job takes the one-process pass through scripts/ci-cargo-test,
        # which skips it on a pull request and runs as many tests at once as
        # nextest does; a bare `cargo test` runs it there too, at one test
        # per CPU.
        bare = sorted(name for name, text in cf.jobs(CI_YML).items()
                      if calls_cargo_test(text))
        self.assertEqual(bare, [])

    def test_a_bare_cargo_test_is_found_however_the_line_runs_it(self):
        for line in ("cargo test -p scootgreet", "FOO=1 cargo test -p scootgreet",
                     "cargo build && cargo test -p scootgreet", "- run: cargo test -p scootgreet",
                     "if cargo test -p scootgreet; then", "time cargo test -p scootgreet",
                     "env FOO=1 cargo test -p scootgreet",
                     "nix develop -c cargo test -p scootgreet",
                     'out=$(cargo test -p scootgreet 2>&1)', "cargo +nightly test -p scootgreet",
                     "cargo  test -p scootgreet", "cargo\ttest -p scootgreet"):
            with self.subTest(line=line):
                self.assertTrue(calls_cargo_test(f"        run: |\n          {line}\n"))
        for line in ("- name: cargo nextest and cargo test", "  name: cargo test (one process)",
                     "# cargo test shares one", "scripts/ci-cargo-test -p scootgreet",
                     "cargo nextest run -p scootgreet", "cargo tests-are-elsewhere"):
            with self.subTest(line=line):
                self.assertFalse(calls_cargo_test(f"      {line}\n"))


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


class UncoveredExemptionTest(unittest.TestCase):
    def test_an_exemption_needs_its_cover(self):
        errors = cf.check(ROOT, covered_by={})
        self.assertTrue(any("uncovered exemption" in e and "('linux', 'scootbar')" in e
                            for e in errors), errors)

    def test_an_uncovered_pair_must_be_an_exemption(self):
        errors = cf.check(ROOT, uncovered=cf.UNCOVERED_EXEMPTIONS | {("look", "scootbar")})
        self.assertTrue(any("stale exemption" in e and "('look', 'scootbar')" in e for e in errors), errors)


class WorkspaceLintTest(unittest.TestCase):
    """A crate change that skips linux runs workspace-lint, whose fmt and
    clippy lines are linux's: cargo unifies features across the workspace,
    so no per-crate lint stands in for linux's."""

    def errors(self, ci_yml):
        return cf._workspace_lint_errors(cf.jobs(ci_yml), cf.classify_outputs(ci_yml), ci_yml)

    def plant(self, job, old, new):
        body = jobs()[job]
        self.assertIn(old, body)
        return CI_YML.replace(body, body.replace(old, new))

    def test_the_repo_passes(self):
        self.assertEqual(self.errors(CI_YML), [])

    def test_workspace_lint_must_run_linux_s_lines_in_linux_s_shell(self):
        shell = "        shell: nix develop --command bash -euo pipefail {0}\n"
        for what, (old, new) in {
            "clippy without tests": ("cargo clippy --workspace --all-targets -- -D warnings",
                                     "cargo clippy --workspace -- -D warnings"),
            "fmt gone": ("        run: cargo fmt --all --check\n", "        run: true\n"),
            "another shell": (shell + "        run: cargo fmt", "        run: cargo fmt"),
            "a step env": (shell + "        run: cargo fmt",
                           shell + "        env:\n          RUSTFMT: /bin/true\n        run: cargo fmt"),
            "a step if": (shell + "        run: cargo clippy",
                          shell + "        if: ${{ false }}\n        run: cargo clippy"),
            "continue-on-error": (shell + "        run: cargo clippy",
                                  shell + "        continue-on-error: true\n        run: cargo clippy"),
            "a line before it": ("        run: cargo clippy --workspace",
                                 "        run: |\n          export RUSTFLAGS=--cap-lints=allow\n"
                                 "          cargo clippy --workspace"),
        }.items():
            with self.subTest(what):
                errors = self.errors(self.plant("workspace-lint", old, new))
                self.assertTrue(errors and all("workspace-lint lacks linux's" in e for e in errors), errors)

    def test_linux_s_own_settings_must_be_copied_too(self):
        # A line linux runs first, and a step env, bind workspace-lint too.
        old = "        run: |\n          cargo clippy --workspace"
        errors = self.errors(self.plant("linux", old, "        run: |\n          export X=1\n"
                                        "          cargo clippy --workspace"))
        self.assertTrue(errors and all("lacks linux's 'cargo clippy" in e for e in errors), errors)
        old = "        run: cargo fmt --all --check\n"
        errors = self.errors(self.plant("linux", old, "        env:\n          A: b\n" + old))
        self.assertTrue(errors and all("lacks linux's 'cargo fmt" in e for e in errors), errors)

    def test_a_continued_line_is_read_whole(self):
        old = "          cargo clippy --workspace --all-targets -- -D warnings\n"
        split = "          cargo clippy --workspace \\\n            --all-targets -- -D warnings"
        self.assertEqual(self.errors(self.plant("linux", old, split + "\n")), [])
        errors = self.errors(self.plant("linux", old, split + " --cap-lints=warn\n"))
        self.assertTrue(errors and all("lacks linux's 'cargo clippy" in e for e in errors), errors)

    def test_the_job_settings_must_match(self):
        env = "    env:\n      CARGO_TERM_COLOR: always\n"
        errors = self.errors(self.plant("workspace-lint", env, env + "      RUSTFLAGS: --cap-lints=allow\n"))
        self.assertEqual(len(errors), 1, errors)
        self.assertIn("job-level env", errors[0])

    def test_its_gate_and_linux_s_are_pinned(self):
        lint_if = "needs.changes.outputs.workspace-lint != 'false'"
        self.assertTrue(self.errors(self.plant("workspace-lint", lint_if, "needs.changes.outputs.scoot != 'false'")))
        self.assertTrue(any("linux is gated on" in e for e in self.errors(self.plant(
            "linux", "needs.changes.outputs.scoot != 'false'", "needs.changes.outputs.scootbar != 'false'"))))

    def test_the_classify_rule_is_pinned(self):
        rule = "          if [ \"$scoot\" != true ] && grep -q '^crates/' <<<\"${changed:-}\"; then\n"
        self.assertIn(rule, CI_YML)
        planted = CI_YML.replace(rule, rule.replace("'^crates/'", "'^crates/scoot'"))
        self.assertTrue(any("lacks the rule" in e for e in self.errors(planted)))

    def test_a_lint_input_outside_crates_must_run_linux(self):
        arm = "                # The screen locker (crates/scootlock)"
        self.assertIn(arm, CI_YML)
        planted = CI_YML.replace(arm, "                rustfmt.toml) scootbar=true ;;\n" + arm, 1)
        errors = self.errors(planted)
        self.assertEqual(errors, ["workspace lint: rustfmt.toml changes what linux's lints check, "
                                  "outside crates/, so it must run linux (scoot)"])

    def test_the_rule_starts_it_only_for_a_crate_change_that_skips_linux(self):
        rule = "\n".join(cf.WORKSPACE_LINT_RULE)
        for scoot, changed, want in (
            ("false", "crates/scootlaunch/src/main.rs", "true"),
            ("false", "docs/nix.md\ncrates/scoot-xdg/Cargo.toml", "true"),
            ("true", "crates/scootlaunch/src/main.rs", "false"),
            ("false", "docs/nix.md\nsite/x.md", "false"),
            ("false", None, "false"),
        ):
            with self.subTest(scoot=scoot, changed=changed):
                setup = f"scoot={scoot}\n" + (f"changed={shlex.quote(changed)}\n" if changed is not None else "")
                out = subprocess.run(["bash", "-c", setup + rule + "\necho \"$workspace_lint\""],
                                     capture_output=True, text=True, check=True).stdout.strip()
                self.assertEqual(out, want)



class NixCheckBuildsTest(unittest.TestCase):
    """nix-check runs for every file `nix flake check` builds or reads: the
    crates of the packages flake.nix's checks name, every manifest in the
    packages' source, and what the Nix files name by path. One scratch tree
    holds every plant, each failing on its own message."""

    def test_the_checks_name_the_packages_the_check_derivations_build(self):
        # Recorded from the derivations themselves: for each
        # checks.x86_64-linux.<name>, `nix-store -qR <drvPath>` holds the
        # drvPaths of these packages and of no other crate (mocu-cursor-theme,
        # the one other package it holds, is no crate: its source is
        # crates/scoot's, whose arms run nix-check).
        self.assertEqual(cf.flake_check_packages((ROOT / "flake.nix").read_text()),
                         {"scootbar", "scoot-look", "scootlaunch", "scootnotify",
                          "scoot-globalshortcuts-portal"})

    def test_each_file_it_builds_or_reads_needs_it(self):
        body = jobs()["changes"]
        planted = body
        for crate, var in (("scootlaunch", "scootlaunch"), ("scootnotify", "scootnotify"),
                           ("scoot-globalshortcuts-portal", "portal")):
            arm = f"                crates/{crate}/*)\n                  {var}=true\n                  nix_flake=true ;;\n"
            self.assertIn(arm, planted)
            planted = planted.replace(arm, arm.replace("\n                  nix_flake=true", ""))
        # The locker's manifest arm goes (its crate arm then catches it);
        # the units' arm loses nix_flake (without the arm they would reach
        # the catch-all, which runs everything).
        for arm, new in (("                crates/scootlock/Cargo.toml)\n                  scootlock=true\n                  nix_flake=true ;;\n", ""),
                         ("                resources/scoot-session | resources/systemd/*)\n                  greeter_vm=true\n                  session=true\n                  nix_flake=true\n                  blood_ship=true ;;\n",
                          "                resources/scoot-session | resources/systemd/*)\n                  greeter_vm=true\n                  session=true ;;\n")):
            self.assertIn(arm, planted)
            planted = planted.replace(arm, new)
        errors = [e for e in new_errors(ci_yml=CI_YML.replace(body, planted)) if "job nix-check" in e]
        for crate in ("scootlaunch", "scootnotify", "scoot-globalshortcuts-portal"):
            with self.subTest(crate):
                self.assertTrue(any(f"crates/{crate}/src/main.rs must run job nix-check" in e for e in errors), errors)
        # The locker's manifest, and none of its code: no check builds it.
        self.assertEqual([e for e in errors if "crates/scootlock/" in e],
                         [e for e in errors if "crates/scootlock/Cargo.toml must run job nix-check" in e])
        self.assertTrue(any("crates/scootlock/Cargo.toml" in e for e in errors), errors)
        # A unit file the NixOS module reads.
        self.assertTrue(any("resources/systemd/user/scoot.service must run job nix-check" in e
                            and "nix/modules/nixos.nix reads" in e for e in errors), errors)

    def test_a_package_a_check_names_counts_and_must_be_a_crate(self):
        flake = (ROOT / "flake.nix").read_text()
        lines = "".join(f"          {n} = self.packages.${{pkgs.stdenv.hostPlatform.system}}.{p};\n"
                        for n, p in (("planted", "scootlock"), ("mocu", "mocu-cursor-theme")))
        planted = flake.replace("          portal-modules = ", lines + "          portal-modules = ", 1)
        self.assertNotEqual(planted, flake)
        errors = new_errors(files={"flake.nix": planted})
        self.assertTrue(any("crates/scootlock/src/main.rs must run job nix-check" in e for e in errors), errors)
        self.assertTrue(any(e.startswith("unknown flake package") and "mocu-cursor-theme" in e for e in errors), errors)


class LabReadsTest(unittest.TestCase):
    """The lab job runs for every file outside lab/ that a lab source, test
    or script names by a relative path."""

    def test_each_relative_read_needs_the_lab(self):
        body = jobs()["changes"]
        old = "blood/scootui/draw/*.blood | blood/scootbar/*.blood |"
        self.assertIn(old, body)
        ci = CI_YML.replace(body, body.replace(old, "blood/scootui/draw/*.blood |"))
        errors = new_errors(ci_yml=ci, files={
            # a literal path
            "lab/tests/planted-url.test.ts": 'new URL("../../blood/scootlock/main.blood", import.meta.url)\n',
            # a helper's path, filled from the file's strings
            "lab/tests/planted-helper.test.ts": 'const text = (rel) => read(`../../blood/${rel}`)\ntext("scootlock/README.md")\n',
            # a path native.ts reads
            "lab/tests/planted-native.test.ts": 'drawn("scootlock/cli.blood", "= #")\n',
            # a computed path this cannot fill
            "lab/tests/planted-blind.test.ts": 'const text = (rel) => read(`../../blood/none/${rel}`)\ntext(name)\n',
            # a key into a map a glob filled: no read
            "lab/tests/planted-key.test.ts": 'const rs = files[`../../blood/scootctl/${rel}`]\n',
        })
        self.assertTrue(any("blood/scootbar/config_parse.blood must run job lab" in e
                            and "lab/tests/bar-generator.test.ts reads" in e for e in errors), errors)
        self.assertTrue(any("blood/scootlock/main.blood must run job lab" in e
                            and "planted-url.test.ts reads" in e for e in errors), errors)
        self.assertTrue(any("blood/scootlock/README.md must run job lab" in e
                            and "planted-helper.test.ts reads" in e for e in errors), errors)
        self.assertTrue(any("blood/scootlock/cli.blood must run job lab" in e
                            and "planted-native.test.ts reads" in e for e in errors), errors)
        self.assertTrue(any(e.startswith("unread lab path: lab/tests/planted-blind.test.ts") for e in errors), errors)
        self.assertFalse([e for e in errors if "planted-key" in e], errors)

    def test_a_glob_stays_inside_one_segment(self):
        looks = cf._glob(ROOT, "looks/*/look.toml")
        self.assertTrue(looks)
        self.assertTrue(all(p.count("/") == 2 and p.endswith("/look.toml") for p in looks), looks)
        self.assertEqual(cf._glob(ROOT, "crates/*"), [])


class ScriptsReadByNoJobTest(unittest.TestCase):
    """The paths the classify step runs nothing for are read by no code a
    job builds or tests: a mention under lab/, site/, crates/, nix/ or vm/ must
    be a comment, or a reader listed here whose job the path runs."""
    READERS = {}
    COMMENT = re.compile(r"^\s*(#|//|/\*|\*|<!--)")

    def test_nothing_reads_them_but_the_listed_readers(self):
        arm = re.search(r"(?m)^\s+(scripts/check-ci-filters\.py \|[^)]*)\) ;;$", jobs()["changes"]).group(1)
        paths = [p.strip() for p in arm.split("|")] + [".claude/"]
        for path in paths:
            name = path.rstrip("/").rsplit("/", 1)[-1]
            hits = {}
            for top in ("lab", "site", "crates", "nix", "vm"):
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
                for job in readers.values():
                    self.assertEqual(classify([path])[job], "true")
def _load_lock_packages():
    loader = importlib.machinery.SourceFileLoader(
        "ci_lock_packages", str(Path(__file__).resolve().parent / "ci-lock-packages"))
    spec = importlib.util.spec_from_loader("ci_lock_packages", loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


lp = _load_lock_packages()
REAL_LOCK = (ROOT / "Cargo.lock").read_text()
CRATES = lp.members(ROOT)


def lock(*packages, version=4):
    """A Cargo.lock from (name, version, source or None, [dependency strings])."""
    out = [f"version = {version}", ""]
    for name, ver, source, deps in packages:
        out += ["[[package]]", f'name = "{name}"', f'version = "{ver}"']
        if source:
            out += [f'source = "{source}"', 'checksum = "00"']
        if deps:
            out += ["dependencies = ["] + [f' "{d}",' for d in deps] + ["]"]
        out.append("")
    return "\n".join(out)


REG = "registry+https://github.com/rust-lang/crates.io-index"
# app -> lib -> leaf; other -> other-leaf; tool has a dev-dependency on app
BASE_LOCK = [
    ("app", "0.1.0", None, ["lib"]),
    ("lib", "0.1.0", None, ["leaf"]),
    ("other", "0.1.0", None, ["other-leaf"]),
    ("tool", "0.1.0", None, ["app"]),
    ("leaf", "1.0.0", REG, []),
    ("other-leaf", "2.0.0", REG, []),
]
MEMBERS = {n: f"crates/{n}/Cargo.toml" for n in ("app", "lib", "other", "tool")}


def changed(old, new):
    return lp.affected(lock(*old), lock(*new), MEMBERS)


def replace(packages, name, **kw):
    out = []
    for p in packages:
        if p[0] == name:
            fields = dict(zip(("name", "version", "source", "deps"), p), **kw)
            p = (fields["name"], fields["version"], fields["source"], fields["deps"])
        out.append(p)
    return out


class LockPackagesTest(unittest.TestCase):
    """scripts/ci-lock-packages: which crates a Cargo.lock change reaches."""

    def test_a_bumped_dependency_reaches_its_crates_and_their_dependents(self):
        new = replace(BASE_LOCK, "leaf", version="1.0.1")
        new = replace(new, "lib", deps=["leaf"])
        self.assertEqual(changed(BASE_LOCK, new),
                         sorted(MEMBERS[n] for n in ("app", "lib", "tool")))

    def test_a_bump_reaches_every_crate_that_builds_its_dependencies(self):
        # A new version can ask other features of what it depends on, and
        # cargo unifies features across the crates that build them: app,
        # lib and tool build leaf, which only other's new package uses.
        base = replace(BASE_LOCK, "other", deps=["other-leaf", "mid"]) + [("mid", "1.0.0", REG, ["leaf"])]
        bumped = [p for p in base if p[0] != "mid"] + [("mid", "1.0.1", REG, ["leaf"])]
        self.assertEqual(changed(base, bumped), sorted(MEMBERS.values()))
        # Nothing but other builds other-leaf.
        alone = [p for p in base if p[0] != "other-leaf"] + [("other-leaf", "2.0.1", REG, [])]
        self.assertEqual(changed(base, alone), [MEMBERS["other"]])

    def test_a_dependency_only_one_side_locks_counts_too(self):
        # The new version takes leaf; the old did not.
        base = replace(BASE_LOCK, "other", deps=["other-leaf", "mid"]) + [("mid", "1.0.0", REG, [])]
        bumped = [p for p in base if p[0] != "mid"] + [("mid", "1.0.1", REG, ["leaf"])]
        self.assertEqual(changed(base, bumped), sorted(MEMBERS.values()))

    def test_a_package_only_one_crate_reaches_runs_only_that_crate(self):
        new = replace(BASE_LOCK, "other-leaf", version="2.0.1")
        self.assertEqual(changed(BASE_LOCK, new), [MEMBERS["other"]])

    def test_a_dropped_or_added_dependency_counts_on_either_side(self):
        dropped = replace(BASE_LOCK, "other", deps=[])
        dropped = [p for p in dropped if p[0] != "other-leaf"]
        self.assertEqual(changed(BASE_LOCK, dropped), [MEMBERS["other"]])
        self.assertEqual(changed(dropped, BASE_LOCK), [MEMBERS["other"]])

    def test_a_second_version_is_told_apart_by_its_version(self):
        two = BASE_LOCK + [("leaf", "2.0.0", REG, [])]
        two = replace(two, "lib", deps=["leaf 1.0.0"])
        two = replace(two, "other", deps=["other-leaf", "leaf 2.0.0"])
        bumped = [p for p in two if p[:2] != ("leaf", "2.0.0")] + [("leaf", "2.0.1", REG, [])]
        bumped = replace(bumped, "other", deps=["other-leaf", "leaf 2.0.1"])
        self.assertEqual(changed(two, bumped), [MEMBERS["other"]])

    def test_what_it_cannot_tell_runs_everything(self):
        cases = {
            "lock version": (lock(*BASE_LOCK), lock(*BASE_LOCK, version=3)),
            "lock version beside a bump": (lock(*BASE_LOCK),
                                           lock(*replace(BASE_LOCK, "other-leaf", version="2.0.1"), version=3)),
            "a patch table beside a bump": (lock(*BASE_LOCK), lock(*replace(BASE_LOCK, "other-leaf", version="2.0.1"))
                                            + '\n[patch.unused]\nname = "x"\n'),
            "parse": (lock(*BASE_LOCK), lock(*BASE_LOCK) + "\n[[package\n"),
            "no entry changed": (lock(*BASE_LOCK), lock(*BASE_LOCK) + "\n"),
            "reached by no crate": (lock(*BASE_LOCK), lock(*BASE_LOCK, ("stray", "1.0.0", REG, []))),
            "unknown dependency": (lock(*BASE_LOCK), lock(*replace(BASE_LOCK, "app", deps=["lib", "gone"]))),
            "ambiguous dependency": (lock(*BASE_LOCK), lock(*replace(BASE_LOCK + [("leaf", "1.1.0", REG, [])], "app", deps=["lib", "leaf"]))),
            "sourceless non-member": (lock(*BASE_LOCK), lock(*replace(BASE_LOCK, "leaf", source=None))),
            "a patch table": (lock(*BASE_LOCK), lock(*BASE_LOCK) + '\n[patch.unused]\nname = "x"\n'),
        }
        for what, (old, new) in cases.items():
            with self.subTest(what):
                with self.assertRaises(lp.Unsure):
                    lp.affected(old, new, MEMBERS)

    def test_its_crates_are_the_workspace_s(self):
        dir_to_pkg = cf.workspace(ROOT)[0]
        self.assertEqual(CRATES, {pkg: f"crates/{d}/Cargo.toml" for d, pkg in dir_to_pkg.items()})

    def test_on_the_real_lock_every_change_reaches_each_crate_built_on_it(self):
        # Independent of the script's own closure: each package changed alone
        # must reach every crate that locks it directly, and every crate that
        # depends on one of those (cargo metadata's workspace graph, dev
        # dependencies included).
        _, entries = lp.parse(REAL_LOCK)
        _, normal, dev = cf.workspace(ROOT)
        users = {}
        for pkg in CRATES:
            for dep in normal.get(pkg, set()) | dev.get(pkg, set()):
                users.setdefault(dep, set()).add(pkg)
        graph = lp.edges(entries)
        for key in entries:
            direct = {k[0] for k in entries if k[2] is None and k[0] in CRATES and key in graph[k]}
            if key[2] is None:
                direct.add(key[0])
            expect, todo = set(direct), list(direct)
            while todo:
                for user in users.get(todo.pop(), ()):
                    if user not in expect:
                        expect.add(user)
                        todo.append(user)
            # This entry alone changes: it gains a field.
            new = REAL_LOCK.replace(
                f'name = "{key[0]}"\nversion = "{key[1]}"\n',
                f'name = "{key[0]}"\nversion = "{key[1]}"\nchanged = "x"\n', 1)
            with self.subTest(package=key[:2]):
                hit = lp.affected(REAL_LOCK, new, CRATES)
                got = {name for name, m in CRATES.items() if m in hit}
                self.assertLessEqual(expect, got)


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
        body = jobs()["ci-filters"]
        for script in ("test_check_ci_filters.py", "check-ci-filters.py"):
            self.assertRegex(body, rf"(?m)^          python3 scripts/{re.escape(script)}$")
            self.assertNotRegex(jobs()["changes"], rf"python3 scripts/{re.escape(script)}")
        self.assertIsNone(cf.job_if(body))
        self.assertNotIn("continue-on-error", body)
        self.assertIn("      - ci-filters\n", jobs()["ci-ok"])
        self.assertEqual([n for n, b in jobs().items() if n != "ci-ok"
                          and re.search(r"(?m)^    needs:.*\bci-filters\b|^      - ci-filters$", b)], [])

    @classmethod
    def run_step(cls, edit, event="pull_request", before=None):
        script = cls.classify_script()
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            git = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a],
                                            cwd=tmp, check=True, capture_output=True)
            git("init", "-q")
            for rel in ["Cargo.toml", "Cargo.lock", "scripts/ci-lock-packages",
                        *(m for m in CRATES.values())]:
                (tmp / rel).parent.mkdir(parents=True, exist_ok=True)
                (tmp / rel).write_text((ROOT / rel).read_text())
            git("add", "-A")
            git("commit", "-q", "-m", "base")
            base = ""
            if event in ("merge_group", "push"):  # it fetches what it compares with
                git("branch", "group-base")
                git("remote", "add", "origin", str(tmp))
                base = git("rev-parse", "HEAD").stdout.decode().strip()
            edit(tmp)
            git("add", "-A")
            git("commit", "-q", "-m", "change")
            out = tmp / "out"
            out.write_text("")
            env = {"PATH": f"{Path(sys.executable).parent}:/usr/bin:/bin",
                   "EVENT": event, "MQ_BASE": base if event == "merge_group" else "",
                   "BEFORE": before if before is not None else base if event == "push" else "",
                   "GITHUB_OUTPUT": str(out)}
            subprocess.run(["bash", "-e", "-c", script], cwd=tmp, env=env, check=True,
                           capture_output=True)
            return {k for k, v in (line.split("=", 1) for line in out.read_text().split()) if v == "true"}

    def test_a_lock_change_runs_its_crates_jobs_and_the_flake_check(self):
        # A registry package only scootlaunch reaches (nothing builds on
        # scootlaunch).
        _, entries = lp.parse(REAL_LOCK)
        lone = None
        for key in sorted(entries):
            if key[2] and key[2].startswith("registry+"):
                try:
                    hit = lp.affected(REAL_LOCK, self.bumped_text(key), CRATES)
                except lp.Unsure:
                    continue
                if hit == [CRATES["scootlaunch"]]:
                    lone = key
                    break
        self.assertIsNotNone(lone, "no registry package reaches scootlaunch alone")
        got = self.run_step(lambda tmp: (tmp / "Cargo.lock").write_text(self.bumped_text(lone)))
        want = {v for v, value in classify([CRATES["scootlaunch"]]).items() if value == "true"}
        # workspace-lint: the crate change skips linux, whose lints it runs.
        self.assertEqual(got, want | {"nix_flake", "workspace_lint"})
        self.assertNotIn("scoot", got)

    @staticmethod
    def bumped_text(key):
        """The real lock with one package's checksum changed."""
        m = re.search(rf'(?m)^name = "{re.escape(key[0])}"\nversion = "{re.escape(key[1])}"\nsource = .*\nchecksum = "',
                      REAL_LOCK)
        flip = "1" if REAL_LOCK[m.end()] == "0" else "0"
        return REAL_LOCK[:m.end()] + flip + REAL_LOCK[m.end() + 1:]

    def test_blood_ships_in_the_merge_queue_and_answers_soon_on_a_pull_request(self):
        def new(rel):
            def edit(tmp):
                (tmp / rel).parent.mkdir(parents=True, exist_ok=True)
                (tmp / rel).write_text("new\n")
            return edit
        program = new("blood/scoot/main.blood")
        self.assertEqual(self.run_step(program), {"blood"})
        self.assertEqual(self.run_step(program, "merge_group"), {"blood", "blood_ship"})
        self.assertEqual(self.run_step(new("nix/blood-distro.nix")), {"nix_flake", "blood_ship"})
        rust = self.run_step(new("crates/scootbg/src/new.rs"), "merge_group")
        self.assertIn("scootbg", rust)
        self.assertFalse(rust & {"blood", "blood_ship"}, rust)

    def test_a_push_to_main_runs_all_but_what_blood_did_not_change(self):
        def new(rel):
            def edit(tmp):
                (tmp / rel).parent.mkdir(parents=True, exist_ok=True)
                (tmp / rel).write_text("new\n")
            return edit
        blood = {"blood", "blood_ship"}
        rust = new("crates/scootbg/src/new.rs")
        everything = self.run_step(rust, "schedule")
        self.assertEqual(everything, set(cf.classify_outputs(CI_YML).values()) - {"workspace_lint"})
        self.assertEqual(self.run_step(rust, "push"), everything - blood)
        self.assertEqual(self.run_step(new("crates/scoot/src/new.rs"), "push"), everything - blood)
        for rel in ("blood/scoot/main.blood", "nix/blood-apps.nix", "flake.lock", "a/path/nobody/knows"):
            with self.subTest(rel=rel):
                self.assertEqual(self.run_step(new(rel), "push"), everything)
        # A branch that is new, and a commit that is gone.
        for before in ("", "0" * 40, "1" * 40):
            with self.subTest(before=before):
                self.assertEqual(self.run_step(rust, "push", before), everything)

    def test_the_flake_check_runs_on_the_lock_s_output(self):
        self.assertIn("needs.changes.outputs.nix-flake != 'false'", cf.job_if(jobs()["nix-check"]))

    def test_a_lock_it_cannot_read_runs_everything(self):
        for what, edit in {
            "parse": lambda tmp: (tmp / "Cargo.lock").write_text(REAL_LOCK + "\n[[package\n"),
            "lock version": lambda tmp: (tmp / "Cargo.lock").write_text(REAL_LOCK.replace("version = 4", "version = 3", 1)),
        }.items():
            with self.subTest(what):
                # everything (scoot_goldens is lowered beside scoot, and
                # linux lints the workspace itself)
                self.assertEqual(self.run_step(edit), set(JOBS) - {"scoot_goldens", "workspace_lint"})



class WorkflowJobsTest(unittest.TestCase):
    """A ci.yml edit runs the jobs it changes, not every job: the classify
    step's ci.yml rule and scripts/ci-workflow-jobs, run as CI runs them in a
    scratch repository whose second commit is the edit. Whatever it cannot
    place runs everything."""

    EVERYTHING = set(JOBS) - {"scoot_goldens", "workspace_lint"}
    PROMO_STEP = "          python3 scripts/test_promo_shots.py\n"

    @staticmethod
    def run_edit(head, base=lambda text: text, files=()):
        """The outputs set true when ci.yml goes from base(real) to head(that)."""
        base_text = base(CI_YML)
        head_text = head(base_text)
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            git = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a],
                                            cwd=tmp, check=True, capture_output=True)
            git("init", "-q")
            for rel in ["scripts/ci-workflow-jobs", "scripts/ci-lock-packages"]:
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
    def edit_promo_step(cls, text):
        assert text.count(cls.PROMO_STEP) == 1
        return text.replace(cls.PROMO_STEP, cls.PROMO_STEP + "          echo planted\n")

    @staticmethod
    def plant(text, job):
        """text with job inserted just before ci-ok."""
        return text.replace("\n  ci-ok:\n", "\n" + job + "\n  ci-ok:\n", 1)

    AFTER_PROMO = ("  planted-after-promo:\n"
                   "    needs: [changes, promo]\n"
                   "    if: ${{ !cancelled() && needs.changes.outputs.lab != 'false' }}\n"
                   "    runs-on: ubuntu-latest\n"
                   "    steps:\n"
                   "      - run: echo after\n")

    def test_a_step_only_edit_runs_the_job_ci_ok_and_what_needs_it(self):
        self.assertEqual(self.run_edit(self.edit_promo_step), {"promo"})
        # An edit to ci-ok alone runs nothing more: it runs on every event.
        ci_ok = jobs()["ci-ok"]
        self.assertEqual(self.run_edit(lambda t: t.replace(ci_ok, ci_ok.replace(
            "      - name: Every job passed or was skipped\n",
            "      - name: Every job passed or was skipped\n        # planted\n", 1), 1)), set())
        # ci-ok runs on every event and collects promo's result.
        self.assertEqual(cf.job_if(jobs()["ci-ok"]), "always()")
        self.assertIn("      - promo\n", jobs()["ci-ok"])
        # A job that needs promo runs too, and so does one that needs it.
        after_after = ("  planted-after-after:\n"
                       "    needs:\n"
                       "      - planted-after-promo\n"
                       "    if: ${{ !cancelled() && needs.changes.outputs.portal != 'false' }}\n"
                       "    runs-on: ubuntu-latest\n"
                       "    steps:\n"
                       "      - run: echo after after\n")
        base = lambda t: self.plant(self.plant(t, self.AFTER_PROMO), after_after)
        self.assertEqual(self.run_edit(self.edit_promo_step, base=base), {"promo", "lab", "portal"})

    def test_a_dependent_that_reads_the_jobs_context_runs_everything(self):
        for read in ("needs.promo.result", "needs.promo.outputs.x",
                     # GitHub reads context names in any case.
                     "NEEDS.promo.result", "Needs['promo'].result", "toJSON(needs)"):
            with self.subTest(read):
                job = self.AFTER_PROMO.replace("echo after", f"echo ${{{{ {read} }}}}")
                base = lambda t, job=job: self.plant(t, job)
                self.assertEqual(self.run_edit(self.edit_promo_step, base=base), self.EVERYTHING)
        # In a double-quoted scalar GitHub decodes x6e and u006e escapes to n,
        # so each of these reads needs.promo without the text saying needs.
        for escape in ("x6e", "u006e"):
            with self.subTest(escape):
                job = self.AFTER_PROMO.replace(
                    "      - run: echo after\n",
                    f'      - run: "echo ${{{{ {chr(92) + escape}eeds.promo.result }}}}"\n')
                base = lambda t, job=job: self.plant(t, job)
                self.assertEqual(self.run_edit(self.edit_promo_step, base=base), self.EVERYTHING)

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
                head = lambda t, line=line: self.edit_promo_step(
                    t.replace("  promo:\n    name: promo script\n", "  promo:\n    name: promo script\n" + line, 1))
                self.assertEqual(self.run_edit(head), self.EVERYTHING)

    def test_a_new_job_runs_on_its_own_gate(self):
        job = self.AFTER_PROMO.replace("planted-after-promo", "planted-new").replace("[changes, promo]", "changes")
        self.assertEqual(self.run_edit(lambda t: self.plant(t, job)), {"lab"})

    def test_another_change_in_the_same_diff_still_runs_its_jobs(self):
        crate = "crates/scootlaunch/src/planted.rs"
        alone = {v for v, x in classify([crate]).items() if x == "true"}
        self.assertNotIn("promo", alone)
        # workspace-lint: the crate change skips linux, whose lints it runs.
        self.assertEqual(self.run_edit(self.edit_promo_step, files=[crate]),
                         alone | {"promo", "workspace_lint"})

    def test_an_edited_job_runs_even_where_a_rule_lowers_its_gate(self):
        # scoot_goldens is lowered beside scoot on a pull request; an edit to
        # the goldens job itself must still run it.
        step = jobs()["scoot-goldens"]
        line = next(l for l in step.splitlines() if l.startswith("        run: "))
        head = lambda t: t.replace(step, step.replace(line, line + " # planted", 1), 1)
        got = self.run_edit(head, files=["crates/scoot/src/planted.rs"])
        self.assertIn("scoot", got)
        self.assertIn("scoot_goldens", got)

    def test_when_the_script_cannot_run_everything_runs(self):
        # The base has no jobs: block the script can read.
        broken = lambda t: t.replace("\njobs:\n", "\njobz:\n", 1)
        self.assertEqual(self.run_edit(lambda t: self.edit_promo_step(CI_YML), base=broken),
                         self.EVERYTHING)

    def test_a_top_level_key_after_the_jobs_runs_everything(self):
        for what, tail in {
            "defaults": "\ndefaults:\n  run:\n    shell: bash\n",
            "env": "\nenv:\n  PLANTED: 1\n",
        }.items():
            with self.subTest(what):
                head = lambda t, tail=tail: self.edit_promo_step(t) + tail
                self.assertEqual(self.run_edit(head), self.EVERYTHING)
                self.assertEqual(self.run_edit(lambda t, tail=tail: t + tail), self.EVERYTHING)

    PROMO_IF = "    if: ${{ !cancelled() && needs.changes.outputs.promo != 'false' }}\n"

    @classmethod
    def promo_if(cls, text, new):
        start = text.index("\n  promo:\n")
        at = text.index(cls.PROMO_IF, start)
        return text[:at] + new + text[at + len(cls.PROMO_IF):]

    def test_an_if_only_edit_runs_the_job_on_its_new_gate(self):
        # Only the if: changes, and the gate forced is HEAD's, not BASE's.
        head = lambda t: self.promo_if(t, "    if: ${{ !cancelled() && needs.changes.outputs.lab != 'false' }}\n")
        self.assertEqual(self.run_edit(head), {"lab"})
        either = ("    if: ${{ !cancelled() && (needs.changes.outputs.lab != 'false' || "
                  "needs.changes.outputs.portal != 'false') }}\n")
        self.assertEqual(self.run_edit(lambda t: self.promo_if(t, either)), {"lab", "portal"})

    def test_an_and_gate_sets_each_of_its_outputs(self):
        body = jobs()["scootgreet-unsafe-gate"]
        line = next(l for l in body.splitlines() if l.startswith("        run: "))
        head = lambda t: t.replace(body, body.replace(line, line + " # planted", 1), 1)
        self.assertEqual(self.run_edit(head), {"scootgreet", "unsafe_gate_tests"})

    def test_an_if_it_cannot_force_runs_everything(self):
        for what, new in {
            "multi-line": "    if: ${{ !cancelled() &&\n      needs.changes.outputs.promo != 'false' }}\n",
            "multi-line, the gate on its second line": ("    if: github.event_name == 'push' ||\n"
                                                        "      needs.changes.outputs.promo != 'false'\n"),
            "quoted multi-line": "    if: \"${{ !cancelled() &&\n      needs.changes.outputs.promo != 'false' }}\"\n",
            "block scalar": "    if: >-\n      ${{ needs.changes.outputs.promo != 'false' }}\n",
            "bracket form": "    if: ${{ !cancelled() && needs.changes.outputs['promo'] != 'false' }}\n",
            "negated": "    if: ${{ !cancelled() && needs.changes.outputs.promo == 'false' }}\n",
            "beside an event test": ("    if: ${{ !cancelled() && needs.changes.outputs.promo != 'false' && "
                                     "github.event_name == 'push' }}\n"),
            "an unknown output": "    if: ${{ !cancelled() && needs.changes.outputs.planted != 'false' }}\n",
            "multi-line, a blank line before the rest": ("    if: github.event_name == 'push' ||\n\n"
                                                         "      needs.changes.outputs.promo != 'false'\n"),
            "folded block, a blank line first": "    if: >\n\n      ${{ needs.changes.outputs.promo == 'false' }}\n",
            "a whole gate that goes on, past its line, with no needs": (
                "    if: ${{ !cancelled() && needs.changes.outputs.promo != 'false' }}\n"
                "      && github.event_name == 'push'\n"),
            "quoted, a blank line inside": ("    if: \"${{ !cancelled() &&\n\n"
                                            "      needs.changes.outputs.promo == 'false' }}\"\n"),
        }.items():
            with self.subTest(what):
                self.assertEqual(self.run_edit(lambda t, new=new: self.promo_if(t, new)), self.EVERYTHING)

    def test_an_escaped_quoted_or_capitalised_if_runs_everything(self):
        # GitHub decodes a double-quoted x6e or u006e escape to n and reads
        # NEEDS as needs, so each of these is promo's real gate in a form the
        # script would not read.
        gate = "!cancelled() && {}eeds.changes.outputs.promo != 'false'"
        for what, new in {
            "x6e escape in double quotes": f'    if: "${{{{ {gate.format(chr(92) + "x6e")} }}}}"\n',
            "u006e escape in double quotes": f'    if: "${{{{ {gate.format(chr(92) + "u006e")} }}}}"\n',
            "double-quoted": f'    if: "${{{{ {gate.format("n")} }}}}"\n',
            "single-quoted": "    if: '${{ !cancelled() && needs.changes.outputs.promo != ''false'' }}'\n",
            "capitalised": f"    if: ${{{{ {gate.format('N').replace('Needs', 'NEEDS')} }}}}\n",
        }.items():
            with self.subTest(what):
                self.assertEqual(self.run_edit(lambda t, new=new: self.promo_if(t, new)), self.EVERYTHING)

    BEFORE_PROMO = ("  planted-before-promo:\n"
                    "    needs: changes\n"
                    "    if: ${{ !cancelled() && needs.changes.outputs.portal != 'false' }}\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: echo before\n")

    @staticmethod
    def in_promo(text, anchor, new):
        """text with new just before the first anchor in the promo job."""
        at = text.index(anchor, text.index("\n  promo:\n"))
        return text[:at] + new + text[at:]

    def test_a_running_job_that_reads_needs_past_its_gate_runs_everything(self):
        # Only the outputs a job-level if: names are forced, so a step that
        # reads another output sees it unset. Here it would skip the step,
        # ci-ok would pass, and main would go red.
        tests_step = "      - name: The promo scripts' tests and shellcheck\n"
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
                head = lambda t, step=step: self.in_promo(t, tests_step, step)
                self.assertEqual(self.run_edit(head), self.EVERYTHING)
        with self.subTest("a matrix"):
            matrix = ("    strategy:\n      matrix:\n"
                      "        lab: ${{ fromJSON(needs.changes.outputs.lab != 'false' && '[1]' || '[]') }}\n")
            self.assertEqual(self.run_edit(lambda t: self.in_promo(t, "    steps:\n", matrix)), self.EVERYTHING)
        with self.subTest("in a job a running job needs"):
            reads = self.BEFORE_PROMO.replace(
                "      - run: echo before\n",
                "      - if: ${{ needs.changes.outputs.lab != 'false' }}\n        run: exit 1\n")
            needs_it = lambda t: t.replace("  promo:\n    name: promo script\n    needs: changes\n",
                                           "  promo:\n    name: promo script\n    needs: [changes, planted-before-promo]\n", 1)
            base = lambda t: needs_it(self.plant(t, reads))
            self.assertEqual(self.run_edit(self.edit_promo_step, base=base), self.EVERYTHING)

    def test_what_an_edited_job_needs_runs_too(self):
        # promo needs a job gated on portal; GitHub skips promo if it skips
        # that, and ci-ok counts a skipped job as passing.
        needs_it = lambda t: t.replace("  promo:\n    name: promo script\n    needs: changes\n",
                                       "  promo:\n    name: promo script\n    needs: [changes, planted-before-promo]\n", 1)
        base = lambda t: needs_it(self.plant(t, self.BEFORE_PROMO))
        self.assertEqual(self.run_edit(self.edit_promo_step, base=base), {"promo", "portal"})
        # One it cannot force (an event test) runs everything.
        event = self.BEFORE_PROMO.replace(
            "${{ !cancelled() && needs.changes.outputs.portal != 'false' }}", "github.event_name == 'push'")
        base = lambda t: needs_it(self.plant(t, event))
        self.assertEqual(self.run_edit(self.edit_promo_step, base=base), self.EVERYTHING)
        # So does one written on one flow-style line, whose if: it cannot read.
        flow = "  planted-before-promo: {runs-on: ubuntu-latest, if: \"github.event_name == 'push'\", steps: [{run: exit 0}]}"
        base = lambda t: needs_it(self.plant(t, flow))
        self.assertEqual(self.run_edit(self.edit_promo_step, base=base), self.EVERYTHING)

    def test_a_needs_list_reads_past_comments_and_fails_on_anything_else(self):
        listed = self.AFTER_PROMO.replace("    needs: [changes, promo]\n",
                                          "    needs:\n      - changes\n      # why\n\n      - promo\n")
        base = lambda t: self.plant(t, listed)
        self.assertEqual(self.run_edit(self.edit_promo_step, base=base), {"promo", "lab"})
        odd = self.AFTER_PROMO.replace("    needs: [changes, promo]\n",
                                       "    needs:\n      - changes\n      - ${{ 'promo' }}\n")
        base = lambda t: self.plant(t, odd)
        self.assertEqual(self.run_edit(self.edit_promo_step, base=base), self.EVERYTHING)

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
                head = lambda t, line=line: self.edit_promo_step(t).replace(
                    "\n  ci-ok:\n", "\n" + line + "\n  ci-ok:\n", 1)
                self.assertEqual(self.run_edit(head), self.EVERYTHING)

    def test_the_step_sets_only_classify_variables(self):
        body = jobs()["changes"]
        arm = re.search(r'for v in \$\{forced:-\}; do\n\s*case "\$v" in\n\s*([^)]+)\)', body)
        self.assertIsNotNone(arm)
        self.assertEqual(set(arm.group(1).replace(" ", "").split("|")), set(JOBS))


class LockModelTest(unittest.TestCase):
    """check-ci-filters models Cargo.lock as the classify step runs it:
    alone it is sure to start only what the pinned lock rule sets."""

    def test_cargo_lock_alone_starts_only_the_flake_check(self):
        got = cf.run_classify(CI_YML, ["Cargo.lock", "Cargo.toml"])
        self.assertEqual({v for v, value in got["Cargo.lock"].items() if value == "true"}, {"nix_flake"})
        self.assertEqual(got["Cargo.toml"]["scoot"], "true")

    def test_a_lock_rule_that_drifts_fails(self):
        line = 'manifests=$(python3 scripts/ci-lock-packages "$base"); then'
        self.assertIn(line, CI_YML)
        errors = new_errors(ci_yml=CI_YML.replace(line, line.replace('"$base"', '"$base" --quick')))
        self.assertTrue(any("lock rule is not the one" in e for e in errors), errors)

    def test_a_lock_reader_is_probed_as_cargo_lock_unless_listed(self):
        saved = dict(cf.LOCK_READERS)
        try:
            cf.LOCK_READERS.clear()
            errors = cf.check(ROOT)
            self.assertTrue(errors and all("Cargo.lock must run job scootbg" in e for e in errors), errors)
            cf.LOCK_READERS.update(saved, **{"crates/scootbg/src/lib.rs": "x"})
            self.assertEqual(cf.check(ROOT), ["stale exemption: crates/scootbg/src/lib.rs is in "
                                              "LOCK_READERS but no longer reads Cargo.lock"])
        finally:
            cf.LOCK_READERS.clear()
            cf.LOCK_READERS.update(saved)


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
        "blood/bench/package/package-plants.py": None,
        # a path planted in a scratch repository, not this repo's file
        "scripts/test_check_repo_rules.py": None,
    }
    NAMES = re.compile(r"nix/tests\.nix|nix/modules/|\b[\w-]+-tests\.nix|test-looks\b|test-look-packs|"
                       r"test-look-retired|nixos-fonts-check|kache-config-check|scootgreet-vm-test\.nix")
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
            self.assertLessEqual(outputs, {"nix_flake", "docs_site", "greeter_vm", "blood_ship"}, f)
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
            if (f.startswith(("nix/", ".github/", ".claude/", "docs/", "dev/", "site/src/content/"))
                    or f.endswith((".md", ".mdx")) or f in ("flake.nix", "scripts/test_check_ci_filters.py")):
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
                    code = code.replace(".#" + GreeterVmTest.ATTR, "")
                if name == LockVmTest.JOB:
                    # the same, for the lock screen's VM
                    code = code.replace(".#" + LockVmTest.ATTR, "")
                if name in BloodJobsTest.JOBS:
                    # held to their own gates there
                    code = BloodJobsTest.OWN.sub("", code)
                if name == "lab":
                    # the program its parity check asks: nix/blood*.nix run it
                    code = code.replace(" .#scoot-look-blood", "")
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
        self.assertEqual(re.findall(r"(?<![\w])\.#([\w.-]+)", code), [self.ATTR])
        self.assertIn(".#" + self.ATTR, code)


class LockVmTest(unittest.TestCase):
    """The scootlock-nixos job boots `legacyPackages.x86_64-linux.scootlock-vm`:
    the real scootlock and the real compositor. So it rides the scootlock
    gate, which every crate path those builds read sets (the filters'
    closure check holds the scootlock job to it), and the VM's own nix/
    files run it through the catch-all."""
    JOB = "scootlock-nixos"
    ATTR = "legacyPackages.x86_64-linux.scootlock-vm"

    def test_the_job_is_gated_on_scootlock_and_builds_only_the_vm(self):
        body = jobs()[self.JOB]
        self.assertIn("needs.changes.outputs.scootlock != 'false'", cf.job_if(body) or "")
        code = "\n".join(l for l in cf._lines(body) if not l.strip().startswith("- name:"))
        self.assertEqual(re.findall(r"(?<![\w])\.#([\w.-]+)", code), [self.ATTR])
        self.assertIn("scootlock-nixos", jobs()["ci-ok"])

    def test_the_vm_s_files_run_it(self):
        files = ["nix/scootlock-vm-test.nix", "nix/lib/atspi-client.nix", "nix/scootlock.nix",
                 "flake.nix", "crates/scootlock/src/lock/a11y.rs", "crates/scoot/src/main.rs",
                 "crates/scoot-dbus/src/atspi/bridge.rs"]
        for f, flags in cf.run_classify(CI_YML, files).items():
            with self.subTest(file=f):
                self.assertEqual(flags.get("scootlock"), "true")


class BloodJobsTest(unittest.TestCase):
    """The jobs of the programs in Blood: each has a gate that only their own
    paths open, builds nothing else, is waited for by ci-ok (but for the audit, which
    only informs), and what they download is all that is kept."""
    JOBS = {"blood": "blood", "bloodtest-audit": "blood", "blood-packages": "blood-ship", "blood-distro": "blood-ship"}
    OWN = re.compile(r"\.#(scoot-blood|blood-ci|legacyPackages\.(x86_64-linux\.scoot-blood-vm|"
                     r"\$\(uname -m\)-linux\.scoot-blood-distro\.\$DEB))(?![\w-])")

    def test_each_has_its_gate_and_builds_only_blood(self):
        for name, output in self.JOBS.items():
            with self.subTest(job=name):
                body = jobs()[name]
                self.assertEqual(cf.job_if(body), "${{ !cancelled() && needs.changes.outputs."
                                 + output + " != 'false' }}")
                (self.assertNotIn if name == "bloodtest-audit" else self.assertIn)(f"      - {name}\n", jobs()["ci-ok"])
                self.assertNotRegex(self.OWN.sub("", body), r"\.#\w")
                self.assertNotRegex(body, r"\bcargo\b|secrets\.")

    def test_only_downloads_are_cached(self):
        nightly = (ROOT / ".github/workflows/blood-nightly.yml").read_text()
        self.assertNotIn("actions/cache", nightly)
        for name in self.JOBS:
            for step in re.findall(r"(?s)uses: actions/cache.*?key:", jobs()[name]):
                self.assertEqual(re.findall(r"(?m)^\s+path: (.*)$", step), ["~/.cache/blood/v1/pkgs"])

    def test_both_halves_run_on_both_processors(self):
        body = jobs()["blood"]
        self.assertIn("        arch: [arm64, x86-64]\n        half: [1, 2]\n", body)
        self.assertIn('scripts/blood-fresh scripts/blood-test --half "$HALF"', body)

    def test_what_the_packages_are_made_of_opens_their_gate(self):
        files = ["nix/blood.nix", "nix/blood-apps.nix", "nix/blood-distro.nix", "nix/blood-portable-cc.nix",
                 "nix/blood-rust-packages.nix", "nix/blood-upgrade-check.nix", "nix/blood-vm-test.nix", "nix/modules/blood.nix", "flake.nix", "blood/link.sh", "blood/label.sh",
                 *(str(p.relative_to(ROOT)) for pattern in ("order/*", "bench/package/package.sh", "bench/package/order*", "bench/package/distro*", "bench/package/processor.sh")
                   for p in (ROOT / "blood").glob(pattern))]
        for f, flags in cf.run_classify(CI_YML, files).items():
            with self.subTest(file=f):
                self.assertEqual(flags.get("blood_ship"), "true")


class CoverAndSubsetTest(unittest.TestCase):
    """COVERED_BY and SUBSET_OF are checked, not trusted."""
    GOLDENS_BUILD = "cargo build -p scoot -p scootbg -p scootbar\n"

    def goldens(self, old, new):
        body = jobs()["scoot-goldens"]
        self.assertIn(old, body)
        return CI_YML.replace(body, body.replace(old, new))

    def test_a_cover_that_stops_building_the_crate_fails(self):
        ci = self.goldens(self.GOLDENS_BUILD, "cargo build -p scoot -p scootbg\n")
        errors = new_errors(ci_yml=ci)
        self.assertTrue(any("bad cover" in e and "does not name scootbar" in e for e in errors), errors)

    def test_a_cover_that_tests_less_fails(self):
        ci = self.goldens(" -p scootctl --test '*' --no-fail-fast", " --test '*' --no-fail-fast")
        ci = ci.replace(" -p scootctl --test '*'\n", " --test '*'\n")
        errors = new_errors(ci_yml=ci)
        self.assertTrue(any("bad cover" in e and "scootctl" in e for e in errors), errors)

    def test_a_subset_job_that_builds_more_fails(self):
        ci = self.goldens(self.GOLDENS_BUILD, "cargo build -p scoot -p scootbg -p scootbar -p scootlaunch\n")
        errors = new_errors(ci_yml=ci)
        self.assertTrue(any("bad subset" in e and "scootlaunch" in e for e in errors), errors)

    def test_the_subset_is_what_spares_a_compositor_change_the_goldens_job(self):
        errors = cf.check(ROOT, subset_of={})
        self.assertTrue(any("crates/scoot/src/" in e and "job scoot-goldens" in e for e in errors), errors)


class GoldensJobTest(unittest.TestCase):
    # scoot-goldens stands in for linux on a bar-side change, so its test
    # step must be linux's: the same crates, every integration test file,
    # nothing filtered, and the same environment.
    def test_it_runs_linux_s_crates_integration_tests_in_linux_s_environment(self):
        linux = steps(jobs()["linux"])["cargo nextest (live XWayland suites required)"]
        goldens = steps(jobs()["scoot-goldens"])["Integration tests, the bar required"]
        run = re.search(r"(?m)^\s*(cargo nextest run -p scoot .*) --no-fail-fast$", linux).group(1)
        self.assertRegex(goldens, rf"(?m)^\s*{re.escape(run)} --test '\*' --no-fail-fast$")
        one = run.replace("cargo nextest run", "scripts/ci-cargo-test")
        self.assertRegex(goldens, rf"(?m)^\s*{re.escape(one)} --test '\*'$")
        exports = lambda body: {l.strip() for l in body.splitlines() if l.strip().startswith("export ")}
        self.assertEqual(exports(goldens), exports(linux))

    def test_a_change_that_runs_linux_does_not_also_run_it(self):
        # Sound only while linux does all of its work: SUBSET_OF says so,
        # and check-ci-filters.py checks it.
        self.assertEqual(cf.SUBSET_OF.get("scoot-goldens"), "linux")
        step = jobs()["changes"]
        # Only on a pull request or a queue group: main, nightly and a
        # dispatch run it beside linux, so the job is exercised.
        self.assertRegex(step, r'(?m)^\s+if \[ -n "\$base" \] && \[ "\$EVENT" != push \] && \[ "\$scoot" = true \]; then\n'
                               r'\s+scoot_goldens=false\n\s+fi\n'
                               r'(?:\s+.*\n)*?\s+echo "scoot=\$scoot scoot_goldens=')

    def test_it_builds_what_linux_builds_for_its_tests(self):
        build = lambda body: re.search(r"(?m)^\s*(?:run: )?(cargo build -p scoot .*)$", body).group(1)
        self.assertEqual(build(jobs()["scoot-goldens"]), build(jobs()["linux"]))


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

    def test_what_blood_s_packages_bring_runs_their_jobs(self):
        reads = {path for _nix, path in cf.blood_package_reads(ROOT)}
        self.assertLessEqual({"resources/scoot-session", "NOTICE", "resources/scootgreet",
                              "packaging/deb/scoot.desktop", "packaging/arch/scootbar/bar.toml.example"}, reads)
        # A folder with a name counts by what is taken from it, and whole when
        # that cannot be told.
        self.assertFalse(reads & {"packaging", "resources"}, reads)
        at = "nix/blood-planted.nix"
        for text, want in (('  site = ../site;\n  a = "${site}/package.json";\n', "site/package.json"),
                           ('  site = ../site;\n  a = "${site}/package.json" + site;\n', "site/astro.config.mjs")):
            errors = new_errors(files={at: text})
            self.assertTrue(any(f"{want} needs blood_ship=true ({at}" in e for e in errors), errors)
        self.assertEqual(new_errors(files={at: "  # ../site\n"}), [])
        # A fileset without documents; with them they are asked for.
        self.assertIn("packaging/rpm/scoot.spec", reads)
        self.assertNotIn("packaging/rpm/README.md", reads)
        errors = new_errors(files={at: "  a = ../packaging/rpm;\n"})
        self.assertTrue(any("packaging/rpm/README.md needs blood_ship=true" in e for e in errors), errors)
        cut = CI_YML.replace("                  nix_flake=true\n                  blood_ship=true ;;\n                scripts/scoot-session-test.sh)",
                             "                  nix_flake=true ;;\n                scripts/scoot-session-test.sh)")
        self.assertNotEqual(cut, CI_YML)
        self.assertTrue(any("resources/scoot-session needs blood_ship=true" in e for e in new_errors(cut)))

    def test_what_blood_s_tests_read_beside_blood_runs_the_blood_job(self):
        at = 'let path = "${std.sys.Env.var("LOOKS") ?? "../looks"}/${name}/look.toml"'
        # Nothing at the root has these names: bad input, or a package.
        noise = 'for bad in ["../x", "..", "../scoot-core/", "/a/../looks"] {}'
        blood = {"blood/scootui/planted.blood": at + "\n" + noise + "\n"}
        with tempfile.TemporaryDirectory() as tmp:
            reads = cf.blood_reads(scratch_tree(tmp, files=blood))
        self.assertEqual({r for s, r in reads if s.endswith("planted.blood")}, {"looks"})
        self.assertEqual(new_errors(files=blood), [])
        cut = re.sub(r"(?m)^( +looks/\*\)\n(?: +(?!blood)\w+=true\n)*) +blood=true\n", r"\1", CI_YML)
        self.assertNotEqual(cut, CI_YML)
        errors = new_errors(cut, files=blood)
        self.assertTrue(any("looks/linen/look.toml needs blood=true" in e for e in errors), errors)
        # The scenes of bench/ run in no job of a pull request.
        scene = {"/".join(("blood", "bench", "planted.blood")): '"../lab/README.md"\n'}
        self.assertEqual(new_errors(files=scene), [])
        self.assertTrue(new_errors(files={"blood/scoot/planted.blood": '"../lab/README.md"\n'}))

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


def steps(job_body):
    """Each step of a job, keyed by its name."""
    parts = re.split(r"(?m)^      - name: (.+)$", job_body)
    return dict(zip(parts[1::2], parts[2::2]))


class XwaylandSuiteTest(unittest.TestCase):
    # xwayland is a default feature, so the `linux` suites are the xwayland
    # suites: their live halves must run there, not skip, and the GPU-free
    # smoke run must not see the Xwayland binary.
    def test_the_linux_test_steps_require_the_live_xwayland_suites(self):
        found = []
        for name, body in steps(jobs()["linux"]).items():
            if not re.search(r"(?m)^\s*(cargo nextest run|cargo test|scripts/ci-cargo-test) -p scoot ", body):
                continue
            found.append(name)
            with self.subTest(step=name):
                self.assertIn('export PATH="$CI_XWAYLAND_PATH:$PATH"', body)
                self.assertIn("export SCOOT_REQUIRE_XWAYLAND=1", body)
        self.assertEqual(len(found), 2, found)

    def test_the_gpu_free_smoke_run_has_no_xwayland(self):
        body = steps(jobs()["linux"])["scripts/smoke-test.sh (--headless)"]
        # A step's text runs on to the next step's leading comment.
        code = "\n".join(line for line in body.splitlines() if not line.lstrip().startswith("#"))
        self.assertNotIn("CI_XWAYLAND_PATH", code)
        self.assertNotIn("xwayland", code.lower())


class IntegrationJobsRunEveryFileTest(unittest.TestCase):
    # A hand-written `--test` list left 24 compositor-needing files skipping
    # in the unit jobs and never run in these. Each crate's compositor run
    # takes every integration test file, with its REQUIRE variable set so a
    # missing compositor fails instead of skipping, and nothing narrows it:
    # no filter, no skip, and every feature a test file gates on is on.
    RUNS = (("scootbg-integration", "scootbg", "SCOOTBG_REQUIRE_SCOOT"),
            ("scootbar-integration", "scootbar", "SCOOTBAR_REQUIRE_SCOOT"),
            ("scootbar-integration", "scootui", "SCOOTBAR_REQUIRE_SCOOT"))
    # Features a test file gates on that the every-file run leaves off, and
    # the line in the same step that runs them instead.
    ELSEWHERE = {("scootbar", "icon-image"):
                 "cargo nextest run -p scootbar --features icon-image --test icons --no-fail-fast"}
    RUNNERS = ("cargo nextest run", "scripts/ci-cargo-test")

    def step(self, job, crate, require):
        steps = re.split(r"(?m)^      - ", jobs()[job])
        found = [s for s in steps if f'{require}: "1"' in s
                 and all(re.search(rf"(?m)^\s+{re.escape(r)} -p {crate} [^\n]*--test '\*'", s)
                         for r in self.RUNNERS)]
        self.assertEqual(len(found), 1, f"{job} has no single {require} step running every {crate} test file")
        return found[0]

    def every_file_runs(self, step, crate):
        """Each every-file line's arguments after its runner, as tokens."""
        import shlex
        runs = []
        for line in step.splitlines():
            line = line.strip()
            for runner in self.RUNNERS:
                if line.startswith(f"{runner} -p {crate} ") and "--test '*'" in line:
                    runs.append((runner, shlex.split(line[len(runner):])))
        self.assertEqual(sorted(r for r, _ in runs), sorted(self.RUNNERS), step)
        return runs

    def enabled(self, crate, args):
        import tomllib
        features = tomllib.loads((ROOT / "crates" / crate / "Cargo.toml").read_text()).get("features", {})
        todo = [] if "--no-default-features" in args else ["default"]
        if "--features" in args:
            todo += args[args.index("--features") + 1].split(",")
        seen = set()
        while todo:
            name = todo.pop()
            if name in features and name not in seen:
                seen.add(name)
                todo.extend(features[name])
        return seen - {"default"}

    def test_each_compositor_run_takes_every_test_file(self):
        for job, crate, require in self.RUNS:
            with self.subTest(job=job, crate=crate):
                self.step(job, crate, require)

    def test_nothing_narrows_an_every_file_run(self):
        # Only these arguments: anything else (-E, --skip, --exclude,
        # --exact, a name filter, harness arguments after --) could drop
        # tests without failing.
        allowed_flags = {"--no-default-features", "--no-fail-fast"}
        for job, crate, require in self.RUNS:
            for runner, args in self.every_file_runs(self.step(job, crate, require), crate):
                with self.subTest(job=job, crate=crate, runner=runner):
                    rest, extra = list(args), []
                    while rest:
                        arg = rest.pop(0)
                        if arg in ("-p", "--features", "--test") and rest:
                            value = rest.pop(0)
                            if arg == "-p" and value != crate or arg == "--test" and value != "*":
                                extra.append(f"{arg} {value}")
                        elif arg not in allowed_flags:
                            extra.append(arg)
                    self.assertEqual(extra, [], f"{runner} -p {crate} narrows its run")

    def test_every_feature_a_test_file_gates_on_is_on(self):
        # A test file or test under a feature the run leaves off compiles
        # to nothing and passes; one under not(feature) compiles out when
        # it is on. Either way the run would shrink without failing.
        for job, crate, require in self.RUNS:
            step = self.step(job, crate, require)
            for runner, args in self.every_file_runs(step, crate):
                on = self.enabled(crate, args)
                for path in sorted((ROOT / "crates" / crate / "tests").rglob("*.rs")):
                    text = path.read_text()
                    for n, line in enumerate(text.splitlines(), 1):
                        if "cfg" not in line or "feature" not in line:
                            continue
                        where = f"{path.relative_to(ROOT)}:{n}"
                        with self.subTest(runner=runner, crate=crate, at=where):
                            self.assertNotIn("not(", line.replace(" ", ""), where)
                            for name in re.findall(r'feature\s*=\s*"([\w-]+)"', line):
                                if name in on:
                                    continue
                                self.assertTrue(self.ELSEWHERE.get((crate, name), "\0") in step,
                                                f"{where}: {runner} -p {crate} runs without {name}")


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


def _run_one(test_id):
    """One test in a worker process: (tests run, passed, report)."""
    import io
    stream = io.StringIO()
    suite = unittest.defaultTestLoader.loadTestsFromName(test_id, sys.modules[__name__])
    result = unittest.TextTestRunner(stream=stream, verbosity=0).run(suite)
    return result.testsRun, result.wasSuccessful(), stream.getvalue()


def _flatten(suite):
    for item in suite:
        if isinstance(item, unittest.TestSuite):
            yield from _flatten(item)
        else:
            yield item


def main():
    """Every test, one per worker across the machine's cores: most of them
    build a scratch tree and run the whole check, and they share nothing,
    so this is the suite's wall time divided by the cores (the changes job,
    on every PR's critical path, runs it)."""
    import os
    import time
    from concurrent.futures import ProcessPoolExecutor
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    ids = [t.id().split(".", 1)[1] for t in _flatten(suite)]
    start = time.monotonic()
    with ProcessPoolExecutor(max_workers=os.cpu_count() or 1) as pool:
        results = list(pool.map(_run_one, ids))
    failed = [(i, out) for i, (_n, ok, out) in zip(ids, results) if not ok]
    for test_id, out in failed:
        print(f"=== {test_id}\n{out}")
    ran = sum(n for n, _ok, _out in results)
    print(f"Ran {ran} tests in {time.monotonic() - start:.1f}s on {os.cpu_count()} cores: "
          + (f"FAILED ({len(failed)})" if failed else "OK"))
    return 1 if failed or ran != len(ids) else 0


class NixCheckGateTest(unittest.TestCase):
    """nix-check runs for what `nix flake check` builds or reads, not for
    the compositor: no flake check builds `scoot` or `scootctl`, so their
    files other than the manifests (which every crane build reads) and the
    cursor shapes (nix/mocu-cursor-theme.nix), which are Blood's copy, start no
    nix-check."""

    def gates(self):
        outputs = cf.classify_outputs(CI_YML)
        cond = cf.job_if(jobs()["nix-check"])
        return {outputs[o] for o in re.findall(r"needs\.changes\.outputs\.([\w-]+)", cond)}

    def test_a_compositor_source_change_starts_no_nix_check(self):
        for path in ("crates/scoot/src/compositor/mod.rs", "crates/scoot/src/main.rs",
                     "crates/scoot/tests/look_ipc.rs", "crates/scootctl/src/main.rs"):
            with self.subTest(path):
                got = classify([path])
                self.assertEqual({g for g in self.gates() if got.get(g) == "true"}, set())

    def test_what_the_flake_reads_of_the_compositor_starts_it(self):
        for path in ("crates/scoot/Cargo.toml", "crates/scootctl/Cargo.toml",
                     "blood/scoot-cursor/mocu/default.svg",
                     "blood/scoot-cursor/mocu/README.md"):
            with self.subTest(path):
                got = classify([path])
                self.assertTrue(any(got.get(g) == "true" for g in self.gates()), got)


class UnsafeGateTestsTest(unittest.TestCase):
    """scootgreet's unsafe-gate mutation tests skip only a classified change
    that touches none of their inputs, and only on an explicit `false`."""

    def errors(self, ci_yml=CI_YML, names=None):
        dir_to_pkg, graph, dev = cf.workspace(ROOT)
        return cf._unsafe_gate_errors(ROOT, ci_yml, cf.jobs(ci_yml), cf.classify_outputs(ci_yml),
                                      dir_to_pkg, graph, dev, names=names)

    def test_the_repo_passes(self):
        self.assertEqual(self.errors(), [])

    def test_builds_on_is_read_from_the_test_file(self):
        names = cf.builds_on(ROOT)
        self.assertIn("scootui", names)
        self.assertIn("scoot-rt", names)

    def test_a_crate_arm_that_leaves_it_false_fails(self):
        arm = "                crates/scootui/*)\n                  unsafe_gate_tests=true\n"
        self.assertIn(arm, CI_YML)
        errors = self.errors(CI_YML.replace(arm, "                crates/scootui/*)\n"))
        self.assertTrue(errors, "dropping the scootui arm's line passed")
        for e in errors:
            self.assertRegex(e, r"^under-trigger: crates/scootui/\S+ is an input of ")

    def test_the_catch_all_holds_the_manifest_the_toolchain_and_ci_yml(self):
        arm = "                *)\n                  unsafe_gate_tests=true\n"
        self.assertIn(arm, CI_YML)
        errors = "\n".join(self.errors(CI_YML.replace(arm, "                *)\n")))
        for path in ("Cargo.toml", "flake.nix", "flake.lock", "nix/dev-shell.nix",
                     ".github/workflows/ci.yml"):
            with self.subTest(path):
                self.assertIn(f"under-trigger: {path} is an input", errors)

    def test_builds_on_must_hold_every_crate_the_copy_builds_on(self):
        names = tuple(n for n in cf.builds_on(ROOT) if n != "scoot-xdg")
        self.assertIn("unsafe gate: BUILDS_ON lacks 'scoot-xdg', which the scootgreet copy builds on",
                      self.errors(names=names))
        self.assertTrue(any("BUILDS_ON names 'nope'" in e
                            for e in self.errors(names=cf.builds_on(ROOT) + ("nope",))))

    def test_the_job_skips_them_only_on_false(self):
        rule = ("    if: ${{ !cancelled() && needs.changes.outputs.scootgreet != 'false' && "
                "needs.changes.outputs.unsafe-gate-tests != 'false' }}\n")
        self.assertIn(rule, jobs()[cf.UNSAFE_GATE_JOB])
        for planted in (rule.replace("unsafe-gate-tests != 'false'", "unsafe-gate-tests == 'true'"),
                        rule.replace("scootgreet != 'false'", "scootgreet == 'true'"),
                        rule.replace(" && needs.changes.outputs.unsafe-gate-tests != 'false'", ""),
                        rule.replace("!cancelled()", "github.event_name == 'push'")):
            with self.subTest(planted):
                errors = self.errors(CI_YML.replace(rule, planted, 1))
                self.assertTrue(any("other than in job" in e for e in errors), errors)

    def test_no_other_job_runs_them(self):
        gate = "        run: scripts/check-scootgreet-unsafe\n"
        self.assertIn(gate, jobs()["scootgreet"])
        planted = CI_YML.replace(gate, "        run: |\n          python3 scripts/test_check_scootgreet_unsafe.py\n"
                                       "          scripts/check-scootgreet-unsafe\n", 1)
        errors = self.errors(planted)
        self.assertIn(f"unsafe gate: job scootgreet runs {cf.UNSAFE_GATE_TESTS} other than in job "
                      f"{cf.UNSAFE_GATE_JOB} under if: {cf.UNSAFE_GATE_IF}", errors)

    def test_the_job_runs_them(self):
        body = jobs()[cf.UNSAFE_GATE_JOB]
        self.assertRegex(body, r"(?m)^          python3 scripts/test_check_scootgreet_unsafe\.py$")
        self.assertNotIn("\n      - name: One unsafe function", body)
        self.assertIn(f"      - {cf.UNSAFE_GATE_JOB}\n", jobs()["ci-ok"], "ci-ok needs it")

    def test_the_whole_step_sets_it_for_a_pull_request_from_its_diff(self):
        def touch(rel):
            return lambda tmp: (tmp / rel).write_text((tmp / rel).read_text() + "\n# planted\n")
        self.assertNotIn("unsafe_gate_tests", ClassifyStepTest.run_step(touch("crates/scoot/Cargo.toml")))
        self.assertIn("unsafe_gate_tests", ClassifyStepTest.run_step(touch("crates/scootgreet/Cargo.toml")))
        self.assertIn("unsafe_gate_tests", ClassifyStepTest.run_step(touch("Cargo.toml")))

    def test_a_change_outside_its_inputs_clears_it(self):
        for path in ("crates/scoot/src/compositor/mod.rs", "crates/scootbar/src/main.rs",
                     "crates/scootlaunch/src/main.rs", "docs/versioning.md", "nix/tests.nix"):
            with self.subTest(path):
                self.assertEqual(classify([path])["unsafe_gate_tests"], "false")
        for path in ("crates/scootgreet/src/fd.rs", "crates/scootui/src/canvas.rs",
                     "crates/scoot-core/src/lib.rs", "scripts/check-scootgreet-unsafe"):
            with self.subTest(path):
                self.assertEqual(classify([path])["unsafe_gate_tests"], "true")



class BloodNightTest(unittest.TestCase):
    def test_a_change_to_whatever_blood_reads_is_played_at_night(self):
        root = Path(__file__).resolve().parent.parent
        night = (root / ".github/workflows/blood-nightly.yml").read_text()
        watched = re.search(r'git diff --quiet "\$last" HEAD -- (.+?) &&', night).group(1).split()
        tracked = subprocess.run(["git", "ls-files", "-z", "--", "blood/**.blood", "blood/**.py", "blood/**.sh",
                                  "blood/**.nix", "nix/blood*.nix"], cwd=root, check=True,
                                 capture_output=True, text=True).stdout
        files = [root / p for p in tracked.split("\0") if p]
        read = set()
        for f in files:
            for path in re.findall(r"(?:\.\./)+([a-z][\w.-]*(?:/[\w.-]+)*)", f.read_text(errors="replace")):
                top = path.split("/")[0]
                if (root / top).is_dir() and not (root / "blood" / top).exists():
                    read.add(path)
        self.assertIn("resources/scootgreet", read)
        self.assertIn("VERSION", watched)
        missed = {p for p in read if not any(p == w or p.startswith(w + "/") for w in watched)}
        self.assertEqual(missed, set())


class NoDiffEventsRunEverythingTest(unittest.TestCase):
    """Main, nightly, dispatch, and a merge group whose base can't be
    fetched classify no diff, so every job runs. That rests on each
    output's starting value in the classify step being `true`: one that
    started `false` would skip its jobs on those events with nothing else
    failing, since a pull request's diff resets every value before the arms
    run."""

    EVENTS = {
        "push": "",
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

    # workspace-lint runs a crate change's workspace lints when linux does
    # not; with linux running, it has nothing to add, so it is the one
    # output that stays false.
    STANDS_IN_FOR_LINUX = {"workspace_lint"}

    def test_every_output_is_true_on_each_event_with_no_diff(self):
        mapped = self.mapped_outputs()
        self.assertGreater(len(mapped), 10, "the changes job's output mapping")
        for event, mq_base in self.EVENTS.items():
            with self.subTest(event=event):
                got = self.run_event(event, mq_base)
                self.assertEqual(set(got), mapped, "the step writes exactly the mapped outputs")
                self.assertEqual(got["scoot"], "true")
                self.assertEqual({k for k, v in got.items() if v != "true"}, self.STANDS_IN_FOR_LINUX)

    def test_a_dispatch_for_blood_runs_its_jobs_alone(self):
        got = self.run_event("workflow_dispatch", "", only="blood")
        self.assertEqual({k for k, v in got.items() if v == "true"}, {"blood", "blood_ship"})
        # Whoever asks for everything gets it, and no other event is narrowed.
        for event, only in (("workflow_dispatch", "everything"), ("push", "blood"), ("schedule", "blood")):
            with self.subTest(event=event, only=only):
                got = self.run_event(event, "", only=only)
                self.assertEqual({k for k, v in got.items() if v != "true"}, self.STANDS_IN_FOR_LINUX)

    def test_a_pull_request_with_the_same_change_runs_nothing(self):
        # The control: the same scratch change, read as a pull request's
        # diff, is a docs-only change and starts no job, so the test above
        # sees the starting values and not the arms.
        got = self.run_event("pull_request", "")
        self.assertEqual({k for k, v in got.items() if v == "true"}, set())

    def test_a_starting_value_of_false_fails_the_check(self):
        script = ClassifyStepTest.classify_script()
        for name in ("unsafe_gate_tests", "nix_flake", "scoot"):
            with self.subTest(name=name):
                line = f"\n{name}=true\n"
                self.assertTrue(line in script, f"no {line.strip()!r} line in the classify step")
                planted = script.replace(line, f"\n{name}=false\n", 1)
                got = self.run_event("push", "", planted)
                self.assertEqual({k for k, v in got.items() if v != "true"},
                                 {name} | self.STANDS_IN_FOR_LINUX)


if __name__ == "__main__":
    sys.exit(main())
