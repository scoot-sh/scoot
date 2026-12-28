#!/usr/bin/env python3
"""Fail when ci.yml's classify job skips a job a change can affect.

Nothing here is a hand-kept job list:

- Jobs come from ci.yml. A job's crates are the `-p`/`--package` arguments
  of its cargo commands; its gate is the `changes` outputs its job-level
  `if:` names. A crate change must run every job whose crates are that
  crate or depend on it (`cargo metadata --no-deps`, or the manifests when
  cargo is absent). Dev-dependencies count only for crates whose tests the
  job compiles, as cargo builds them. `scripts/clippy-features PKG...`
  lints the crates it names, tests included (not with --list or --names,
  which build nothing), and a change to the script must run every job that
  calls it. A cargo command that names no crate
  fails unless UNATTRIBUTED gives the reason.
- The classify variables come from the `changes` job's `outputs:` block.
- A crate's reads from outside its own directory come from its Rust
  source: `include_str!`, `include_bytes!` and `#[path]` with a relative
  path, `env!("CARGO_MANIFEST_DIR")` followed by literal `concat!` or
  `.join("...")` segments, and, in a file that names CARGO_MANIFEST_DIR,
  any string literal with a `/` that names an existing path from the crate
  dir or the repo root (a root joined later, a `format!`, a list of paths).
  A read in a test file must run the jobs that test the crate; any other
  read must run every job that builds it.
- What Blood's sources (blood/, bar its bench/) name outside blood/, as
  "../looks", must run the blood job; what nix/blood*.nix take from outside,
  as ../resources/scoot-session, the jobs of their packages.

The real `case` block from ci.yml decides each probe path. Fail open
(unknown path => everything) stays; this script only checks that required
jobs are set, never that extra jobs are unset, so narrowing is a separate,
proven step (the NOT_RUN table in scripts/test_check_ci_filters.py).

Usage: scripts/check-ci-filters.py [repo-root]
Exit 1 on an under-trigger or a malformed gate.
"""
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from rust_source import mask_rust, matching_end

# (job, crate) pairs where a job builds a crate only as a fixture binary and
# ci.yml documents why a change to that crate alone need not run the job.
# A pair whose job no longer names the crate fails the check.
FIXTURE_EXEMPTIONS = {
    ("linux", "scootbg"): (
        "the smoke run's [wallpaper] section and the look suites run the built "
        "scootbg; a scootbg-only change runs scootbg-integration instead, whose "
        "tests/scoot_config.rs drives the same pair (see 'scripts/smoke-test.sh "
        "runs scootbg too' in ci.yml)"),
    ("linux-minimal", "scootbg"): "as linux: the smoke run's wallpaper daemon",
    ("linux", "scootbar"): (
        "the look-golden suite and `scoot look apply`'s bar check run the built "
        "bar in scoot's integration tests; a change to the bar, or to what only "
        "it builds on, runs scoot-goldens instead, which runs those tests after "
        "the same build (COVERED_BY)"),
    ("scoot-goldens", "scootbg"): "as linux: `scoot look apply` finds the built scootbg",
}

# Exempted (job, crate) pairs whose tests that use the crate run in another
# job: that job must name the crate, so a change to it runs that job, and
# test the crates the exempted job tests.
COVERED_BY = {
    ("linux", "scootbar"): "scoot-goldens",
}

# FIXTURE_EXEMPTIONS pairs no job covers; their reason there says what runs
# instead. Every other exemption must be in COVERED_BY, so a cover cannot
# be dropped without a reviewer seeing a pair move here.
UNCOVERED_EXEMPTIONS = {
    ("linux", "scootbg"),
    ("linux-minimal", "scootbg"),
    ("scoot-goldens", "scootbg"),
}

# A job whose work another job's contains: it builds no crate and tests no
# crate the other does not, so a change that runs the other job need not
# run it as well.
SUBSET_OF = {
    "scoot-goldens": "linux",
}

# (reading source, read path) pairs whose test CI never runs, with the
# environment variable the test needs and why. An entry fails as stale
# once the source no longer reads the path or the variable, or once a
# workflow, script, packaging, Nix or cargo config file names the variable.
READ_EXEMPTIONS = {
    ("crates/scootlock/tests/shots.rs", "addons/looks"): (
        "SCOOTLOCK_SHOTS",
        "the add-on look shots return early unless SCOOTLOCK_SHOTS names an "
        "output dir, and CI never sets it"),
}

# Crate files that read the workspace's Cargo.lock, each with why it reads
# only what its own crate reaches there. A lock change runs a crate's jobs
# only when it touches that crate's locked closure (scripts/ci-lock-packages),
# so such a read is probed as the crate's manifest, which the lock rule
# swaps in for it; any other reader is probed as Cargo.lock, which alone
# starts only nix-check.
LOCK_READERS = {
    "crates/scootbg/src/image/fuzz/tests.rs": (
        "compares the fuzz crate's lock with what scootbg reaches in the "
        "workspace's (reachable(.., \"scootbg\")), nothing outside that closure"),
}

# Inputs no Rust scan sees: files read at runtime or by non-crate tooling.
# (path, the classify variable that must be true for it)
HAND_PROBES = (
    # The programs in Blood and what builds them: no crate or cargo command
    # leads to them.
    ("blood/scoot/main.blood", "blood"),
    ("blood/scoot/server_tests.blood", "blood"),
    ("blood/scootpam/converse.c", "blood"),
    ("blood/package.lock", "blood"),
    ("blood/workspace.blood", "blood"),
    ("nix/blood.nix", "blood"),
    ("nix/blood-apps.nix", "blood"),
    ("nix/blood-apps.nix", "blood_ship"),
    ("nix/blood-vm-test.nix", "blood_ship"),
    ("nix/blood-distro.nix", "blood_ship"),
    ("nix/blood-portable-cc.nix", "blood_ship"),
    ("nix/blood-rust-packages.nix", "blood_ship"),
    ("nix/blood-upgrade-check.nix", "blood_ship"),
    ("blood/link.sh", "blood_ship"),
    ("blood/order/scoot.txt", "blood_ship"),
    ("blood/licenses/LICENSE", "blood_ship"),
    ("scripts/update-blood", "blood"),
    ("scripts/test_update_blood.py", "blood"),
    ("scripts/blood-fresh", "blood"),
    ("scripts/blood-test", "blood"),
    ("scripts/test_blood_test.sh", "blood"),
    ("scripts/blood-build", "blood"),
    ("scripts/test_blood_build.sh", "blood"),
    ("scripts/blood-trim", "blood"),
    ("scripts/test_blood_trim.sh", "blood"),
    ("scripts/bloodtest-audit", "blood"),
    ("bloodtest.rules", "blood"),
    ("scripts/promo-shots.sh", "promo"),
    ("scripts/test_promo_shots.py", "promo"),
    ("scripts/promo-nixos.sh", "promo"),
    ("scripts/test_promo_nixos.py", "promo"),
    (".github/workflows/promo.yml", "promo"),
    # nix/promo.nix reads it too, in the nix-check job's flake check.
    ("scripts/promo-packages", "promo"),
    ("scripts/promo-packages", "scoot"),
    # nix/docs-site.nix reads the add-on looks' credits for the site.
    ("addons/looks/evergreen/credits.json", "docs_site"),
)

