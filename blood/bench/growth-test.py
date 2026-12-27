#!/usr/bin/env python3
"""growth-test.py [FOLDER]: whether growth.py tells a leak from room that is kept for the
largest so far. FOLDER: where the growth.py to try is. Runs of 40 minutes, made up after
those of hostile/soak.py: some counts are higher for a minute, and memory jumps."""
import contextlib, io, os, random, subprocess, sys
# In place of this folder, whose growth.py would else do for one that is not there.
sys.path[0] = os.path.realpath(sys.argv[1] if sys.argv[1:] else os.path.dirname(__file__))
from growth import count, judge

R = random.Random(1); OFTEN = 100
def run(jumps, an_hour=0, minutes=40):
    at = [(R.randrange(1, minutes), R.choice([300, 900, 1800, 3000])) for _ in range(jumps)]
    return [14268 + sum(h for t, h in at if t <= i) + an_hour * i // 60 + R.choices([0, 4, 280, 392, 1000], [80, 5, 6, 8, 1])[0] for i in range(minutes)]
def red(y, what="own KB"):
    with contextlib.redirect_stdout(io.StringIO()): return bool(judge([{"scoot": {what: v}} for v in y]))
def often(*how): return sum(red(run(*how)) for _ in range(OFTEN))

# The night of 98d231271, which was red, and the same build for 40 minutes: both were level but for jumps.
NIGHT = [13664, 15552, 15552, 18296, 18300, 18300, 18308, 18308, 18316, 18316, 18604, 18316, 19228, 19516, 20732, 20732, 20732, 20732, 20732, 21124]
LONG = [14436, 15088, 15088, 15480, 15088, 15728, 15728, 16748, 16748] + [19752] * 7 + [20040] + [21740] * 5 + [21744] * 11 + [22136, 21744, 21744, 21744, 22032, 21744]
# A program that takes 4 MB in small pieces, lets go of them below one that stays, and takes them again.
HEAP = """
import sys
def said(): print("x", flush=True); sys.stdin.readline()
said(); a = [bytes(5000) for _ in range(800)]; pin = bytes(3000); said(); a.clear(); said(); a = [bytes(5000) for _ in range(800)]; said()
"""
def used():
    p = subprocess.Popen([sys.executable, "-c", HEAP], env={**os.environ, "PYTHONMALLOC": "malloc"}, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); got = []
    for _ in range(4): p.stdout.readline(); got.append(count(p.pid)["own KB"]); p.stdin.write("\n"); p.stdin.flush()
    p.communicate(); return got
bad = 0
start, full, free, again = used(); fine = full - start > 3500 and free - start < 500 and again - start > 3500; bad += not fine
print(f"{'ok  ' if fine else 'BAD '} 4 MB of the heap in use, free and in use: {full - start}, {free - start} and {again - start} KB more")
for what, got, least, most in (
    ("a night that jumped", red(NIGHT), 0, 0), ("40 minutes that jumped", red(LONG), 0, 0),
    ("level", often(0), 0, 0), ("one jump", often(1), 0, 0), ("two jumps", often(2), 0, 5), ("three jumps", often(3), 0, 10),
    ("1 MB an hour", often(0, 1024), 98, OFTEN), ("1 MB an hour and a jump", often(1, 1024), 98, OFTEN), ("1 MB an hour and two jumps", often(2, 1024), 90, OFTEN),
    ("8 MB an hour", often(0, 8192), 98, OFTEN), ("60 MB an hour", often(0, 61440), OFTEN, OFTEN),
    ("a descriptor every five minutes", red([50 + i // 5 for i in range(40)], "files"), 1, 1), ("as many descriptors as ever", red([50] * 40, "files"), 0, 0)):
    fine = least <= got <= most; bad += not fine
    print(f"{'ok  ' if fine else 'BAD '} {what}: said to grow {int(got)} times, wanted {least} to {most}")
sys.exit(bool(bad))
