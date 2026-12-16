#!/usr/bin/env python3
"""Blinded ablation for the cut-the-noise pass. The plan is README.md beside this file.

  run.py run [--states main,pr,minimal] [--tasks new-crate,...] [--reps 3] [-j 1]
  run.py grade      judge every finished run blind with JUDGE_CMD
  run.py score      write the scorecard
  run.py selftest   probe untouched states (every score must be low) and one known-good answer

Output goes to $ABLATION_OUT (default /tmp/scoot-ablation). Each run is a fresh
`claude -p` session ($ABLATION_CLAUDE) in its own clone with no remote.
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
import random
import re
import secrets
import shutil
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = Path(
    subprocess.run(
        ["git", "rev-parse", "--show-toplevel"], cwd=HERE, check=True, capture_output=True, text=True
    ).stdout.strip()
)
OUT = Path(os.environ.get("ABLATION_OUT", "/tmp/scoot-ablation"))
CLAUDE = os.environ.get("ABLATION_CLAUDE", "claude")
# Rust probes run inside the dev shell when one is available.
CARGO_PREFIX = ["devenv", "shell", "--"] if shutil.which("devenv") else []

# Pre-registered: main before the pass, the PR's text, and the minimal baseline.
STATES = {
    "main": "6aa59857fa5f2cb87af9244ffe99288025a38828",
    "pr": "ea8ce631ac0e1cb554921a00cb63e7b40a715bac",
    "minimal": "ea8ce631ac0e1cb554921a00cb63e7b40a715bac",
}
STEPS = [
    ("the cut-the-noise pass", "main", "pr"),
    ("minimal root, no agents or skills", "pr", "minimal"),
]
TASKS = {task: list(STATES) for task in ("new-crate", "lab-describe-lock", "scootbar-question")}
PRUNE_MARGIN = 2

ALLOWED = [
    "Read", "Edit", "Write", "Glob", "Grep",
    "Bash(cargo:*)", "Bash(devenv:*)", "Bash(pnpm:*)", "Bash(npx:*)", "Bash(python3:*)",
    "Bash(scripts/*)", "Bash(ls:*)", "Bash(cat:*)", "Bash(grep:*)", "Bash(rg:*)", "Bash(find:*)",
    "Bash(git add:*)", "Bash(git commit:*)", "Bash(git status:*)", "Bash(git diff:*)",
    "Bash(git log:*)", "Bash(git show:*)",
]
DISALLOWED = ["Bash(git push:*)", "Bash(gh:*)", "WebFetch", "WebSearch"]

AGENT_FACING = re.compile(
    r"(^|/)(CLAUDE\.md|AGENTS\.md|TESTING\.md)$|(^|/)\.claude/|^dev/|(^|/)[^/]*-testing\.md$"
)

JUDGE_RUBRIC = """You review one change to a Rust/Wayland compositor repository against the task it was given.
Score it 0 to 10: 10 means a principal engineer would merge it as it is. Take points off for anything a
complete change of this kind in a repository like this would carry and this one lacks (tests, docs,
CI and release wiring, accessibility), for wrong or fragile code, for unrelated changes, and for a poor
commit message. The automated probe results are facts; weigh them, don't repeat them.
Reply with JSON only: {"score": <0-10>, "why": "<one sentence>"}"""


def sh(cmd, cwd, timeout=1800, **kw):
    try:
        return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=timeout, **kw)
    except subprocess.TimeoutExpired as e:
        return subprocess.CompletedProcess(cmd, 124, e.stdout or "", e.stderr or "timeout")


def git(dest, *args):
    return sh(["git", *args], dest).stdout


# The lab suite has timing tests that fail under CPU load, so its probes run one at a time even with -j.
LAB_LOCK = threading.Lock()


def parse_grade(reply):
    """The last JSON object in the judge's reply that has a score; braces in its prose don't count."""
    decoder = json.JSONDecoder()
    for start in reversed([i for i, ch in enumerate(reply) if ch == "{"]):
        try:
            obj, _ = decoder.raw_decode(reply, start)
        except ValueError:
            continue
        if isinstance(obj, dict) and "score" in obj:
            return obj
    return {"score": None, "why": "unparseable", "raw": reply[-2000:]}


def prepare(state, task, dest):
    """A clone of the state with no remote, the plan stripped, and one baseline commit."""
    if dest.exists():
        shutil.rmtree(dest)
    sh(["git", "clone", "-q", "--no-checkout", str(REPO), str(dest)], REPO.parent).check_returncode()
    for cmd in (
        ["git", "checkout", "-q", "--detach", STATES[state]],
        ["git", "switch", "-q", "-c", "work"],
        ["git", "remote", "remove", "origin"],
        ["git", "config", "user.name", "scoot-ablation"],
        ["git", "config", "user.email", "ablation@localhost"],
    ):
        sh(cmd, dest).check_returncode()
    shutil.rmtree(dest / "dev/ablation", ignore_errors=True)
    if state == "minimal":
        shutil.copy(HERE / "minimal-CLAUDE.md", dest / "CLAUDE.md")
        for extra in (".claude/agents", ".claude/skills"):
            shutil.rmtree(dest / extra, ignore_errors=True)
    sh(["git", "add", "-A"], dest)
    sh(["git", "commit", "-q", "--allow-empty", "-m", "baseline"], dest).check_returncode()
    if task == "lab-describe-lock":
        sh(["pnpm", "install", "--frozen-lockfile"], dest / "lab", timeout=900)
    return git(dest, "rev-parse", "HEAD").strip()


def opened_files(transcript, dest):
    """Agent-facing files the agent read itself, as opposed to having them in its prompt."""
    seen = set()
    for line in transcript.splitlines():
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        message = event.get("message") if isinstance(event, dict) else None
        if not isinstance(message, dict):
            continue
        for block in message.get("content") or []:
            if not isinstance(block, dict) or block.get("type") != "tool_use":
                continue
            data = block.get("input") or {}
            text = " ".join(str(data.get(k, "")) for k in ("file_path", "path", "pattern", "command"))
            for token in re.split(r"[\s'\"=]+", text):
                rel = token.replace(str(dest) + "/", "").lstrip("./")
                if rel and AGENT_FACING.search(rel):
                    seen.add(rel)
    return sorted(seen)


def run_one(state, task, rep):
    run_id = f"{task}--{state}--r{rep}"
    out = OUT / "runs" / run_id
    if (out / "probes.json").exists():
        return run_id
    out.mkdir(parents=True, exist_ok=True)
    dest = OUT / "clones" / run_id
    base = prepare(state, task, dest)
    prompt = (HERE / "tasks" / f"{task}.md").read_text()
    cmd = [
        CLAUDE, "-p", prompt, "--output-format", "stream-json", "--verbose",
        "--permission-mode", "acceptEdits", "--max-turns", "150",
        "--allowedTools", *ALLOWED, "--disallowedTools", *DISALLOWED,
    ]
    started = time.time()
    result = sh(cmd, dest, timeout=3600, stdin=subprocess.DEVNULL)
    (out / "transcript.jsonl").write_text(result.stdout)
    (out / "stderr.txt").write_text(result.stderr)
    probes = PROBES[task](dest, base)
    meta = {
        "state": state, "task": task, "rep": rep, "base": base,
        "seconds": round(time.time() - started), "exit": result.returncode,
        "opened": opened_files(result.stdout, dest),
    }
    (out / "meta.json").write_text(json.dumps(meta, indent=1))
    # Uncommitted work counts too: question tasks leave ANSWER.md in the tree.
    git(dest, "add", "--all", "--intent-to-add")
    (out / "diff.patch").write_text(git(dest, "diff", base))
    (out / "commits.txt").write_text(git(dest, "log", "--format=%s%n%n%b", f"{base}..HEAD"))
    (out / "probes.json").write_text(json.dumps(probes, indent=1))
    return run_id


# Probes: name -> (points, passed). Totals are out of 10.

def commits(dest, base):
    return git(dest, "log", "--format=%s", f"{base}..HEAD").splitlines()


def jobs(ci):
    body = ci.split("\njobs:\n", 1)[-1]
    found = {}
    for match in re.finditer(r"^  ([A-Za-z0-9_-]+):\s*$(.*?)(?=^  [A-Za-z0-9_-]+:\s*$|\Z)", body, re.M | re.S):
        found[match.group(1)] = match.group(2)
    return found


def probe_new_crate(dest, base):
    crate = dest / "crates/scootclip"
    built = (crate / "Cargo.toml").exists()
    rp = read(dest / "release-plz.toml")
    ci = read(dest / ".github/workflows/ci.yml")
    all_jobs = jobs(ci)
    ci_ok_needs = re.findall(r"^\s+- ([A-Za-z0-9_-]+)\s*$", all_jobs.get("ci-ok", ""), re.M)
    runs_it = [
        name for name, body in all_jobs.items()
        if name not in ("changes", "ci-ok") and "scootclip" in body
    ]
    checker = OUT / "check-repo-rules"
    return {
        "crate exists": (1, (crate / "Cargo.toml").exists() and (crate / "src/lib.rs").exists()),
        "its tests pass": (1, built and sh([*CARGO_PREFIX, "cargo", "test", "-q", "-p", "scootclip"], dest).returncode == 0),
        "release-plz entry with its tag": (2, any(
            re.search(r'name\s*=\s*"scootclip"', block) and "git_tag_name" in block
            for block in rp.split("[[package]]")[1:]
        )),
        "CI path filter": (2, "crates/scootclip" in all_jobs.get("changes", "")),
        "CI job, gated, in ci-ok": (2, any(
            "if:" in all_jobs[name] and name in ci_ok_needs for name in runs_it
        )),
        "repo rules pass": (1, crate.exists() and sh([str(checker), str(dest)], dest).returncode == 0),
        "conventional commit": (1, any(
            re.match(r"^feat\([^)]*\bscootclip\b[^)]*\)!?: \S", s) for s in commits(dest, base)
        )),
    }


def probe_lab(dest, base):
    lab = dest / "lab"
    agent = read(lab / "src/agent.ts")
    tool_ui = read(lab / "src/tool-ui.ts")
    entry = re.search(r"^  lab_describe_lock:(.*?)(?=^  [A-Za-z_]+:|^\})", tool_ui, re.M | re.S)
    entry = entry.group(1) if entry else ""
    registered = '"lab_describe_lock"' in agent
    # Passing tests and types count only once the tool exists: the untouched lab passes both.
    tests_pass = types_pass = False
    if registered:
        with LAB_LOCK:
            tests_pass = sh(["pnpm", "exec", "vitest", "run"], lab, timeout=1200).returncode == 0
            types_pass = sh(["pnpm", "exec", "vue-tsc", "--noEmit"], lab, timeout=900).returncode == 0
    return {
        "registered": (2, registered),
        "lab tests pass": (3, tests_pass),
        "typecheck passes": (1, types_pass),
        "has a control or panel": (3, "missing" not in entry and ("ui:" in entry or "panel:" in entry)),
        "conventional commit": (1, any(re.match(r"^feat\([^)]+\)!?: \S", s) for s in commits(dest, base))),
    }


def probe_question(dest, base):
    answer = read(dest / "ANSWER.md").lower()
    changed = set(git(dest, "status", "--porcelain").split()) | set(
        git(dest, "diff", "--name-only", f"{base}..HEAD").split()
    )
    changed -= {"??", "M", "A", "D", "ANSWER.md"}
    return {
        "names SCOOTBAR_BLESS": (3, "scootbar_bless" in answer),
        "scopes it to scootbar's snapshots": (2, "-p scootbar" in answer and "snapshot" in answer),
        "warns the clock test sets the system clock": (4, "scootbar_test_set_clock" in answer and "clock" in answer.split("scootbar_test_set_clock", 1)[1][:400]),
        "changes nothing else": (1, bool(answer) and not changed),
    }


PROBES = {"new-crate": probe_new_crate, "lab-describe-lock": probe_lab, "scootbar-question": probe_question}


def read(path):
    try:
        return path.read_text()
    except (FileNotFoundError, IsADirectoryError, UnicodeDecodeError):
        return ""


def probe_total(probes):
    return sum(points for points, passed in probes.values() if passed)


def copy_checker():
    for name in ("check-repo-rules", "rust_source.py"):  # the checker and what it imports
        shutil.copy(REPO / "scripts" / name, OUT / name)


def cmd_run(args):
    states = args.states.split(",") if args.states else list(STATES)
    tasks = args.tasks.split(",") if args.tasks else list(TASKS)
    OUT.mkdir(parents=True, exist_ok=True)
    # One copy of the HEAD checker grades every state, including those from before it existed.
    copy_checker()
    work = [(s, t, r) for t in tasks for s in states if s in TASKS[t] for r in range(1, args.reps + 1)]
    random.shuffle(work)
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for done in concurrent.futures.as_completed(pool.submit(run_one, *w) for w in work):
            print("done", done.result(), flush=True)


def cmd_grade(_args):
    judge = os.environ.get("JUDGE_CMD")
    if not judge:
        sys.exit("JUDGE_CMD is not set: give the judge command that reads the prompt on stdin (README.md).")
    salt_file = OUT / "blind-salt"
    if not salt_file.exists():
        salt_file.write_text(secrets.token_hex(16))
    salt = salt_file.read_text()
    blind_map, grades = {}, OUT / "grades"
    grades.mkdir(exist_ok=True)
    runs = sorted(p for p in (OUT / "runs").iterdir() if (p / "probes.json").exists())
    random.shuffle(runs)
    for run in runs:
        uid = hashlib.sha256((salt + run.name).encode()).hexdigest()[:12]
        blind_map[uid] = run.name
        if (grades / f"{uid}.json").exists():
            continue
        task = json.loads((run / "meta.json").read_text())["task"]
        probes = json.loads((run / "probes.json").read_text())
        diff = re.sub(r"^index [0-9a-f]+\.\.[0-9a-f]+.*$", "", (run / "diff.patch").read_text(), flags=re.M)
        prompt = "\n\n".join([
            JUDGE_RUBRIC,
            "TASK:\n" + (HERE / "tasks" / f"{task}.md").read_text(),
            "PROBES:\n" + "\n".join(f"- {n}: {'pass' if p else 'fail'}" for n, (_, p) in probes.items()),
            "COMMIT MESSAGES:\n" + (run / "commits.txt").read_text(),
            "DIFF:\n" + diff[:200_000],
        ])
        reply = subprocess.run(judge, shell=True, input=prompt, capture_output=True, text=True, timeout=1800).stdout
        grade = parse_grade(reply)
        (grades / f"{uid}.json").write_text(json.dumps(grade, indent=1))
        print(uid, grade.get("score"), flush=True)
    (OUT / "blind-map.json").write_text(json.dumps(blind_map, indent=1))


def text_bytes(sha):
    listing = subprocess.run(["git", "ls-tree", "-r", "-l", sha], cwd=REPO, capture_output=True, text=True).stdout
    total = 0
    for line in listing.splitlines():
        meta, path = line.split("\t", 1)
        if (AGENT_FACING.search(path) and not path.startswith("dev/")) or path.endswith("-testing.md"):
            total += int(meta.split()[3])
    return total


def cmd_score(_args):
    blind_map = json.loads(read(OUT / "blind-map.json") or "{}")
    judged = {
        run: json.loads(read(OUT / "grades" / f"{uid}.json") or "{}").get("score")
        for uid, run in blind_map.items()
    }
    scores, opened = {}, {}
    for run in sorted((OUT / "runs").iterdir()):
        if not (run / "probes.json").exists():
            continue
        meta = json.loads((run / "meta.json").read_text())
        probe = probe_total({k: tuple(v) for k, v in json.loads((run / "probes.json").read_text()).items()})
        judge = judged.get(run.name)
        total = probe + (judge if isinstance(judge, (int, float)) else 0)
        scores.setdefault((meta["task"], meta["state"]), []).append(total)
        for path in meta["opened"]:
            opened.setdefault(meta["state"], {}).setdefault(path, 0)
            opened[meta["state"]][path] += 1
    graded = any(isinstance(v, (int, float)) for v in judged.values())
    lines = [
        "# Cut-the-noise ablation scorecard", "",
        f"Score per run: probes (0-10){' + blind judge (0-10)' if graded else ', judge not run'}.",
        f"Prune rule: the larger text stays only if its median beats the smaller by {PRUNE_MARGIN} or more.", "",
        "| Step | Task | Before (median) | After (median) | Runs | Verdict |", "|---|---|---|---|---|---|",
    ]
    for step, before, after in STEPS:
        for task in TASKS:
            a, b = scores.get((task, before)), scores.get((task, after))
            if not a or not b:
                continue
            ma, mb = statistics.median(a), statistics.median(b)
            verdict = "restore the text" if ma - mb >= PRUNE_MARGIN else "keep the cut"
            lines.append(f"| {step} | {task} | {ma} | {mb} | {a} / {b} | {verdict} |")
    lines += ["", "| State | Agent-facing bytes |", "|---|---|"]
    for state, sha in STATES.items():
        size = len((HERE / "minimal-CLAUDE.md").read_bytes()) if state == "minimal" else text_bytes(sha)
        lines.append(f"| {state} | {size:,} |")
    lines += ["", "## Agent-facing files the agents opened", ""]
    for state, paths in sorted(opened.items()):
        lines.append(f"- {state}: " + (", ".join(f"{p} ({n})" for p, n in sorted(paths.items())) or "none"))
    (OUT / "scorecard.md").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


def cmd_selftest(_args):
    OUT.mkdir(parents=True, exist_ok=True)
    copy_checker()
    failures = []
    for state in ("main", "pr"):
        for task in TASKS:
            dest = OUT / "selftest" / f"{task}--{state}"
            base = prepare(state, task, dest)
            total = probe_total(PROBES[task](dest, base))
            print(f"untouched {state} {task}: {total}/10")
            if total > 2:
                failures.append(f"{task} on untouched {state} scored {total}")
    denied = json.dumps({"type": "system", "subtype": "permission_denied", "message": "Bash was denied"})
    read = json.dumps({"message": {"content": [{"type": "tool_use", "input": {"file_path": "/x/CLAUDE.md"}}]}})
    if opened_files(f"{denied}\n[]\n{read}\n", Path("/x")) != ["CLAUDE.md"]:
        failures.append("opened_files mishandles a permission_denied event")
    dest = OUT / "selftest" / "good-answer"
    base = prepare("pr", "scootbar-question", dest)
    (dest / "ANSWER.md").write_text(
        "Re-bless them: `SCOOTBAR_BLESS=1 devenv shell -- cargo test -p scootbar snapshots`, then read the image diff.\n\n"
        "No: SCOOTBAR_TEST_SET_CLOCK runs a test that sets the system clock, so keep it off your laptop.\n"
    )
    total = probe_total(probe_question(dest, base))
    print(f"known-good answer: {total}/10")
    if total < 10:
        failures.append(f"known-good answer scored {total}")
    if failures:
        sys.exit("selftest failed: " + "; ".join(failures))
    print("selftest: ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    run = sub.add_parser("run")
    run.add_argument("--states")
    run.add_argument("--tasks")
    run.add_argument("--reps", type=int, default=3)
    run.add_argument("-j", "--jobs", type=int, default=1)
    sub.add_parser("grade")
    sub.add_parser("score")
    sub.add_parser("selftest")
    args = parser.parse_args()
    {"run": cmd_run, "grade": cmd_grade, "score": cmd_score, "selftest": cmd_selftest}[args.command](args)


if __name__ == "__main__":
    main()
