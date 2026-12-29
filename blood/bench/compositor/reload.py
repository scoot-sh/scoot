#!/usr/bin/env python3
"""reload.py ROUNDS NAME=SCOOT...: how long scoot takes to read its settings again, in ms by the
clock, from the request on the control socket until the answer, which comes when all is in use.

  the same       nothing changed
  a gap          [layout] gap is another each time
  a look         the look that is worn has another ground and ring each time

Each round starts every program anew, headless, in folders of its own, in an order by chance, and
asks 15 times for each case on a connection that is there; the median is that round's number. Told
are the medians over the rounds, the best, and in how many rounds each was sooner than the first,
with a sign test. ROWS=FILE keeps every round. The answers must name the same settings, or the run fails."""
import json, math, os, random, shutil, signal, socket, statistics, subprocess, sys, tempfile, time
sys.path.append(os.path.dirname(os.path.abspath(__file__)) + "/.."); import shipped, stopped
if len(sys.argv) < 3 or not sys.argv[1].isdigit(): sys.exit(__doc__)
ROUNDS = int(sys.argv[1]); WHO = {a.split("=", 1)[0]: os.path.realpath(a.split("=", 1)[1]) for a in sys.argv[2:]}
for path in WHO.values():
    if not os.access(path, os.X_OK): sys.exit(f"no program: {path}")
shipped.start(WHO)
CASES = ("the same", "a gap", "a look")
WANT = {"the same": [], "a gap": ["layout.gap"], "a look": ["appearance.background_color", "appearance.focus_ring_active_color"]}
TIMES = 15


def put(path, text):
    # As editors do: another file in its place.
    with open(path + ".new", "w") as f: f.write(text)
    os.rename(path + ".new", path)


def one(program):
    d = tempfile.mkdtemp(prefix="reload."); os.makedirs(d + "/c/scoot"); os.makedirs(d + "/state/scoot/worn")
    config, look = d + "/c/scoot/config.toml", d + "/state/scoot/worn/scoot.toml"
    def gap(n): put(config, f"[layout]\ngap = {n}\n")
    def wear(n): put(look, f'[appearance]\nbackground_color = "#10203{n}"\nfocus_ring_active_color = "#40506{n}"\n')
    put(d + "/state/scoot/worn/render.json", '{"name":"worn","source_hash":"1"}\n')
    gap(9); wear(0); os.symlink(d + "/state/scoot/worn", d + "/state/scoot/look")
    env = {"PATH": os.environ["PATH"], "HOME": d, "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/c", "XDG_STATE_HOME": d + "/state"}
    p = subprocess.Popen([program, "--headless", "--socket", d + "/s"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, preexec_fn=stopped.tied())
    try:
        until = time.monotonic() + 20
        while True:
            s = socket.socket(socket.AF_UNIX)
            try: s.connect(d + "/s"); break
            except OSError:
                s.close()
                if p.poll() is not None or time.monotonic() > until: sys.exit(f"{program} does not listen")
                time.sleep(.002)
        s.settimeout(20); lines = s.makefile()
        def ask():
            t = time.perf_counter(); s.sendall(b'{"type":"reload"}\n'); a = lines.readline(); return (time.perf_counter() - t) * 1e3, json.loads(a)
        time.sleep(.1); ask(); out = {}
        for case in CASES:
            took = []
            for i in range(TIMES):
                if case == "a gap": gap(10 + i % 2)
                if case == "a look": wear(1 + i % 2)
                ms, said = ask(); took.append(ms)
                if said.get("type") != "reloaded" or sorted(said["applied"]) != WANT[case]: sys.exit(f"{program}, {case}: {said}")
                # What it draws for that is over before the next.
                time.sleep(.02)
            out[case] = statistics.median(took)
        return out
    finally:
        p.terminate(); p.wait(20); shutil.rmtree(d, ignore_errors=True)


for sig in (signal.SIGTERM, signal.SIGHUP): signal.signal(sig, lambda *_: sys.exit(1))
rows = {k: [] for k in WHO}
for r in range(ROUNDS):
    order = list(WHO); random.shuffle(order)
    for k in order: rows[k].append(one(WHO[k]))
first = next(iter(WHO))
if os.environ.get("ROWS"): json.dump({case: {k: [x[case] for x in rows[k]] for k in WHO} for case in CASES}, open(os.environ["ROWS"], "w"))
for case in CASES:
    print(case)
    for k in WHO:
        v = [x[case] for x in rows[k]]; line = f"  {k:12} {statistics.median(v):7.3f}  best {min(v):7.3f}"
        if k != first:
            pairs = [(a[case], b[case]) for a, b in zip(rows[first], rows[k]) if a[case] != b[case]]; n = len(pairs); w = sum(b < a for a, b in pairs)
            line += f"  sooner than {first} in {w} of {n}, p = {min(1, 2 * sum(math.comb(n, i) for i in range(max(w, n - w), n + 1)) / 2 ** n):.2g}"
        print(line)
