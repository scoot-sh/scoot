#!/usr/bin/env python3
"""crowd-cost.py SCOOT [HELD...]: what a turn costs a headless scoot beside HELD (5 50 1000)
connections that say nothing: its processor time and the wait of one client that asks again and
again, then the same of a session in which a window draws at every frame. ROUNDS=n: how many asks.
VS=OTHER PAIRS=n: the two in turns, n times, with a sign test on the pairs. RAW, a file that keeps
the pairs of several runs."""
import importlib.util, json, math, os, resource, socket, statistics, struct, sys, time
HERE = os.path.dirname(os.path.abspath(__file__)); args = sys.argv[1:]; sys.argv = ['x', args[0]]
sys.path.insert(0, HERE + '/..'); import shipped; shipped.start({'it': args[0], **({'the other': os.environ['VS']} if 'VS' in os.environ else {})}, save=os.environ.get('RAW'))
spec = importlib.util.spec_from_file_location('talk', HERE + '/../compositor/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
n = int(os.environ.get('ROUNDS', 20000)); resource.setrlimit(resource.RLIMIT_NOFILE, (4096, resource.getrlimit(resource.RLIMIT_NOFILE)[1]))

def spent(w): return sum(int(open(f'/proc/{w.proc.pid}/task/{t}/schedstat').read().split()[0]) for t in os.listdir(f'/proc/{w.proc.pid}/task'))

def asks(w):
    """wl_display.sync, the id used again once it is free; a python that does no more than that."""
    s = socket.socket(socket.AF_UNIX); s.connect(w.dir + '/wayland-1'); ask = struct.pack('=III', 1, 12 << 16, 2); waits = []; c = spent(w)
    for _ in range(n):
        t = time.perf_counter_ns(); s.sendall(ask); have = 0
        # done and delete_id, of 12 bytes each.
        while have < 24:
            got = len(s.recv(4096)); have += got
            if not got: sys.exit('cut off')
        waits.append(time.perf_counter_ns() - t)
    c = spent(w) - c; waits.sort(); s.close()
    return c / n / 1000, waits[n // 2] / 1000, waits[n * 99 // 100] / 1000

def calls(w):
    """One question to the control socket on a connection of its own, as `scoot msg` asks."""
    path = next(os.path.join(w.dir, f) for f in sorted(os.listdir(w.dir)) if f == 's' or f.endswith('.sock')); m = n // 5; c = spent(w)
    for _ in range(m):
        x = socket.socket(socket.AF_UNIX); x.connect(path); x.sendall(b'{"type":"version"}\n'); x.recv(4096); x.close()
    return (spent(w) - c) / m / 1000

def draws(w, c, s, secs=4):
    """Every frame another picture; milliseconds of a second, and frames."""
    a, b = c.buffer(300, 200, 0xff000000), c.buffer(300, 200, 0xffffffff); frames = 0; cost = spent(w); end = time.time() + secs
    while time.time() < end:
        cb = s.frame(); s.attach(a, 0, 0); s.damage_buffer(0, 0, 300, 200); s.commit(); a, b = b, a; frames += 1
        while cb.id in c.things and c.things[cb.id] is cb and not c.gone: c.hear(1)
        c.log.clear(); c.got.clear()
    return (spent(w) - cost) / secs / 1e6, frames / secs

class Session:
    """A scoot with a window and `held` connections that say nothing."""
    def __init__(self, scoot, held):
        self.w = w = talk.World(scoot); self.c = w.client('w'); self.s = self.c.window(); self.held = []
        for _ in range(held):
            x = socket.socket(socket.AF_UNIX); x.connect(w.dir + '/wayland-1'); x.sendall(struct.pack('=III', 1, 12 << 16 | 1, 2)); self.held.append(x); x.recv(8)
        w.still()
    def idle(self): c = spent(self.w); time.sleep(1); return (spent(self.w) - c) / 1e6
    def costs(self, secs):
        """An answer, its wait, the slowest hundredth's; a window that draws; a call; its frames."""
        cost, half, late = asks(self.w); busy, frames = draws(self.w, self.c, self.s, secs)
        return cost, half, late, busy, calls(self.w), frames
    def end(self):
        for x in self.held: x.close()
        self.w.end()

def chance(won, of):
    """Two-sided sign test."""
    return min(1, 2 * sum(math.comb(of, k) for k in range(max(won, of - won), of + 1)) / 2 ** of)

def duel(held, other, pairs, raw):
    """Both are up at once and measured in short turns, so that what else the machine does hits
    both; new ones after every ten pairs."""
    rows = [json.loads(l) for l in open(raw)] if raw and os.path.exists(raw) else []; rows = [r for r in rows if r[0] == held]
    for i in range(pairs):
        if i % 10 == 0:
            if i: ours.end(); theirs.end()
            ours, theirs = Session(args[0], held), Session(other, held)
        two = [s.costs(.5) for s in ((ours, theirs) if i % 2 == 0 else (theirs, ours))]
        rows.append([held] + (two if i % 2 == 0 else two[::-1]))
        if raw: open(raw, 'a').write(json.dumps(rows[-1]) + '\n')
    ours.end(); theirs.end()
    for at, what in enumerate(('us of work for an answer', 'us until it is there', 'us, the slowest hundredth', 'ms/s with a window that draws', 'us of work for a question that connects first')):
        a, b = ([r[k][at] for r in rows] for k in (1, 2)); won, even = sum(x < y for x, y in zip(a, b)), sum(x == y for x, y in zip(a, b))
        print(f'{held:5} held: {statistics.median(a):7.2f} against {statistics.median(b):7.2f} {what}: less in {won} of {len(rows)} pairs, p {chance(won, len(rows) - even):.2g}', flush=True)

for held in map(int, args[1:] or ['5', '50', '1000']):
    if os.environ.get('VS'): duel(held, os.environ['VS'], int(os.environ.get('PAIRS', 10)), os.environ.get('RAW')); continue
    s = Session(args[0], held); idle = s.idle(); cost, half, late, busy, call, frames = s.costs(4); s.end()
    print(f'{held:5} held: {cost:6.2f} us of work for an answer, which takes {half:6.1f} us, 99% {late:6.1f}; a window drawing {frames:.0f} times a second {busy:6.2f} ms/s; a question that connects first {call:.1f} us; idle {idle:.2f} ms/s', flush=True)