# The unsafe gate's mutation tests run in UNSAFE_GATE_JOB, beside the
# scootgreet job, when that job runs and the classify step sets
# UNSAFE_GATE_VARIABLE; a pull request or queue group that sets it false
# skips them. They build copies of their inputs and read nothing
# else: the gate and the test file, scootgreet and the crates the test
# file's BUILDS_ON names, and the root manifest and lock, in the dev shell's
# toolchain (LINT_INPUTS) and ci.yml's environment. Each of those files must
# set the variable, and BUILDS_ON must hold every workspace crate the copy
# needs to build (scootgreet's dependencies and dev-dependencies, theirs,
# transitively), so a new one cannot leave a crate unprobed. Cargo.lock is
# probed as the classify step's lock rule handles it: it stands in the
# manifests of the crates whose locked graph a change reaches, and a change
# that reaches none of these crates leaves their build as it was.
UNSAFE_GATE_VARIABLE = "unsafe_gate_tests"
UNSAFE_GATE_OUTPUT = "unsafe-gate-tests"
UNSAFE_GATE_CRATE = "scootgreet"
UNSAFE_GATE_SCRIPT = "scripts/check-scootgreet-unsafe"
UNSAFE_GATE_TESTS = "scripts/test_check_scootgreet_unsafe.py"
# The only job that runs the tests, and its if: the scootgreet job's
# condition and the output, each skipping only on an explicit `false`, so an
# empty output from a failed changes job runs them.
UNSAFE_GATE_JOB = "scootgreet-unsafe-gate"
UNSAFE_GATE_IF = ("${{ !cancelled() && needs.changes.outputs.scootgreet != 'false' && "
                  "needs.changes.outputs." + UNSAFE_GATE_OUTPUT + " != 'false' }}")

# Cargo commands that name no crate, each with why that is safe.
UNATTRIBUTED = (
    (r"cargo fmt --all\b",
     "formatting every crate; a crate change that skips linux runs workspace-lint, "
     "with linux's line (checked: workspace lints)"),
    (r"cargo clippy --workspace\b",
     "linting every crate; a crate change that skips linux runs workspace-lint, "
     "with linux's line (checked: workspace lints)"),
    (r"--manifest-path\s+\S*fuzz/Cargo\.toml|\bcargo fuzz\b",
     "a fuzz crate lives inside its crate's directory and runs with its job"),
)

SKIP_DIRS = {"target", "node_modules", ".git", "__pycache__"}


# --- workspace -------------------------------------------------------------
def workspace(root):
    """({crate dir name: package}, {package: normal and build deps},
    {package: dev deps}), workspace crates only."""
    dir_to_pkg = {}
    for manifest in sorted(root.glob("crates/*/Cargo.toml")):
        m = re.search(r'(?m)^name\s*=\s*"([^"]+)"', manifest.read_text())
        if m:
            dir_to_pkg[manifest.parent.name] = m.group(1)
    return (dir_to_pkg, *_dependency_graph(root, set(dir_to_pkg.values())))


def _dependency_graph(root, packages):
    # Every job runs on Linux, so cfg(linux) edges count too.
    try:
        meta = json.loads(subprocess.run(
            ["cargo", "metadata", "--no-deps", "--format-version", "1"],
            cwd=str(root), check=True, capture_output=True, text=True).stdout)
        normal, dev = {}, {}
        for p in meta["packages"]:
            if p["name"] in packages:
                deps = [d for d in p["dependencies"] if d["name"] in packages]
                normal[p["name"]] = {d["name"] for d in deps if d.get("kind") != "dev"}
                dev[p["name"]] = {d["name"] for d in deps if d.get("kind") == "dev"}
        if set(normal) == packages:
            return normal, dev
    except Exception:
        pass
    # No cargo, or a tree cargo cannot read: parse the manifests. Target
    # tables ignore cfg, which only adds runs.
    try:
        import tomllib
    except ImportError:
        import tomli as tomllib  # type: ignore
    normal, dev = {}, {}
    for manifest in sorted(root.glob("crates/*/Cargo.toml")):
        data = tomllib.loads(manifest.read_text())
        name = data.get("package", {}).get("name")
        if name not in packages:
            continue
        tables = [data] + [t for t in (data.get("target") or {}).values() if isinstance(t, dict)]
        normal[name], dev[name] = set(), set()
        for table in tables:
            for section in ("dependencies", "build-dependencies"):
                normal[name] |= {d for d in (table.get(section) or {}) if d in packages}
            dev[name] |= {d for d in (table.get("dev-dependencies") or {}) if d in packages}
    return normal, dev


def closure(primary, graph, tested=(), dev=None):
    """primary and everything it builds: the dev-deps of the crates in
    tested (cargo builds those only for a crate whose tests it compiles),
    then normal and build deps, transitively."""
    seen = set(primary)
    for crate in tested:
        seen |= (dev or {}).get(crate, set())
    todo = list(seen)
    while todo:
        for dep in graph.get(todo.pop(), ()):
            if dep not in seen:
                seen.add(dep)
                todo.append(dep)
    return seen


# --- ci.yml ----------------------------------------------------------------
def jobs(ci_yml):
    """{job id: its text}, in file order."""
    body = ci_yml.split("\njobs:\n", 1)[1]
    parts = re.split(r"(?m)^  ([\w-]+):[ \t]*(?:#.*)?\n", body)
    return dict(zip(parts[1::2], parts[2::2]))


def classify_outputs(ci_yml):
    """{changes output: classify variable}, from the changes job."""
    m = re.search(r"(?m)^    outputs:\n((?:      [\w-]+: .*\n)+)", jobs(ci_yml).get("changes", ""))
    if not m:
        raise SystemExit("::error title=changes outputs not found::cannot read the changes job's outputs")
    return dict(re.findall(
        r"(?m)^      ([\w-]+): \$\{\{ steps\.classify\.outputs\.(\w+) \}\}$", m.group(1)))


def case_body(ci_yml):
    m = re.search(r"while IFS= read -r path; do\n(.*?)\n\s*done <<<", ci_yml, re.DOTALL)
    if not m:
        raise SystemExit("::error title=classify block not found::cannot locate the case block in ci.yml")
    return m.group(1)


def job_if(job_text):
    m = re.search(r"(?m)^    if: (.+)$", job_text)
    return m.group(1) if m else None


_OUTPUT = r"needs\.changes\.outputs\.[\w-]+ != 'false'"
# `${{ !cancelled() && X }}`, X one output test or a parenthesised `||` of
# them: an event test or always() beside the outputs would run a cargo job
# when nothing it builds changed.
GATED_IF = re.compile(
    r"\$\{\{ !cancelled\(\) && "
    rf"({_OUTPUT}|\({_OUTPUT}(?: \|\| {_OUTPUT})+\))"
    r" \}\}")

_CARGO = re.compile(r"\bcargo\b|ci-cargo-test|scripts/clippy-features")
# commands that compile a crate's tests: its test files' reads matter there
_TESTS = re.compile(r"\bcargo\s+(?:nextest|test|clippy)\b|ci-cargo-test|scripts/clippy-features")
_PKG_ARG = re.compile(r"""(?:^|\s)(?:-p|--package)(?:\s+|=)["']?([\w-]+)(?![\w$-])""")
CLIPPY_FEATURES = "scripts/clippy-features"
# a call of the feature-matrix script with its words up to a shell
# operator or a comment (a case pattern, `scripts/clippy-features)`, has none)
_CLIPPY_FEATURES_RUN = re.compile(
    r"(?:^|[\s;&|(])(?:\./)?scripts/clippy-features((?:[ \t]+[^\s;&|)#][^\s;&|)]*)+)")
