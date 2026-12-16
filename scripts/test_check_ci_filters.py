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
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve() \
    if __name__ != "__main__" or len(sys.argv) <= 2 else Path(sys.argv[1]).resolve()


def repo_root():
    # argv[1] is an optional repo root for both runner and unittest paths.
    for arg in sys.argv[1:]:
        p = Path(arg)
        if p.is_dir() and (p / ".github/workflows/ci.yml").exists():
            return p.resolve()
    return Path(__file__).resolve().parents[1]


ROOT = repo_root()

CI_YML = (ROOT / ".github/workflows/ci.yml").read_text()
M = re.search(r"while IFS= read -r path; do\n(.*?)\n\s*done <<<", CI_YML, re.DOTALL)
assert M, "classify case block not found"
CASE_BODY = M.group(1)

JOBS = ["scoot", "scootbg", "scootbar", "scootlaunch",
        "scootnotify", "scootgreet", "scootlock", "portal", "look", "release_config",
        "docs_site", "session", "lab", "lab_gl"]


def classify(paths):
    script = (
        "scoot=false; scootbg=false; scootbar=false; "
        "scootlaunch=false; scootnotify=false; scootgreet=false; scootlock=false; portal=false; look=false; "
        "release_config=false; docs_site=false; session=false; lab=false; lab_gl=false;\n"
    )
    for p in paths:
        script += f'path={p!r}\n' + CASE_BODY + "\n"
    script += 'echo "scoot=$scoot scootbg=$scootbg scootbar=$scootbar scootlaunch=$scootlaunch scootnotify=$scootnotify scootgreet=$scootgreet scootlock=$scootlock portal=$portal look=$look release_config=$release_config docs_site=$docs_site session=$session lab=$lab lab_gl=$lab_gl"\n'
    out = subprocess.run(["bash", "-c", script], capture_output=True, text=True)
    assert out.returncode == 0, out.stderr
    last = [l for l in out.stdout.splitlines() if "=" in l][-1]
    return dict(kv.split("=", 1) for kv in last.split())


# Path -> the jobs that must be true (subset assertion: extra true is
# fail-open and allowed, missing true is an under-trigger bug). `all` means
# every job true; `none` means every job false.
CASES = {
    # compositor side
    "crates/scoot/src/compositor/mod.rs": {"scoot"},
    "crates/scoot-core/src/lib.rs": {"scoot", "scootbg", "scootbar", "portal"},
    "crates/scoot-ipc/src/socket.rs": {"scoot", "scootbg", "scootbar", "portal"},
    "crates/scootctl/src/main.rs": {"scoot"},
    "crates/scoot-look/src/schema.rs": {"scoot", "scootbar", "scootlaunch", "scootnotify", "look", "lab"},
    "crates/scoot-rt/src/lib.rs": {"scoot", "scootbar", "scootlaunch", "scootnotify",
                                   "scootgreet", "portal"},
    "crates/scoot-dbus/src/conn.rs": {"scoot", "scootbar", "scootlaunch", "scootnotify", "portal"},
    "crates/scootui/src/canvas.rs": {"scoot", "scootbar", "scootlaunch", "scootnotify", "scootlock"},
    "crates/scootbg-mem/src/lib.rs": {"scoot", "scootbg", "scootbar", "scootlaunch", "scootnotify", "portal"},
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
    "crates/scootlock/src/main.rs": {"scootlock"},
    "crates/scoot-globalshortcuts-portal/src/main.rs": {"portal"},
    "crates/scootbar/Cargo.toml": {"scoot", "scootbar"},
    "crates/scootui/Cargo.toml": {"scoot", "scootbar", "scootlaunch", "scootnotify"},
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
    "README.md": set(),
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
    "crates/scootbar/default-bar.toml": {"scootbg", "scootlaunch", "scootnotify", "scootgreet",
                                         "portal", "look", "release_config",
                                         "session"},
    "docs/examples/afterglow/notify.toml": {"scoot", "scootbg", "scootbar",
                                         "scootlaunch", "scootnotify", "scootgreet", "portal", "look",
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
