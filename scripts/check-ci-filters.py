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

# Inputs no Rust scan sees: files read at runtime or by non-crate tooling.
# (path, the classify variable that must be true for it)
HAND_PROBES = (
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

# Cargo commands that name no crate, each with why that is safe.
UNATTRIBUTED = (
    (r"cargo fmt --all\b",
     "formatting every crate; a change to one that skips this job must run "
     "`cargo fmt -p` on it elsewhere (checked: workspace lints)"),
    (r"cargo clippy --workspace\b",
     "linting every crate; a change to one that skips this job must run a lint "
     "of it with the same targets and features elsewhere (checked: workspace lints)"),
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
# `cargo clippy --workspace` and `cargo fmt --all` lint every crate, the
# first with the features the whole workspace's build gives each. A change
# to a crate that skips such a job must run another that lints the crate the
# same way: `cargo fmt -p` on it, and `cargo clippy -p` (or
# scripts/clippy-features) with --all-targets and that crate's workspace
# feature set. Without it, code only that feature set compiles (a test file
# behind two features, say) is linted by no run its own changes start.
_WORKSPACE_CLIPPY = re.compile(r"\bcargo\s+clippy\b[^|;&]*\s--workspace\b")
_WORKSPACE_FMT = re.compile(r"\bcargo\s+fmt\b[^|;&]*\s--all\b")


def metadata(root, packages):
    """{package: its cargo metadata --no-deps entry} for the workspace
    crates; from the manifests when cargo is absent or does not list every
    crate (a test's scratch tree of linked crate directories)."""
    try:
        meta = json.loads(subprocess.run(
            ["cargo", "metadata", "--no-deps", "--format-version", "1"],
            cwd=str(root), check=True, capture_output=True, text=True).stdout)
        found = {p["name"]: p for p in meta["packages"] if p["name"] in packages}
        if set(found) == set(packages):
            return found
    except (OSError, subprocess.CalledProcessError, ValueError):
        pass
    return manifest_metadata(root, packages)


def manifest_metadata(root, packages):
    """What `metadata` needs (features, and dependencies with their kind,
    target, features, default features and optional flag), read from the
    manifests, `workspace = true` resolved against the root's table."""
    import tomllib
    shared = tomllib.loads((root / "Cargo.toml").read_text()).get("workspace", {}).get("dependencies", {})
    out = {}
    for manifest in sorted(root.glob("crates/*/Cargo.toml")):
        data = tomllib.loads(manifest.read_text())
        name = data.get("package", {}).get("name")
        if name not in packages:
            continue
        deps = []
        scopes = [(None, data)] + [(t, v) for t, v in (data.get("target") or {}).items()]
        for target, table in scopes:
            for section, kind in (("dependencies", None), ("dev-dependencies", "dev"),
                                  ("build-dependencies", "build")):
                for key, spec in (table.get(section) or {}).items():
                    spec = {"version": spec} if isinstance(spec, str) else dict(spec)
                    if spec.get("workspace"):
                        base = shared.get(key, {})
                        base = {"version": base} if isinstance(base, str) else dict(base)
                        features = list(base.get("features", [])) + list(spec.get("features", []))
                        spec = {**base, **spec, "features": features}
                    deps.append({
                        "name": spec.get("package", key),
                        "rename": key if "package" in spec else None,
                        "optional": bool(spec.get("optional", False)),
                        "features": list(spec.get("features", [])),
                        "uses_default_features": spec.get("default-features", True),
                        "kind": kind, "target": target})
        out[name] = {"name": name, "features": data.get("features", {}), "dependencies": deps}
    return out


def _on_linux(target):
    """Whether a dependency's `target` applies to the x86_64 Linux runners."""
    if target is None:
        return True
    facts = {'target_os="linux"': True, "unix": True, 'target_family="unix"': True,
             'target_arch="x86_64"': True, 'target_env="gnu"': True, "windows": False,
             'target_os="macos"': False, 'target_family="windows"': False,
             'target_vendor="apple"': False}

    def ev(e):
        for op in ("not(", "all(", "any("):
            if e.startswith(op) and e.endswith(")"):
                parts, depth, cur = [], 0, ""
                for ch in e[len(op):-1]:
                    if ch == "," and depth == 0:
                        parts.append(cur)
                        cur = ""
                        continue
                    depth += (ch == "(") - (ch == ")")
                    cur += ch
                vals = [ev(p) for p in parts + [cur] if p]
                return not vals[0] if op == "not(" else (all(vals) if op == "all(" else any(vals))
        if e not in facts:
            raise ValueError(f"unknown target cfg {e!r}: add it to _on_linux")
        return facts[e]

    t = target.replace(" ", "")
    if t.startswith("cfg(") and t.endswith(")"):
        return ev(t[4:-1])
    return t == "x86_64-unknown-linux-gnu"


def resolved_features(meta, roots):
    """{workspace package: frozenset of its enabled features, `default`
    aside} for a build of roots ({package: (features, default features?)})
    with --all-targets: cargo's resolver 2 unification over the selected
    packages, their dev-dependencies included, everyone else's not."""
    want = {p: set(fs) | ({"default"} if dflt and "default" in meta[p]["features"] else set())
            for p, (fs, dflt) in roots.items()}

    def on(p):
        table, seen, todo = meta[p]["features"], set(), list(want[p])
        while todo:
            f = todo.pop()
            if f in seen:
                continue
            seen.add(f)
            todo += [e for e in table.get(f, []) if not e.startswith("dep:") and "/" not in e]
        return seen

    changed = True
    while changed:
        changed = False
        for p in list(want):
            table, active = meta[p]["features"], on(p)
            optional, asks = set(), {}
            for f in active:
                if f not in table:
                    optional.add(f)
                for e in table.get(f, []):
                    if e.startswith("dep:"):
                        optional.add(e[4:])
                    elif "/" in e:
                        dep, feature = e.split("/", 1)
                        if not dep.endswith("?"):
                            optional.add(dep)
                        asks.setdefault(dep.rstrip("?"), []).append(feature)
            for d in meta[p]["dependencies"]:
                name = d.get("rename") or d["name"]
                if (d["name"] not in meta or not _on_linux(d.get("target"))
                        or (d.get("kind") == "dev" and p not in roots)
                        or (d["optional"] and name not in optional)):
                    continue
                need = set(d["features"]) | set(asks.get(name, []))
                if d["uses_default_features"] and "default" in meta[d["name"]]["features"]:
                    need.add("default")
                have = want.setdefault(d["name"], set())
                if d["name"] not in want or not need <= have:
                    changed = True
                have |= need
    return {p: frozenset(on(p) - {"default"}) for p in want}


def _clippy_features_module():
    from importlib.machinery import SourceFileLoader
    from importlib.util import module_from_spec, spec_from_loader
    loader = SourceFileLoader("clippy_features", str(Path(__file__).resolve().parent / "clippy-features"))
    module = module_from_spec(spec_from_loader("clippy_features", loader))
    loader.exec_module(module)
    return module


def _feature_roots(args, selected, meta):
    """roots for resolved_features from cargo feature arguments."""
    feats, all_features, dflt = [], "--all-features" in args, "--no-default-features" not in args
    for i, a in enumerate(args):
        if a in ("--features", "-F") and i + 1 < len(args):
            feats += re.split(r"[ ,]+", args[i + 1])
        elif a.startswith("--features="):
            feats += re.split(r"[ ,]+", a.split("=", 1)[1])
    roots = {}
    for p in selected:
        own = set(meta[p]["features"]) if all_features else set()
        for f in filter(None, feats):
            pkg, _, name = f.rpartition("/")
            if (pkg == p) or (not pkg and f in meta[p]["features"]):
                own.add(name)
        roots[p] = (own, dflt)
    return roots


def clippy_lints(job_text, meta):
    """{package: {feature sets}}: what the job's clippy runs with
    --all-targets (scripts/clippy-features included) lint each crate with."""
    import shlex
    out = {}
    sets_of = None
    for line in _lines(job_text):
        for code in re.split(r"&&|\|\||;|\|", line):
            code = code.strip()
            if _WORKSPACE_CLIPPY.search(code):
                continue
            runs = []
            if re.search(r"\bcargo\s+clippy\b", code):
                try:
                    args = shlex.split(code)
                except ValueError:
                    continue
                if "--all-targets" not in args:
                    continue
                selected = [p for p in _PKG_ARG.findall(code) if p in meta]
                if selected:
                    runs.append((selected, args))
            for words in _clippy_features_runs(code):
                if any(w in ("--list", "--names") for w in words):
                    continue
                sets_of = sets_of or _clippy_features_module().feature_sets
                for p in (w for w in words if w in meta):
                    runs += [([p], list(args)) for _label, args in sets_of(meta[p])]
            for selected, args in runs:
                got = resolved_features(meta, _feature_roots(args, selected, meta))
                for p in selected:
                    out.setdefault(p, set()).add(got[p])
    return out


def fmt_crates(job_text, packages):
    """Crates the job's `cargo fmt -p` runs check."""
    return {p for line in _lines(job_text) if re.search(r"\bcargo\s+fmt\b", line)
            for p in _PKG_ARG.findall(line) if p in packages}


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
    return [p.relative_to(root).as_posix() for p in _walk(crate_dir)
            if p.suffix != ".md" or Path(os.path.normpath(p)) in read]


def expand(root, rel):
    """A read path as probe paths: the file, or every file under the dir."""
    full = root / rel
    if not full.is_dir():
        return [rel.as_posix()]
    return [p.relative_to(root).as_posix() for p in _walk(full)]


# --- simulate the classify block --------------------------------------------
def run_classify(ci_yml, paths):
    """{path: {variable: value}}: each path alone through the real case
    block, inside the same `while read` loop ci.yml runs it in."""
    variables = list(dict.fromkeys(classify_outputs(ci_yml).values()))
    paths = list(dict.fromkeys(paths))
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
                    probes += [(probe, name, why) for probe in expand(root, rel)]
    crate_probes = {pkg: crate_files(root, root / "crates" / d) for d, pkg in dir_to_pkg.items()}
    got = run_classify(ci_yml, [p for p, *_ in probes] + [p for p, _ in HAND_PROBES]
                       + [p for files in crate_probes.values() for p in files])
    errors += _workspace_lint_errors(all_jobs, outputs, packages, crate_probes, got, root)

    reported = set()
    for probe, name, why in probes:
        gates = table[name][0] | (table[subset_of[name]][0] if subset_of.get(name) in table else set())
        if (probe, name) in reported or any(got[probe].get(g) == "true" for g in gates):
            continue
        reported.add((probe, name))
        errors.append(f"under-trigger: {probe} must run job {name} ({why}), "
                      f"but the classifier sets none of {sorted(gates)}")
    for probe, var in HAND_PROBES:
        if got[probe].get(var) != "true":
            errors.append(f"under-trigger: {probe} needs {var}=true (hand probe), "
                          f"the classifier says {var}={got[probe].get(var)}")
    return errors


def _workspace_lint_errors(all_jobs, outputs, packages, crate_probes, got, root):
    clippy_jobs = [n for n, t in all_jobs.items() if any(_WORKSPACE_CLIPPY.search(l) for l in _lines(t))]
    fmt_jobs = [n for n, t in all_jobs.items() if any(_WORKSPACE_FMT.search(l) for l in _lines(t))]
    if not clippy_jobs and not fmt_jobs:
        return []
    meta = metadata(root, packages)
    gates = {}
    for name, text in all_jobs.items():
        cond = job_if(text) or ""
        gates[name] = {outputs[o] for o in re.findall(r"needs\.changes\.outputs\.([\w-]+)", cond)
                       if o in outputs}
    lints = {n: clippy_lints(t, meta) for n, t in all_jobs.items()}
    fmts = {n: fmt_crates(t, packages) for n, t in all_jobs.items()}
    workspace_set = resolved_features(meta, {p: ((), True) for p in meta})
    errors, reported = [], set()
    for pkg, files in sorted(crate_probes.items()):
        for probe in files:
            started = {n for n, g in gates.items() if not g or any(got[probe].get(v) == "true" for v in g)}
            for job in clippy_jobs:
                want = workspace_set[pkg]
                if (job in started or (pkg, job, "clippy") in reported
                        or any(want in lints[n].get(pkg, ()) for n in started)):
                    continue
                reported.add((pkg, job, "clippy"))
                errors.append(
                    f"unlinted: {probe} skips job {job}, whose `cargo clippy --workspace` lints "
                    f"{pkg} with --all-targets and features {sorted(want) or 'none'}; no job it "
                    f"runs lints {pkg} that way")
            for job in fmt_jobs:
                if (job in started or (pkg, job, "fmt") in reported
                        or any(pkg in fmts[n] for n in started)):
                    continue
                reported.add((pkg, job, "fmt"))
                errors.append(f"unformatted: {probe} skips job {job}, whose `cargo fmt --all` "
                              f"checks {pkg}; no job it runs has `cargo fmt -p {pkg}`")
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