# A `#` comment after code. One with a quote in it is left in, since the
# `#` may be inside a string that code follows: `run "a # b" VAR=1`.
_TRAILING_COMMENT = re.compile(r"""\s#[^"']*$""")


# a command that builds, checks, lints or tests (not a step name or a path)
_COMMAND = re.compile(
    r"\bcargo\s+(?:build|check|clippy|test|nextest|fmt|fuzz|run|bench|doc)\b|ci-cargo-test")


def _clippy_features_runs(code):
    """[[argument, ...]] of each lint run of scripts/clippy-features in code."""
    runs = []
    for m in _CLIPPY_FEATURES_RUN.finditer(_TRAILING_COMMENT.sub("", code)):
        args = m.group(1).split()
        if "--list" not in args and "--names" not in args:
            runs.append(args)
    return runs


def _is_command(code):
    """Whether code builds, checks, lints or tests."""
    return bool(_COMMAND.search(code) or _clippy_features_runs(code))


def named_packages(code):
    """The crates a command names: -p/--package, or clippy-features' words."""
    named = _PKG_ARG.findall(code)
    for args in _clippy_features_runs(code):
        named += [a for a in args if re.fullmatch(r"[\w-]+", a)]
    return named


def _lines(job_text):
    """The job's non-comment lines, backslash-continued lines joined."""
    out, held = [], ""
    for line in job_text.splitlines():
        if line.lstrip().startswith("#"):
            continue
        if line.rstrip().endswith("\\"):
            held += line.rstrip()[:-1] + " "
            continue
        out.append(held + line)
        held = ""
    return out + ([held] if held else [])


def job_packages(job_text, packages, tested_only=False):
    """Workspace crates a job's cargo commands name with -p/--package; with
    tested_only, just those it compiles tests for (not `cargo build`)."""
    found = set()
    for line in _lines(job_text):
        if not _CARGO.search(line):
            continue
        if tested_only and not _TESTS.search(line):
            continue
        found |= {p for p in named_packages(line) if p in packages}
    return found


def runs_cargo(job_text):
    """Whether any command in the job builds, checks, lints or tests."""
    return any(_is_command(line) and not line.strip().startswith("- name:")
               for line in _lines(job_text))


def _names_variable(root, variable):
    """Files that could set variable for CI: any non-comment mention of the
    name (`VAR=`, `export VAR`, `--set-env VAR`, `os.environ["VAR"]`, a
    `[env]` key) in .github, scripts, packaging, nix, .cargo and .config, or
    in a root *.nix file. Nothing there reads these variables, so a mention
    is taken as a setting, echoed text included: `echo "VAR=x"` sets VAR
    when a line further on sends it to $GITHUB_ENV. Missed: a setting after
    an unquoted `#` that starts no comment, in a heredoc (`A=x # y VAR=1`)
    or an expansion (`x=${y/ #/} VAR=1`). Binary files are skipped, and so
    are this check and its tests, which plant such mentions on purpose."""
    pattern = re.compile(rf"(?<![A-Za-z0-9_]){re.escape(variable)}(?![A-Za-z0-9_])")
    tops = [root / d for d in (".github", "scripts", "packaging", "nix", ".cargo", ".config")]
    files = [p for top in tops if top.is_dir() for p in _walk(top)]
    files += sorted(p for p in root.glob("*.nix") if p.is_file())
    hits = []
    for path in files:
        if path.name in ("check-ci-filters.py", "test_check_ci_filters.py"):
            continue
        try:
            data = path.read_bytes()
        except OSError:
            continue
        if b"\0" in data:
            continue
        for line in data.decode(errors="replace").splitlines():
            if not line.lstrip().startswith("#") and pattern.search(_TRAILING_COMMENT.sub("", line)):
                hits.append(path.relative_to(root).as_posix())
                break
    return hits


def unattributed(job_text, packages):
    """Cargo commands that name no workspace crate and UNATTRIBUTED does
    not explain (`-p $PKG`, a new `--workspace`)."""
    bad = []
    for line in _lines(job_text):
        if line.strip().startswith("- name:"):
            continue
        for code in re.split(r"&&|\|\||;|\|", line):
            code = code.strip()
            if not _is_command(code) or any(p in packages for p in named_packages(code)):
                continue
            if not any(re.search(pattern, code) for pattern, _why in UNATTRIBUTED):
                bad.append(code)
    return bad


# --- workspace lints ---------------------------------------------------------
# linux's `cargo clippy --workspace` and `cargo fmt --all` lint every crate, and
# cargo unifies features across the workspace, so no per-crate lint stands
# in for them (a feature another crate turns on can add an impl that makes a
# call ambiguous). A crate change that skips linux runs workspace-lint, by
# the classify rule below: every crate file is under crates/, so each crate
# change runs one or the other. The check pins the rule, linux's gate it
# reads, and workspace-lint's lint lines, which must be linux's word for
# word and in the same shell.
_WORKSPACE_CLIPPY = re.compile(r"\bcargo\s+clippy\b[^|;&]*\s--workspace\b")
_WORKSPACE_FMT = re.compile(r"\bcargo\s+fmt\b[^|;&]*\s--all\b")
LINUX_JOB = "linux"
WORKSPACE_LINT_JOB = "workspace-lint"
# What else linux's lints read, outside crates/: the workspace manifest,
# cargo, rustfmt and clippy config, and the toolchain (the dev shell and
# what pins it). A change to one must run linux itself. (Cargo.lock is not
# here: the lock rule swaps it for the manifests it reaches, under crates/.)
LINT_INPUTS = (
    "Cargo.toml", ".cargo/config.toml", "rustfmt.toml", ".rustfmt.toml", "clippy.toml",
    ".clippy.toml", "rust-toolchain", "rust-toolchain.toml", "flake.nix", "flake.lock",
    "nix/dev-shell.nix", "vm/compositor-deps.nix",
)
WORKSPACE_LINT_RULE = (
    "workspace_lint=false",
    "if [ \"$scoot\" != true ] && grep -q '^crates/' <<<\"${changed:-}\"; then",
    "workspace_lint=true",
    "fi",
)


# The job-level settings a step's commands run under, which must match too.
LINT_JOB_KEYS = ("runs-on", "container", "env", "defaults")


def _keyed(lines, indent):
    """{key: value} for the YAML mapping whose keys sit at indent: a block
    value (env:, run: |) as its stripped nested lines, comments dropped."""
    out, key = {}, None
    for line in lines:
        body = line.strip()
        if not body or body.startswith("#"):
            continue
        depth = len(line) - len(line.lstrip())
        if depth == indent and re.match(r"[\w-]+:", body):
            key, _, value = body.partition(":")
            out[key] = [value.strip()] if value.strip() not in ("", "|", ">") else []
        elif depth > indent and key is not None:
            out[key].append(body)
    return {k: tuple(v) for k, v in out.items()}


def job_settings(job_text):
    """{key: value} of the job's LINT_JOB_KEYS."""
    head = job_text.split("\n    steps:\n", 1)[0].splitlines()
    keyed = _keyed(head, 4)
    return {k: keyed.get(k) for k in LINT_JOB_KEYS}


def job_steps(job_text):
    """Each step of the job as {key: value}; run as its lines."""
    steps, current = [], None
    for line in job_text.split("\n    steps:\n", 1)[-1].splitlines():
        if re.match(r"      - ", line):
            current = ["        " + line[8:]]
            steps.append(current)
        elif current is not None:
            current.append(line)
    return [_keyed(step, 8) for step in steps]


