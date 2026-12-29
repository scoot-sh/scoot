#!/usr/bin/env python3
"""plants-parts-test.py: every planted bug is in exactly one part of the night's, and no part takes too long.

The parts are those that .github/workflows/blood-nightly.yml asks for. How long one takes is worked out from
what a bug of each package took in a night (bench/plants, TAKES). The job is ended at its own limit: a part
that was, at 180 minutes, left a dozen bugs untried on December 28, 2026."""
import collections, importlib.machinery, importlib.util, os, re, subprocess, sys

HERE = os.path.dirname(os.path.realpath(__file__)); PLANTS = os.environ.get("PLANTS") or HERE + "/plants"
NIGHT = open(HERE + "/../../.github/workflows/blood-nightly.yml").read()
MOST = 75  # Minutes as they are worked out. Those of December 28 took up to a third longer, and 100 is what one should take.


def part(k, n, jobs):
    said = subprocess.run([sys.executable, PLANTS, "--list", "--part", f"{k}/{n}", "--jobs", jobs], capture_output=True, text=True)
    lines = said.stdout.splitlines()
    if said.returncode or not lines: sys.exit(f"FAILED plants --list --part {k}/{n}: {said.stdout[-300:]}{said.stderr[-300:]}")
    return lines[:-1], int(re.search(r"about (\d+) minutes", lines[-1])[1])


bad = []
asked = re.search(r'bench/plants --storms --part "\$PART/(\d+)" --jobs (\d+)', NIGHT)
job = re.search(r"^  plants:\n.*?(?=^  \S)", NIGHT, re.M | re.S)
if not asked or not job: sys.exit("FAILED blood-nightly.yml plants its bugs in other words than this test knows")
n, jobs = int(asked[1]), asked[2]
matrix = [int(x) for x in re.search(r"part: \[([\d, ]+)\]", job[0])[1].split(",")]
if matrix != list(range(1, n + 1)): bad.append(f"the job runs the parts {matrix}, and asks for each of {n}")
if f"of {n})" not in job[0]: bad.append(f"the job's name does not say that there are {n} parts")
everything = collections.Counter(part(1, 1, jobs)[0])
for of in {n, 1, 2, 7}:
    parts = [part(k, of, jobs) for k in range(1, of + 1)]
    if sum((collections.Counter(p) for p, _ in parts), collections.Counter()) != everything: bad.append(f"in {of} parts a bug is missing, or in two of them")
    if of == n: long = [m for _, m in parts]
if max(long) > MOST: bad.append(f"a part takes about {max(long)} minutes, more than {MOST}: more parts in blood-nightly.yml")
# A night that is much slower than it was thought says so, and which package it is.
sys.dont_write_bytecode = True; way = sys.path[:]
file = importlib.machinery.SourceFileLoader("plants", PLANTS); plants = importlib.util.module_from_spec(importlib.util.spec_from_loader("plants", file))
file.exec_module(plants); sys.path[:] = way
usual = {"scootbar": [plants.OTHERS] * 9, "scoot": [plants.TAKES["scoot"]] * 9}; thought = sum(map(sum, usual.values()))
if plants.slower(usual, thought): bad.append("a night as long as it was thought is called slow")
told = plants.slower({**usual, "scoot": [2 * plants.TAKES["scoot"]] * 9}, thought)
if f"scoot {2 * plants.TAKES['scoot']}, not {plants.TAKES['scoot']}" not in told or "scootbar" in told: bad.append(f"a night whose compositor takes twice as long says: {told or 'nothing'}")
# Jobs that help each other try each bug once, and none sits idle while another has much to do.
some = [p for f in plants.glob.glob(HERE + "/planted/*.txt") for p in plants.read(f)][:300]
shares = plants.Shares(some, 3); clock = [0, 0, 0]; busy = {0, 1, 2}; tried = collections.Counter()
while busy:
    k = min(busy, key=clock.__getitem__); p = shares.next(k)
    if p: tried[p.list, p.line] += 1; clock[k] += plants.takes(p) * (1, 1, 5)[k]  # The third is slow.
    else: busy.remove(k)
if tried != collections.Counter((p.list, p.line) for p in some): bad.append("jobs that help each other leave a bug untried, or try one twice")
if max(clock) - min(clock) > 6 * 60: bad.append(f"with one slow job the three end after {clock} seconds")
# What it says of a bug is read again, for the hints and by bloodtest-plants.py: of one in C too.
for p in [p for f in plants.glob.glob(HERE + "/planted/*.txt") for p in plants.read(f)]:
    m = plants.Hints.SAID.search(f"{p.list}:{p.line} {p.path}{' (' + p.what + ')' if p.what else ''}: caught by some.test: of it [3 s]")
    if not m or (m[1], m[2], m[3], m[4] or "", m[6]) != (p.list, str(p.line), p.path, p.what or "", "some.test: of it"): bad.append(f"{p.list}:{p.line} {p.path}: what is said of it is not understood")
print(f"{sum(everything.values())} bugs in {n} parts of about {min(long)} to {max(long)} minutes")
for b in bad: print("FAILED", b)
sys.exit(1 if bad else 0)
