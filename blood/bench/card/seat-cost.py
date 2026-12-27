#!/usr/bin/env python3
"""What scoot --tty costs on the pretended machine: processor time and memory,
two compositors by turns. The stand-in's own work in the process is in it, and
Rust's is a little more: its system calls come to it by way of a signal.

    STANDIN_SO=/tmp/standin.so seat-cost.py RUST BLOOD [ROUNDS]
"""
import os
import statistics
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "standin"))
from machine import Connector, modes
from room import Room


def ticks(p):
    x = open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()
    return (int(x[11]) + int(x[12])) * 10


def pss(p):
    return next(int(l.split()[1]) for l in open(f"/proc/{p}/smaps_rollup") if l.startswith("Pss:")) / 1024


def once(program):
    said = {}
    r = Room(program, connectors=[Connector(70, "DP", 1, 7, modes("1920x1080*")), Connector(82, "HDMI-A", 1, 7, modes("1280x720*"))])
    try:
        m, p = r.machine, r.pid()

        def during(name, act):
            m.flips.clear()
            before = ticks(p)
            act()
            said[name + ", ms"] = ticks(p) - before
            said[name + ", frames"] = sum(m.flips.values())

        said["start, ms"] = ticks(p)
        r.foot("still")
        time.sleep(1)
        during("idle for 5 s", lambda: time.sleep(5))

        def move():
            for i in range(600):
                m.point(0.1 + 0.3 * (i % 100) / 100, 0.5)
                time.sleep(0.004)
        during("600 pointer moves in 2.5 s", move)
        said["memory at rest, MB"] = round(pss(p), 1)
        m.point(0.9, 0.05)
        m.click()
        r.foot("busy", "while :; do echo $((n+=1)); sleep 0.005; done")
        during("a busy window for 5 s", lambda: time.sleep(5))
        said["memory busy, MB"] = round(pss(p), 1)
        r.kill_others()
    finally:
        r.stop()
        r.clear()
    return said


rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 3
all = {p: [] for p in sys.argv[1:3]}
for _ in range(rounds):
    for p in all:
        all[p].append(once(p))
print("load", os.getloadavg()[0])
for name in all[sys.argv[1]][0]:
    print(f"{name:36}", *(f"{statistics.median(x[name] for x in all[p]):9} ({min(x[name] for x in all[p])} to {max(x[name] for x in all[p])})" for p in all))