def lint_steps(job_text):
    """[(command, settings, run lines up to the command)] for each
    workspace-wide fmt or clippy line of the job. settings is every key of
    its step but name and run (shell, env, if, continue-on-error, ...)."""
    out = []
    for step in job_steps(job_text):
        run = tuple(" ".join(line.split()) for line in _lines("\n".join(step.get("run", ()))))
        settings = tuple(sorted((k, v) for k, v in step.items() if k not in ("name", "run")))
        for i, command in enumerate(run):
            if _WORKSPACE_CLIPPY.search(command) or _WORKSPACE_FMT.search(command):
                out.append((command, settings, run[:i + 1]))
    return out

# --- crate reads from outside the crate -------------------------------------
_REL_TO_FILE = re.compile(
    r'include_(?:str|bytes)!\(\s*"([^"]+)"\s*\)|#\[path\s*=\s*"([^"]+)"\]')
_MANIFEST_DIR = re.compile(r'env!\(\s*"CARGO_MANIFEST_DIR"\s*\)')
# after env!(...): `, "lit"` (concat!), a closing paren, or `.join("lit")`
_SEGMENT = re.compile(r'\s*(?:,\s*"([^"]*)"|\)|\.join\(\s*"([^"]*)"\s*\))')
_LITERAL = re.compile(r'"((?:[^"\\\n]|\\.)*)"')


def _literal_paths(text, root, crate_dir):
    """In a file that builds paths on CARGO_MANIFEST_DIR, every string
    literal with a `/` naming an existing path from the crate dir or the
    repo root: a root joined later, a `format!("{}/../..")`, a list."""
    found = []  # (path, offset)
    for m in _LITERAL.finditer(text):
        lit = m.group(1)
        if lit.startswith("{}"):
            lit = lit[2:]
        lit = lit.split("{", 1)[0]
        if "/" not in lit.strip("/") or not re.fullmatch(r"[\w./-]+", lit):
            continue
        rel = lit.lstrip("/")
        for base in (crate_dir, root):
            path = Path(os.path.normpath(base / rel))
            if root in path.parents and os.path.lexists(path):
                found.append((path, m.start()))
    return found


_TEST_MOD = re.compile(r"#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{")


def _test_spans(text):
    """[(start, end)] of each inline `#[cfg(test)] mod name { ... }`, read
    outside comments, strings and char literals."""
    code = mask_rust(text)
    return [(m.start(), matching_end(code, m.end(), "{", "}")) for m in _TEST_MOD.finditer(code)]


def _reads_variable(text, variable):
    """Whether Rust code reads the variable with `var` or `var_os`."""
    return bool(re.search(rf'\bvar(?:_os)?\(\s*"{re.escape(variable)}"\s*\)',
                          mask_rust(text, literals=False)))


def _is_test_file(rel):
    """rel is relative to the crate dir."""
    parts = rel.parts
    return ("tests" in parts[:-1] or "benches" in parts[:-1]
            or parts[-1] == "tests.rs" or parts[-1].endswith("_tests.rs"))


def _walk(top, suffix=""):
    for dirpath, dirnames, filenames in os.walk(top, followlinks=True):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        for f in sorted(filenames):
            if f.endswith(suffix):
                yield Path(dirpath, f)


def _reads(root, crate_dir):
    """[(source, read path, is_test)] for every relative read in crate_dir's
    Rust source, both paths lexical (symlinks kept) and absolute. A read that
    does not exist is cut back to its nearest existing ancestor. A read is a
    test read in a test file or inside an inline `#[cfg(test)] mod`."""
    reads = []
    for src in _walk(crate_dir, ".rs"):
        text = src.read_text(errors="replace")
        found = [(src.parent / (m.group(1) or m.group(2)), m.start())
                 for m in _REL_TO_FILE.finditer(text)]
        for m in _MANIFEST_DIR.finditer(text):
            segments, pos = [], m.end()
            while (s := _SEGMENT.match(text, pos)):
                lit = s.group(1) if s.group(1) is not None else s.group(2)
                if lit is not None:
                    if not re.fullmatch(r"[\w./-]*", lit):
                        break
                    segments.append(lit.lstrip("/"))
                pos = s.end()
            if segments:
                found.append((crate_dir.joinpath(*segments), m.start()))
        if _MANIFEST_DIR.search(text):
            found += _literal_paths(text, root, crate_dir)
        test_file = _is_test_file(src.relative_to(crate_dir))
        spans = [] if test_file else _test_spans(text)
        for target, offset in found:
            path = Path(os.path.normpath(target))
            while not os.path.lexists(path) and root in path.parents:
                path = path.parent
            if root in path.parents:
                in_test = test_file or any(a <= offset < b for a, b in spans)
                reads.append((src, path, in_test))
    return reads


def crate_reads(root, crate_dir):
    """[(source, read path, is_test)] for reads that leave crate_dir, both
    relative to root. A read of the whole repo or of crates/ (a base that a
    later, dynamic join extends) is not modelled."""
    root = Path(os.path.normpath(root))
    crate_dir = Path(os.path.normpath(crate_dir))
    return [(src.relative_to(root), path.relative_to(root), is_test)
            for src, path, is_test in _reads(root, crate_dir)
            if path != root / "crates" and path != crate_dir and crate_dir not in path.parents]


def crate_files(root, crate_dir):
    """The crate's files as probe paths. Markdown runs nothing by design
    (the `*.md` arm), so it is left out unless the crate's own code reads it."""
    root = Path(os.path.normpath(root))
    crate_dir = Path(os.path.normpath(crate_dir))
    read = {path for _s, path, _t in _reads(root, crate_dir)}
    return [_under(root, crate_dir, p) for p in _walk(crate_dir)
            if p.suffix != ".md" or Path(os.path.normpath(p)) in read]


def _under(root, top, path):
    """path, which _walk(top) yielded, relative to root: string slicing, as
    Path.relative_to costs most of a check over thousands of files."""
    return top.relative_to(root).as_posix() + str(path)[len(str(top)):]


def expand(root, rel):
    """A read path as probe paths: the file, or every file under the dir."""
    full = root / rel
    if not full.is_dir():
        return [rel.as_posix()]
    return [_under(root, full, p) for p in _walk(full)]


# --- nix-check: what the flake check builds and reads ------------------------
NIX_JOB = "nix-check"
# The packages a check names: `self.packages.${system}.name`, or
# `inherit (self.packages.${system}) name ...;`.
_FLAKE_PACKAGE = re.compile(r"self\.packages\.\$\{[^}]*\}\.([\w-]+)")
_FLAKE_INHERIT = re.compile(r"inherit\s*\(\s*self\.packages\.\$\{[^}]*\}\s*\)\s*([\w\s-]+);")
_FLAKE_OUTPUT = re.compile(r"(?m)^ {6}[A-Za-z][\w.-]* =")
# The fuzz crates flake.nix's `src` leaves out of every package build.
_FLAKE_SRC_OUT = re.compile(r"\./(crates/[\w-]+/fuzz)\b")
# A path literal in Nix code (./x, ../x).
_NIX_PATH = re.compile(r"(?<![\w/.-])(\.\.?/[\w./+-]+)")
# Nix files nix-check only evaluates, never builds: the docs site's package,
# which the docs-site job builds (`nix build .#docs-site`), and the programs in
# Blood, which the blood-packages job builds (`nix build .#scoot-blood-all`). Their path
# literals include what the bundle leaves out (lab/tests/, lab/scripts/),
# so they name no read; the lab and site arms own those paths.
NIX_BUILT_ELSEWHERE = {
    "nix/design-lab.nix": "docs-site",
    "nix/docs-site.nix": "docs-site",
    "nix/blood-apps.nix": "blood-packages",
    # Nothing in `nix flake check` names it: the blood-distro job builds it.
    "nix/blood-distro.nix": "blood-distro",
    # A check of aarch64-darwin alone, which no job builds: it is run by hand on
    # a Mac (blood/PACKAGE.md, "On a Mac").
    "nix/scoot-client-check.nix": None,
    "nix/blood-rust-packages.nix": "blood-distro",
    "nix/blood-upgrade-check.nix": "blood-distro",
}


