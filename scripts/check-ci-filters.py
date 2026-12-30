#!/usr/bin/env python3
"""Fail when ci.yml's classify job skips a job a change can affect.

Nothing here is a hand-kept job list:

- Jobs come from ci.yml, their gates from the `changes` outputs their
  job-level `if:` names, and the classify variables from the `changes` job's
  `outputs:` block. A job without such a gate is in UNGATED or an error.
- What flake.nix and nix/ read of this repo must run nix-check, which
  evaluates them.
- What the lab's sources, tests and scripts name outside lab/ must run the
  lab job.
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
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

# The jobs that run whatever changed: the classifier, the checks of the
# repository itself, and the one that waits for all.
UNGATED = {"changes", "repo-rules", "ci-ok"}

# Inputs no scan below sees: files read at runtime or by tools.
# (path, the classify variable that must be true for it)
HAND_PROBES = (
    # The programs and what builds them.
    ("blood/scoot/main.blood", "blood"),
    ("blood/scoot/server_tests.blood", "blood"),
    ("blood/scootpam/converse.c", "blood"),
    ("blood/package.lock", "blood"),
    ("blood/workspace.blood", "blood"),
    ("nix/blood.nix", "blood"),
    ("nix/blood-itself.c", "blood"),
    ("nix/blood-apps.nix", "blood"),
    ("nix/blood-apps.nix", "blood_ship"),
    ("nix/blood-vm-test.nix", "blood_ship"),
    ("nix/blood-distro.nix", "blood_ship"),
    ("nix/blood-portable-cc.nix", "blood_ship"),
    ("nix/blood-rust-packages.nix", "blood_ship"),
    ("nix/blood-upgrade-check.nix", "blood_ship"),
    ("nix/blood-distro.nix", "blood_distro"),
    ("nix/blood-portable-cc.nix", "blood_distro"),
    ("nix/blood-rust-packages.nix", "blood_distro"),
    ("nix/blood-upgrade-check.nix", "blood_distro"),
    ("blood/bench/package/distro.sh", "blood_distro"),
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
    # nix/docs-site.nix reads the add-on looks' credits for the site.
    ("addons/looks/evergreen/credits.json", "docs_site"),
)

SKIP_DIRS = {"node_modules", ".git", "__pycache__"}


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
# them: an event test or always() beside the outputs would run a job when
# nothing it reads changed.
GATED_IF = re.compile(
    r"\$\{\{ !cancelled\(\) && "
    rf"({_OUTPUT}|\({_OUTPUT}(?: \|\| {_OUTPUT})+\))"
    r" \}\}")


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


def _walk(top, suffix=""):
    for dirpath, dirnames, filenames in os.walk(top, followlinks=True):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        for f in sorted(filenames):
            if f.endswith(suffix):
                yield Path(dirpath, f)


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


# --- nix-check: what the flake reads -----------------------------------------
NIX_JOB = "nix-check"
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
    "nix/redpen.nix": "docs-site",
    "nix/blood-apps.nix": "blood-packages",
    # Nothing in `nix flake check` names it: the blood-distro job builds it.
    "nix/blood-distro.nix": "blood-distro",
    "nix/blood-rust-packages.nix": "blood-distro",
    "nix/blood-upgrade-check.nix": "blood-distro",
}


def nix_reads(root):
    """[(nix file, repo path)] for each path literal outside a comment in
    flake.nix and nix/**.nix that names a file or dir in the repo. The
    readers in NIX_BUILT_ELSEWHERE are left to their own job."""
    reads = []
    for f in [root / "flake.nix", *_walk(root / "nix", ".nix")]:
        rel = f.relative_to(root).as_posix()
        if not f.is_file() or rel in NIX_BUILT_ELSEWHERE:
            continue
        for line in f.read_text().splitlines():
            if line.lstrip().startswith("#"):
                continue
            for lit in _NIX_PATH.findall(line.split(" #", 1)[0]):
                target = os.path.normpath(os.path.join(os.path.dirname(rel), lit))
                if target in (".", "..") or target.startswith("../"):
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
                # The repo root is a base a later join extends.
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
def gate_variables(ci_yml):
    """({job: the classify variables its `if:` names}, [error])."""
    outputs = classify_outputs(ci_yml)
    gates, errors = {}, []
    for name, text in jobs(ci_yml).items():
        cond = job_if(text)
        if name in UNGATED:
            if cond and "needs.changes" in cond:
                errors.append(f"bad gate: job {name} is in UNGATED, but its if is {cond!r}")
            continue
        if cond is None or not GATED_IF.fullmatch(cond):
            errors.append(f"bad gate: job {name}'s if is {cond!r}, not `${{{{ !cancelled() && "
                          "<changes outputs != 'false', ||-joined> }}`; a job that runs on every "
                          "change belongs in UNGATED")
            continue
        gates[name] = set()
        for out in re.findall(r"needs\.changes\.outputs\.([\w-]+)", cond):
            if out in outputs:
                gates[name].add(outputs[out])
            else:
                errors.append(f"unknown output: job {name} is gated on changes output {out!r}, "
                              "which the changes job does not export")
    return gates, errors


def check(root):
    """Every under-trigger and malformed gate, as messages; [] when clean."""
    root = Path(root)
    ci_yml = (root / ".github/workflows/ci.yml").read_text()
    gates, errors = gate_variables(ci_yml)
    for name in (NIX_JOB, LAB_JOB):
        if name not in gates:
            errors.append(f"no gate: ci.yml has no gated job {name}, whose reads this check follows")
    # (probe path, the variables of which one must be true, what needs it, why)
    probes = [(p, {var}, f"{var}=true", "hand probe") for p, var in HAND_PROBES]
    for src, target in nix_reads(root):
        probes += [(p, gates.get(NIX_JOB, set()), f"job {NIX_JOB}", f"{src} reads {target}")
                   for p in expand(root, Path(target))]
    reads, lab_errors = lab_reads(root)
    errors += lab_errors
    probes += [(p, gates.get(LAB_JOB, set()), f"job {LAB_JOB}", f"{src} reads {p}")
               for src, p in sorted(reads)]
    probes += [(p, {"blood"}, "blood=true", f"{src} reads {target}")
               for src, target in blood_reads(root) for p in expand(root, Path(target))]
    probes += [(p, {"blood_ship"}, "blood_ship=true", f"{src} packs {target}")
               for src, target in blood_package_reads(root) for p in expand(root, Path(target))]
    probes += [(p, {"blood_distro"}, "blood_distro=true", f"{src} packs {target}")
               for src, target in blood_package_reads(root) if target.startswith("packaging/") for p in expand(root, Path(target))]
    got = run_classify(ci_yml, [p for p, *_ in probes])
    reported = set()
    for probe, wanted, what, why in probes:
        if (probe, what) in reported or any(got[probe].get(v) == "true" for v in wanted):
            continue
        reported.add((probe, what))
        errors.append(f"under-trigger: {probe} needs {what} ({why}), "
                      f"but the classifier sets none of {sorted(wanted)}")
    return errors


def main(argv):
    root = Path(argv[1] if len(argv) > 1 else ".").resolve()
    errors = check(root)
    if errors:
        print("::error title=ci filters under-trigger::a change skips a job it can affect")
        for e in errors:
            print(e)
        return 1
    print("ok: every file that the flake, the lab, the programs' tests and their packages read "
          "runs the jobs it can affect")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
