#!/usr/bin/env python3
"""others-wait.py ROUNDS NAME=SCOOT...: how long a program waits for an answer while another keeps
scoot drawing the heaviest frames there are, in ms: the scenes "layers_*" of hostile/wire.py.

An answer goes out between two frames, so a question waits for the frame that is being drawn. Who asks
again a few ms after each answer keeps step with the frames: in one run nearly all questions wait, in the
next nearly none. Here the questions come at moments by chance, one at a time, as they do in wire.py,
which asks on without waiting for the answer and only says whether a limit is kept. Told are, over all rounds, the mean, the median, the 95th
percentile and the share over 5 ms, and in how many rounds the mean was less than the first's. ROWS=FILE keeps the mean of every round."""
import json, math, os, random, statistics, sys, time
if len(sys.argv) < 3 or not sys.argv[1].isdigit(): sys.exit(__doc__)
ROUNDS = int(sys.argv[1]); WHO = {a.split("=", 1)[0]: os.path.realpath(a.split("=", 1)[1]) for a in sys.argv[2:]}
for path in WHO.values():
    if not os.access(path, os.X_OK): sys.exit(f"no program: {path}")
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "hostile")); sys.path.insert(0, sys.path[0] + "/..")
import shipped, storms, wire
shipped.start(WHO)
SCENES = ("layers_plain", "layers_stretched", "layers_turned"); took = []


def ask(w, o, seconds, *_, **__):
    """In the place of storms.waits()."""
    end = time.time() + seconds
    while time.time() < end:
        time.sleep(random.uniform(0, .06)); t = time.perf_counter(); cb = o.display.sync(); o.syncs = {cb.label}; until = time.time() + 30
        while cb.label in o.syncs and not o.gone and time.time() < until: o.hear(.5)
        if o.gone or cb.label in o.syncs: raise RuntimeError("no answer")
        took.append((time.perf_counter() - t) * 1e3)


wire.waits = ask
rows = {(s, k): [] for s in SCENES for k in WHO}
for r in range(ROUNDS):
    order = list(WHO); random.shuffle(order)
    for k in order:
        talk = storms.load(WHO[k])
        for s in SCENES:
            took.clear(); faults, _ = storms.play(talk, WHO[k], getattr(wire, s))
            if faults or not took: sys.exit(f"{k}, {s}: {faults or 'nobody asked'}")
            rows[s, k].append(list(took))
first = next(iter(WHO))
if os.environ.get("ROWS"): json.dump({s: {k: [statistics.mean(x) for x in rows[s, k]] for k in WHO} for s in SCENES}, open(os.environ["ROWS"], "w"))
for s in SCENES:
    print(s)
    for k in WHO:
        v = sorted(x for r in rows[s, k] for x in r); n = len(v)
        line = f"  {k:12} mean {sum(v) / n:6.1f}  median {v[n // 2]:6.1f}  95th {v[n * 95 // 100]:6.1f}  over 5 ms {100 * sum(x > 5 for x in v) / n:3.0f} %  of {n}"
        if k != first:
            m = ROUNDS; w = sum(statistics.mean(b) < statistics.mean(a) for a, b in zip(rows[s, first], rows[s, k]))
            line += f"  less than {first} in {w} of {m}, p = {min(1, 2 * sum(math.comb(m, i) for i in range(max(w, m - w), m + 1)) / 2 ** m):.2g}"
        print(line)