def flake_output(text, name):
    """The text of flake.nix's top-level output `name`."""
    m = re.search(rf"(?m)^ {{6}}{re.escape(name)} =", text)
    if not m:
        return ""
    end = _FLAKE_OUTPUT.search(text, m.end())
    return text[m.start():end.start() if end else len(text)]


def flake_check_packages(text):
    """The flake packages `nix flake check` builds: those its checks name.
    (crane builds them with doCheck = false: no tests, so no dev-deps.)"""
    block = flake_output(text, "checks")
    names = set(_FLAKE_PACKAGE.findall(block))
    for group in _FLAKE_INHERIT.findall(block):
        names |= set(group.split())
    return names


def flake_manifests(root, text):
    """Every Cargo.toml in the packages' `src`: crane's dependency build is
    workspace-wide on Linux and reads them all, and cargo loads every
    member's to build any one package."""
    out = {d for d in _FLAKE_SRC_OUT.findall(flake_output(text, "packages"))}
    return [p.relative_to(root).as_posix() for p in _walk(root / "crates")
            if p.name == "Cargo.toml"
            and not any(p.relative_to(root).as_posix().startswith(o + "/") for o in out)]


def nix_reads(root):
    """[(nix file, repo path)] for each path literal outside a comment in
    flake.nix and nix/**.nix that names a file or dir in the repo. flake.nix's
    `./crates` is the packages' source, which flake_check_packages and
    flake_manifests model, and the readers in NIX_BUILT_ELSEWHERE are left
    to their own job. So are the fuzz crates flake.nix leaves out of it."""
    flake = root / "flake.nix"
    left_out = set(_FLAKE_SRC_OUT.findall(flake.read_text())) if flake.is_file() else set()
    reads = []
    for f in [flake, *_walk(root / "nix", ".nix")]:
        rel = f.relative_to(root).as_posix()
        if not f.is_file() or rel in NIX_BUILT_ELSEWHERE:
            continue
        for line in f.read_text().splitlines():
            if line.lstrip().startswith("#"):
                continue
            for lit in _NIX_PATH.findall(line.split(" #", 1)[0]):
                target = os.path.normpath(os.path.join(os.path.dirname(rel), lit))
                if (target in (".", "..", "crates") or target.startswith("../")
                        or (rel == "flake.nix" and target in left_out)):
                    continue
                if (root / target).exists():
                    reads.append((rel, target))
    return reads


# --- the lab: what its sources and tests read outside lab/ -------------------
LAB_JOB = "lab"
LAB_DIRS = ("lab/src", "lab/tests", "lab/scripts")
_JS_SUFFIXES = (".ts", ".mts", ".vue", ".js", ".mjs", ".cjs")
# A relative path in a JS/TS string: an import, a glob, `new URL(…,
# import.meta.url)`, `resolve(__dirname, …)`; all resolve from the file's dir.
_JS_RELATIVE = re.compile(r"""(["'\x60])((?:\.\./)+[^"'\x60\s]*)\1""")
_JS_STRING = re.compile(r"""["'\x60]([^"'\x60\n]+)["'\x60]""")
_PLACEHOLDER = re.compile(r"\$\{[^}]*\}")


def _glob_regex(pattern):
    """A vite/fast-glob pattern as a regex over repo paths: * stays inside
    one segment, ** crosses them, {a,b} and [..] as in the shell. It names
    files, as vite's globs do."""
    out, i = "", 0
    while i < len(pattern):
        c = pattern[i]
        if pattern.startswith("**", i):
            out, i = out + ".*", i + 2
        elif c == "*":
            out, i = out + "[^/]*", i + 1
        elif c == "{":
            j = pattern.index("}", i)
            out, i = out + "(?:" + "|".join(map(re.escape, pattern[i + 1:j].split(","))) + ")", j + 1
        elif c == "[":
            j = pattern.index("]", i)
            out, i = out + pattern[i:j + 1], j + 1
        else:
            out, i = out + re.escape(c), i + 1
    return re.compile(out)


def _glob(root, pattern):
    """Repo files the pattern names (a dir names every file under it)."""
    static = re.split(r"[*{\[]", pattern, maxsplit=1)[0].rsplit("/", 1)[0]
    top = root / static
    if not re.search(r"[*{\[]", pattern):
        return expand(root, Path(pattern)) if (root / pattern).exists() else []
    if not top.is_dir():
        return []
    regex = _glob_regex(pattern)
    return [rel for p in _walk(top) if regex.fullmatch(rel := p.relative_to(root).as_posix())]


def lab_reads(root):
    """({(lab file, repo path)}, [error]): every repo path outside lab/ a
    lab source, test or script names with a relative string. A `${x}` part
    is each string literal in the same file filled in for it when it is the
    only one, else a wildcard; a computed path that names no file is an
    error, so a reader this cannot see is never silently dropped."""
    reads, errors = set(), []
    for top in LAB_DIRS:
        for f in _walk(root / top):
            if not f.name.endswith(_JS_SUFFIXES):
                continue
            rel_f = f.relative_to(root).as_posix()
            here = os.path.dirname(rel_f)
            text = f.read_text(errors="replace")
            strings = None
            for m in _JS_RELATIVE.finditer(text):
                lit = m.group(2)
                # A subscript, examples[`../x/${dir}`], looks up a key in a
                # map a glob filled; the glob is the read.
                if m.start() and text[m.start() - 1] == "[":
                    continue
                # The one place that opens a program's source: its callers
                # name the file (below).
                if rel_f == "lab/tests/native.ts":
                    continue
                pattern = os.path.normpath(os.path.join(here, _PLACEHOLDER.sub("*", lit)))
                # The repo root is a base a later join extends (as in crate_reads).
                if pattern.startswith(("..", "lab/")) or pattern in ("lab", "."):
                    continue
                parts = _PLACEHOLDER.split(lit)
                found = set() if len(parts) == 2 else set(_glob(root, pattern))
                if len(parts) == 2:
                    strings = strings if strings is not None else set(_JS_STRING.findall(text))
                    for s in strings:
                        cand = os.path.normpath(os.path.join(here, parts[0] + s + parts[1]))
                        if not cand.startswith("..") and (root / cand).is_file():
                            found.add(cand)
                if not found and _PLACEHOLDER.search(lit):
                    errors.append(f"unread lab path: {rel_f} reads {lit!r}, which names no file "
                                  "check-ci-filters.py can find; name the files it reads literally")
                reads |= {(rel_f, p) for p in found}
            # A program's source, which lab/tests/native.ts reads by its path
            # under blood/.
            reads |= {(rel_f, "blood/" + s) for s in _JS_STRING.findall(text)
                      if s.endswith(".blood") and (root / "blood" / s).is_file()}
    return reads, errors


# --- the programs in Blood ----------------------------------------------------
# `blood test` runs in blood/, so there a test finds what lies beside it as
# "../looks", also inside a string's ${...}.
_BLOOD_PATH = re.compile(r'"(\.\./[\w./-]+)')


