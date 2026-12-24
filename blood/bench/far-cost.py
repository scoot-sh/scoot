#!/usr/bin/env python3
"""What a client that is a pointer and a keyboard costs the compositor: its
processor time for 5000 of each, in microseconds for one, and its memory.
    far-cost.py RUST_SCOOT BLOOD_SCOOT [ROUNDS]"""
import glob, importlib.util, os, statistics, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location('talk', HERE + '/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
import compositor_remote_scenes as far

def one(scoot):
    w = talk.World(scoot, far.ON); a = far._app(w); f = far._hands(w, keys=far._map()); got = {}
    def spent(): return sum(int(open(p).read().split()[0]) for p in glob.glob(f'/proc/{w.proc.pid}/task/*/schedstat')) / 1000
    def drive(name, n, g):
        w.still(); t = spent()
        for i in range(n // 50):
            for k in range(50): g(i * 50 + k)
            f.sync(); a.sync(); a.log.clear()
        got[name] = (spent() - t) / n
    drive('moves', 5000, lambda i: (f.p.motion_absolute(1, i % 97, i % 89, 100, 100), f.p.frame()))
    drive('keys', 5000, lambda i: f.k.key(1, 30, 1 - i % 2))
    drive('wheel', 5000, lambda i: (f.p.axis_source(0), f.p.axis_discrete(1, 0, 15, 1), f.p.frame()))
    drive('keymaps', 200, lambda i: far._give(f.k, far._map()))
    got['pss KB'] = next(int(l.split()[1]) for l in open(f'/proc/{w.proc.pid}/smaps_rollup') if l.startswith('Pss:'))
    if w.proc.poll() is not None or f.gone or a.gone: sys.exit(f'{scoot}: something died')
    w.end(); return got

scoots = sys.argv[1:3]; rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 5
sys.argv[1:] = scoots[:1]
runs = [[], []]
for _ in range(rounds):
    for r, s in zip(runs, scoots): r.append(one(s))
print(f'{"":10}{"Rust":>9}{"Blood":>9}   medians of {rounds}, load {os.getloadavg()[0]:.0f}')
for n in runs[0][0]: print(f'{n:10}' + ''.join(f'{statistics.median(x[n] for x in r):9.1f}' for r in runs))
