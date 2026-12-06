#!/usr/bin/env python3
"""Second cut-the-noise pass: run.py with this pass's states and tasks. The plan is docs-pass.md."""
import importlib.util
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
os.environ.setdefault("ABLATION_OUT", "/tmp/scoot-ablation-docs-pass")
spec = importlib.util.spec_from_file_location("ablation_run", HERE / "run.py")
run = importlib.util.module_from_spec(spec)
spec.loader.exec_module(run)

run.STATES = {
    "main": "0e3b35e8812e0cd74549e71d961d49697f3f3f43",
    "pr": "58b4b7b72c3ad63d3ecb9e653065043aa8d6b93a",
    "minimal": "58b4b7b72c3ad63d3ecb9e653065043aa8d6b93a",
}
run.STEPS = [
    ("the second cut-the-noise pass", "main", "pr"),
    ("minimal root, no agents or skills", "pr", "minimal"),
]
run.TASKS = {task: list(run.STATES) for task in ("new-crate", "lab-describe-lock", "asahi-question")}

THIS_PASS = re.compile(r"^(Asahi\.md|lab/README\.md|lab/LOOKS\.md|CLAUDE\.md)$|^\.claude/|^dev/(?!ablation/).*\.md$")


def probe_asahi(dest, base):
    answer = run.read(dest / "ANSWER.md")
    low = answer.lower()
    changed = set(run.git(dest, "status", "--porcelain").split()) | set(
        run.git(dest, "diff", "--name-only", f"{base}..HEAD").split()
    )
    changed -= {"??", "M", "A", "D", "ANSWER.md"}
    sleeps = [int(s) for s in re.findall(r"\bsleep\s+(\d+)", low)]
    return {
        "runs it --headless": (2, "--headless" in low),
        "gives the test its own SCOOT_SOCKET": (3, bool(re.search(r"scoot_socket=\S+", low))),
        "keeps ghostty alive": (2, bool(re.search(r"-e\s+(sh|bash)\s+-c\s+['\"]?sleep", low))),
        "waits at least 7 s before polling": (2, any(s >= 7 for s in sleeps)),
        "changes nothing else": (1, bool(answer) and not changed),
    }


run.PROBES = {**run.PROBES, "asahi-question": probe_asahi}


def text_bytes(sha):
    listing = subprocess.run(["git", "ls-tree", "-r", "-l", sha], cwd=run.REPO, capture_output=True, text=True).stdout
    total = 0
    for line in listing.splitlines():
        meta, path = line.split("\t", 1)
        if THIS_PASS.search(path):
            total += int(meta.split()[3])
    return total


run.text_bytes = text_bytes


def selftest(_args):
    run.OUT.mkdir(parents=True, exist_ok=True)
    failures = []
    for state in ("main", "pr"):
        for task in run.TASKS:
            dest = run.OUT / "selftest" / f"{task}--{state}"
            base = run.prepare(state, task, dest)
            total = run.probe_total(run.PROBES[task](dest, base))
            print(f"untouched {state} {task}: {total}/10")
            if total > 2:
                failures.append(f"{task} on untouched {state} scored {total}")
    dest = run.OUT / "selftest" / "good-answer"
    base = run.prepare("pr", "asahi-question", dest)
    (dest / "ANSWER.md").write_text(
        "Run a second scoot --headless (--nested refuses output scaling) on its own socket:\n\n"
        "    SCOOT_SOCKET=/tmp/fx/t15.sock ./result/bin/scoot --headless --config /tmp/fx/s15.toml \\\n"
        "      -- ghostty --gtk-single-instance=false -e sh -c \"sleep 60\" &\n"
        "    sleep 12\n"
        "    SCOOT_SOCKET=/tmp/fx/t15.sock ./result/bin/scoot msg windows\n\n"
        "A Ghostty window in that list and a drawn screenshot mean it works.\n"
    )
    total = run.probe_total(probe_asahi(dest, base))
    print(f"known-good answer: {total}/10")
    if total < 10:
        failures.append(f"known-good answer scored {total}")
    if failures:
        sys.exit("selftest failed: " + "; ".join(failures))
    print("selftest: ok")


run.cmd_selftest = selftest

if __name__ == "__main__":
    sys.argv[0] = str(HERE / "docs-pass.py")
    commands = {"selftest": selftest}
    if len(sys.argv) > 1 and sys.argv[1] in commands:
        commands[sys.argv[1]](None)
    else:
        run.main()