def blood_reads(root):
    """[(source, repo path)] that Blood's sources name outside blood/ and
    that is there. Not bench/: the blood job runs no scene of it."""
    reads = []
    for src in _walk(root / "blood", ".blood"):
        rel_src = src.relative_to(root).as_posix()
        if rel_src.startswith("blood/bench/"):
            continue
        for lit in _BLOOD_PATH.findall(src.read_text(errors="replace")):
            rel = os.path.normpath(os.path.join("blood", lit))
            if not rel.startswith(("..", "blood/")) and rel not in (".", "blood") and (root / rel).exists():
                reads.append((rel_src, rel))
    return reads


# What their packages, and the machine that tries them, are made of beside blood/.
_NIX_FOLDER = re.compile(r"(?m)^\s*(\w+) = (\.\./[\w./-]+);")
_NIX_NO_DOCUMENTS = re.compile(r'fileFilter \(\w+: !\w+\.hasExt "md"\) (\.\./[\w./-]+)')


def blood_package_reads(root):
    """[(nix file, repo path)] that nix/blood*.nix take from outside nix/ and
    blood/. A folder with a name (`resources = ../resources;`) counts by what is
    taken from it, unless the name is used alone. A fileset says how it leaves
    the documents out, and its `root = ../.` is no read. Not the checks
    (*-tests.nix), which nix-check evaluates."""
    reads = []
    for f in sorted(root.glob("nix/blood*.nix")):
        if f.stem.endswith("-tests"):
            continue
        rel = f.relative_to(root).as_posix()
        text = "\n".join(line for line in f.read_text().splitlines() if not line.lstrip().startswith("#"))
        found = set(_NIX_PATH.findall(text))
        for name, folder in _NIX_FOLDER.findall(text):
            uses = re.findall(rf"(?<![\w./-]){name}(?![\w-])(?! =)(?:\}}(/[\w./-]+))?", text)
            if uses and all(uses):
                found = (found - {folder}) | {folder + use for use in uses}
        for lit in sorted(found):
            target = os.path.normpath(os.path.join("nix", lit))
            if target.startswith(("..", "blood", "nix")) or target == "." or not (root / target).exists():
                continue
            if lit in _NIX_NO_DOCUMENTS.findall(text):
                reads += [(rel, p) for p in expand(root, Path(target)) if not p.endswith(".md")]
            else:
                reads.append((rel, target))
    return reads


# --- simulate the classify block --------------------------------------------
# --- Cargo.lock ----------------------------------------------------------------
# The classify step does not pass Cargo.lock to the case block: it swaps it
# for the manifests scripts/ci-lock-packages lists (each probed as itself
# below) and sets nix_flake. So Cargo.lock alone is sure to start only
# what this rule sets, and run_classify answers that for it. The rule is
# pinned, word for word; when the script fails, Cargo.lock stays in the
# list and the catch-all runs everything, which runs no less.
LOCK = "Cargo.lock"
LOCK_RULE = (
    "if grep -qxF Cargo.lock <<<\"$changed\" && manifests=$(python3 scripts/ci-lock-packages \"$base\"); then",
    r"printf 'Cargo.lock reaches:\n%s\n' \"$manifests\"".replace('\\"', '"'),
    "changed=$(grep -vxF Cargo.lock <<<\"$changed\" || true)",
    r"changed=$(printf '%s\n%s\n' \"$changed\" \"$manifests\" | sed '/^$/d')".replace('\\"', '"'),
    "nix_flake=true",
    "fi",
)
LOCK_SETS = {line[:-len("=true")] for line in LOCK_RULE if re.fullmatch(r"\w+=true", line)}


def has_lines(ci_yml, rule):
    """Whether ci.yml holds the rule's lines in a row, indentation aside."""
    body = [line.strip() for line in ci_yml.splitlines()]
    return any(tuple(body[i:i + len(rule)]) == rule for i in range(len(body)))


def run_classify(ci_yml, paths):
    """{path: {variable: value}}: each path alone through the real case
    block, inside the same `while read` loop ci.yml runs it in; Cargo.lock
    as the classify step's lock rule handles it."""
    variables = list(dict.fromkeys(classify_outputs(ci_yml).values()))
    paths = list(dict.fromkeys(paths))
    lock = LOCK in paths
    if lock:
        paths.remove(LOCK)
    reset = "\n".join(f"{v}=false" for v in variables)
    show = " ".join(f"{v}=${v}" for v in variables)
    script = (
        "while IFS= read -r path; do\n" + reset + "\n" + case_body(ci_yml) + "\n"
        f'printf "%s\\t%s\\n" "$path" "{show}"\n'
        "done <<'SCOOT_PROBES'\n" + "\n".join(paths) + "\nSCOOT_PROBES\n")
    # From a file, not `bash -c`: one argument holds at most 128 KiB
    # (MAX_ARG_STRLEN), and the probe list outgrows that.
    with tempfile.NamedTemporaryFile("w", suffix=".sh") as f:
        f.write(script)
        f.flush()
        out = subprocess.run(["bash", f.name], capture_output=True, text=True)
    if out.returncode != 0:
        raise SystemExit(f"::error title=classify block failed::{out.stderr}")
    got = {}
    for line in out.stdout.splitlines():
        path, _, values = line.partition("\t")
        got[path] = dict(kv.split("=", 1) for kv in values.split())
    if lock:
        got[LOCK] = {v: "true" if v in LOCK_SETS else "false" for v in variables}
    return got


# --- the check -------------------------------------------------------------
def check(root, exemptions=None, read_exemptions=None, covered_by=None, subset_of=None,
          uncovered=None):
    """Every under-trigger and malformed gate, as messages; [] when clean."""
    root = Path(root)
    exemptions = FIXTURE_EXEMPTIONS if exemptions is None else exemptions
    covered_by = COVERED_BY if covered_by is None else covered_by
    subset_of = SUBSET_OF if subset_of is None else subset_of
    uncovered = UNCOVERED_EXEMPTIONS if uncovered is None else uncovered
    read_exemptions = READ_EXEMPTIONS if read_exemptions is None else read_exemptions
    ci_yml = (root / ".github/workflows/ci.yml").read_text()
    outputs = classify_outputs(ci_yml)
    dir_to_pkg, graph, dev = workspace(root)
    packages = set(dir_to_pkg.values())
    all_jobs = jobs(ci_yml)
    errors = []

    # Each cargo job: (gate variables, crates it tests, closure of all it
    # names: a binary it only builds is code it runs).
    table = {}
    for name, text in all_jobs.items():
        pkgs = job_packages(text, packages)
        for command in unattributed(text, packages):
            errors.append(f"unattributed: job {name} runs {command!r}, which names no workspace "
                          "crate; add -p, or a pattern and its reason to UNATTRIBUTED")
        if not pkgs and not runs_cargo(text):
            continue
        cond = job_if(text)
        if cond is None or not GATED_IF.fullmatch(cond):
            errors.append(
                f"bad gate: job {name} runs cargo ({sorted(pkgs) or 'no named crate'}) but its "
                f"if is {cond!r}, not `${{{{ !cancelled() && <changes outputs != 'false', "
                "||-joined> }}`")
            continue
        if not pkgs:
            continue
        gates = set()
        for out in re.findall(r"needs\.changes\.outputs\.([\w-]+)", cond):
            if out in outputs:
                gates.add(outputs[out])
            else:
                errors.append(f"unknown output: job {name} is gated on changes output {out!r}, "
                              f"which the changes job does not export")
        primary = {p for p in pkgs if (name, p) not in exemptions}
        tested = job_packages(text, packages, tested_only=True) & primary
        table[name] = (gates, tested, closure(primary, graph, tested, dev))
    # nix-check runs no cargo of its own, but `nix flake check` builds the
    # packages flake.nix's checks name: their crates and dependencies.
    flake = root / "flake.nix"
    flake_text = flake.read_text() if flake.is_file() else ""
    if NIX_JOB in all_jobs and flake_text:
        built = flake_check_packages(flake_text)
        if not built:
            errors.append("no flake packages: found none in flake.nix's checks, so "
                          "check-ci-filters.py cannot see what nix flake check builds")
        for pkg in sorted(built - packages):
            errors.append(f"unknown flake package: nix flake check builds {pkg!r}, which is no "
                          "workspace crate; teach check-ci-filters.py what it reads")
        cond = job_if(all_jobs[NIX_JOB]) or ""
        gates = {outputs[o] for o in re.findall(r"needs\.changes\.outputs\.([\w-]+)", cond)
                 if o in outputs}
        table[NIX_JOB] = (gates, set(), closure(built & packages, graph))
    # The lab builds no crate, but what its tests read is held to its gate.
    if LAB_JOB in all_jobs and LAB_JOB not in table:
        cond = job_if(all_jobs[LAB_JOB]) or ""
        table[LAB_JOB] = ({outputs[o] for o in re.findall(r"needs\.changes\.outputs\.([\w-]+)", cond) if o in outputs},
                          set(), set())
    for name, pkg in sorted(exemptions):
        if pkg not in job_packages(all_jobs.get(name, ""), packages):
            errors.append(f"stale exemption: ({name}, {pkg}) is in FIXTURE_EXEMPTIONS but "
                          f"job {name} no longer names {pkg}")
    for pair in sorted(exemptions):
        if pair not in covered_by and pair not in uncovered:
            errors.append(f"uncovered exemption: {pair} is in FIXTURE_EXEMPTIONS but names no "
                          "covering job: add it to COVERED_BY, or to UNCOVERED_EXEMPTIONS")
    for pair in sorted(uncovered):
        if pair not in exemptions or pair in covered_by:
            errors.append(f"stale exemption: {pair} is in UNCOVERED_EXEMPTIONS but not an "
                          "uncovered FIXTURE_EXEMPTIONS pair")
    for (name, pkg), other in sorted(covered_by.items()):
        if (name, pkg) not in exemptions:
            errors.append(f"stale cover: ({name}, {pkg}) is in COVERED_BY but not exempted")
        theirs = all_jobs.get(other, "")
        if pkg not in job_packages(theirs, packages):
            errors.append(f"bad cover: {other} covers ({name}, {pkg}) but does not name {pkg}")
        missing = (job_packages(all_jobs.get(name, ""), packages, tested_only=True)
                   - job_packages(theirs, packages, tested_only=True))
        if missing:
            errors.append(f"bad cover: {other} covers ({name}, {pkg}) but does not test "
                          f"{sorted(missing)}, which {name} tests")
    for small, big in sorted(subset_of.items()):
        if small not in table or big not in table:
            errors.append(f"stale subset: {small} or {big} in SUBSET_OF runs no cargo")
            continue
        for what, only in (("builds", False), ("tests", True)):
            extra = (job_packages(all_jobs[small], packages, tested_only=only)
                     - job_packages(all_jobs[big], packages, tested_only=only))
            if extra:
                errors.append(f"bad subset: {small} is in SUBSET_OF {big} but {what} "
                              f"{sorted(extra)}, which {big} does not")

    # (probe path, job that must run, why)
    probes = []
    all_reads = {d: crate_reads(root, root / "crates" / d) for d in dir_to_pkg}
    seen_reads = {(src.as_posix(), rel.as_posix()) for reads in all_reads.values()
                  for src, rel, _t in reads}
    for (src, rel), (variable, _why) in sorted(read_exemptions.items()):
        if (src, rel) not in seen_reads:
            errors.append(f"stale exemption: ({src}, {rel}) is in READ_EXEMPTIONS but {src} "
                          f"no longer reads {rel}")
        source = root / src
        if source.is_file() and not _reads_variable(source.read_text(), variable):
            errors.append(f"stale exemption: ({src}, {rel}) is in READ_EXEMPTIONS because the "
                          f"test needs {variable}, but {src} no longer reads it")
        for where in _names_variable(root, variable):
            errors.append(f"stale exemption: ({src}, {rel}) is in READ_EXEMPTIONS because CI "
                          f"never sets {variable}, but {where} names it")
    for src in sorted(LOCK_READERS):
        if (src, LOCK) not in seen_reads:
            errors.append(f"stale exemption: {src} is in LOCK_READERS but no longer reads {LOCK}")
    for name, (_g, _t, _c) in table.items():
        if any(CLIPPY_FEATURES in line for line in _lines(all_jobs[name])):
            probes.append((CLIPPY_FEATURES, name, f"job {name} runs {CLIPPY_FEATURES}"))
    for dirname, pkg in sorted(dir_to_pkg.items()):
        # Every file of the crate, so a narrower arm for one file (the
        # switcher, sample.rs) is held to the same fan-out as the crate's.
        files = crate_files(root, root / "crates" / dirname)
        for name, (_g, _t, crates) in table.items():
            if pkg in crates:
                why = f"{pkg} is one of its crates or their dependencies"
                probes += [(probe, name, why) for probe in files]
        for src, rel, is_test in all_reads[dirname]:
            if (src.as_posix(), rel.as_posix()) in read_exemptions:
                continue
            for name, (_g, tested, crates) in table.items():
                if pkg in (tested if is_test else crates):
                    why = f"{src.as_posix()} ({pkg}{' test' if is_test else ''}) reads {rel.as_posix()}"
                    if rel.as_posix() == LOCK and src.as_posix() in LOCK_READERS:
                        probes.append((f"crates/{dirname}/Cargo.toml", name, why))
                    else:
                        probes += [(probe, name, why) for probe in expand(root, rel)]
    if NIX_JOB in table:
        probes += [(p, NIX_JOB, "crane's workspace-wide dependency build and cargo's workspace "
                    "load read every manifest in the packages' source")
                   for p in flake_manifests(root, flake_text)]
        for src, target in nix_reads(root):
            probes += [(p, NIX_JOB, f"{src} reads {target}") for p in expand(root, Path(target))]
    if LAB_JOB in table:
        reads, lab_errors = lab_reads(root)
        errors += lab_errors
        probes += [(p, LAB_JOB, f"{src} reads {p}") for src, p in sorted(reads)]
    by_var = [(p, var, "hand probe") for p, var in HAND_PROBES]
    by_var += [(p, "blood", f"{src} reads {target}")
               for src, target in blood_reads(root) for p in expand(root, Path(target))]
    by_var += [(p, "blood_ship", f"{src} packs {target}")
               for src, target in blood_package_reads(root) for p in expand(root, Path(target))]
    got = run_classify(ci_yml, [p for p, *_ in probes] + [p for p, *_ in by_var])
    errors += _workspace_lint_errors(all_jobs, outputs, ci_yml)
    errors += _unsafe_gate_errors(root, ci_yml, all_jobs, outputs, dir_to_pkg, graph, dev)
    if not has_lines(ci_yml, LOCK_RULE):
        errors.append("Cargo.lock: the classify step's lock rule is not the one this check "
                      "models: " + " / ".join(LOCK_RULE))

    reported = set()
    for probe, name, why in probes:
        gates = table[name][0] | (table[subset_of[name]][0] if subset_of.get(name) in table else set())
        if (probe, name) in reported or any(got[probe].get(g) == "true" for g in gates):
            continue
        reported.add((probe, name))
        errors.append(f"under-trigger: {probe} must run job {name} ({why}), "
                      f"but the classifier sets none of {sorted(gates)}")
    for probe, var, why in by_var:
        if got[probe].get(var) != "true":
            errors.append(f"under-trigger: {probe} needs {var}=true ({why}), "
                          f"the classifier says {var}={got[probe].get(var)}")
    return errors


# --- the unsafe gate's mutation tests -----------------------------------------
def builds_on(root):
    """The test file's BUILDS_ON tuple, read without running the file, or
    None when it has none."""
    import ast
    path = root / UNSAFE_GATE_TESTS
    if not path.is_file():
        return None
    for node in ast.parse(path.read_text()).body:
        if isinstance(node, ast.Assign) and any(
                isinstance(t, ast.Name) and t.id == "BUILDS_ON" for t in node.targets):
            try:
                value = ast.literal_eval(node.value)
            except ValueError:
                return None
            return tuple(value) if isinstance(value, (tuple, list)) else None
    return None


def _unsafe_gate_errors(root, ci_yml, all_jobs, outputs, dir_to_pkg, graph, dev, names=None):
    """Under-triggers of the mutation tests' variable; [] when no job runs
    the test file. names stands in for the test file's BUILDS_ON."""
    runs = re.compile(r"(?:^|\bpython3?\s+)(?:\./)?" + re.escape(UNSAFE_GATE_TESTS) + r"(?![\w.-])")
    runners = [name for name, text in all_jobs.items()
               if any(runs.search(line.strip()) for line in _lines(text))]
    if not runners:
        return []
    errors = []
    if outputs.get(UNSAFE_GATE_OUTPUT) != UNSAFE_GATE_VARIABLE:
        errors.append(f"unsafe gate: the changes job does not export {UNSAFE_GATE_OUTPUT} "
                      f"from the classify variable {UNSAFE_GATE_VARIABLE}")
    for name in runners:
        if name != UNSAFE_GATE_JOB or job_if(all_jobs[name]) != UNSAFE_GATE_IF:
            errors.append(f"unsafe gate: job {name} runs {UNSAFE_GATE_TESTS} other than in job "
                          f"{UNSAFE_GATE_JOB} under if: {UNSAFE_GATE_IF}")
    names = builds_on(root) if names is None else names
    if not names:
        return errors + [f"unsafe gate: {UNSAFE_GATE_TESTS} has no BUILDS_ON tuple to read"]
    pkg_to_dir = {pkg: d for d, pkg in dir_to_pkg.items()}
    for name in names:
        if name not in dir_to_pkg:
            errors.append(f"unsafe gate: BUILDS_ON names {name!r}, which is no crate directory")
    # What cargo needs on disk to load the copy: every path dependency of
    # every crate in it, dev-dependencies included.
    need, todo = {UNSAFE_GATE_CRATE}, [UNSAFE_GATE_CRATE]
    while todo:
        crate = todo.pop()
        for dep in graph.get(crate, set()) | dev.get(crate, set()):
            if dep not in need:
                need.add(dep)
                todo.append(dep)
    copied = {dir_to_pkg.get(n) for n in names} | {UNSAFE_GATE_CRATE}
    for pkg in sorted(need - copied):
        errors.append(f"unsafe gate: BUILDS_ON lacks {pkg_to_dir.get(pkg, pkg)!r}, which the "
                      f"{UNSAFE_GATE_CRATE} copy builds on")
    probes = [UNSAFE_GATE_SCRIPT, UNSAFE_GATE_TESTS, "Cargo.toml", ".github/workflows/ci.yml",
              *LINT_INPUTS]
    for d in [pkg_to_dir.get(UNSAFE_GATE_CRATE, UNSAFE_GATE_CRATE), *names]:
        if (root / "crates" / d).is_dir():
            probes += crate_files(root, root / "crates" / d)
    got = run_classify(ci_yml, probes)
    for probe in dict.fromkeys(probes):
        if got[probe].get(UNSAFE_GATE_VARIABLE) != "true":
            errors.append(f"under-trigger: {probe} is an input of {UNSAFE_GATE_TESTS}, but the "
                          f"classifier leaves {UNSAFE_GATE_VARIABLE}={got[probe].get(UNSAFE_GATE_VARIABLE)}")
    return errors


def _workspace_lint_errors(all_jobs, outputs, ci_yml):
    if LINUX_JOB not in all_jobs:
        return []
    linux = all_jobs[LINUX_JOB]
    theirs = lint_steps(linux)
    if not theirs:
        return [f"workspace lint: {LINUX_JOB} runs no workspace-wide fmt or clippy line"]
    errors = []
    gates = {outputs.get(o) for o in re.findall(r"needs\.changes\.outputs\.([\w-]+)", job_if(linux) or "")}
    if gates != {"scoot"}:
        errors.append(f"workspace lint: the classify rule starts {WORKSPACE_LINT_JOB} when scoot is "
                      f"not true, but {LINUX_JOB} is gated on {sorted(map(str, gates))}")
    if not has_lines(ci_yml, WORKSPACE_LINT_RULE):
        errors.append("workspace lint: the classify step lacks the rule that starts "
                      f"{WORKSPACE_LINT_JOB} for a crate change that skips {LINUX_JOB}: "
                      + " / ".join(WORKSPACE_LINT_RULE))
    got = run_classify(ci_yml, LINT_INPUTS)
    for path in LINT_INPUTS:
        if got[path].get("scoot") != "true":
            errors.append(f"workspace lint: {path} changes what {LINUX_JOB}'s lints check, "
                          f"outside crates/, so it must run {LINUX_JOB} (scoot)")
    lint = all_jobs.get(WORKSPACE_LINT_JOB)
    if lint is None:
        return errors + [f"workspace lint: no {WORKSPACE_LINT_JOB} job runs {LINUX_JOB}'s lint lines"]
    want = "${{ !cancelled() && needs.changes.outputs." + WORKSPACE_LINT_JOB + " != 'false' }}"
    if job_if(lint) != want or outputs.get(WORKSPACE_LINT_JOB) != "workspace_lint":
        errors.append(f"workspace lint: {WORKSPACE_LINT_JOB}'s if must be {want!r}, on the "
                      "workspace_lint output")
    ours = lint_steps(lint)
    for command, settings, before in theirs:
        if not any(c == command and s == settings and r[:len(before)] == before
                   for c, s, r in ours):
            errors.append(f"workspace lint: {WORKSPACE_LINT_JOB} lacks {LINUX_JOB}'s {command!r} "
                          "in a step with the same settings (shell, env, if, continue-on-error, "
                          "...) and the same run lines before it")
    mine, linux_settings = job_settings(lint), job_settings(linux)
    for key in LINT_JOB_KEYS:
        if mine[key] != linux_settings[key]:
            errors.append(f"workspace lint: {WORKSPACE_LINT_JOB}'s job-level {key} is "
                          f"{mine[key]}, {LINUX_JOB}'s is {linux_settings[key]}")
    return errors


def main(argv):
    root = Path(argv[1] if len(argv) > 1 else ".").resolve()
    errors = check(root)
    if errors:
        print("::error title=ci filters under-trigger::a change skips a job it can affect")
        for e in errors:
            print(e)
        return 1
    print("ok: every crate, and every file a crate reads from outside itself, "
          "runs the jobs it can affect")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
