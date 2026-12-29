#!/usr/bin/env python3
"""rest-cost.py ROUNDS NAME=SCOOT NAME=SCOOT...: what it costs a headless scoot to know who has the
pointer, by its processor time, with 1 and 8 windows, a menu open and the pointer on it: a commit
that changes nothing, a commit that says the same place for input once more and one that says
another, a motion (with its command on the control socket) and a step to the next column. All are up
at once and measured in turns; medians, and the first against each other with a sign test. WINDOWS=8: only with so many. ROWS=FILE keeps every round."""
import importlib.util, json, math, os, statistics, struct, sys
HERE = os.path.dirname(os.path.abspath(__file__)); rounds, given = int(sys.argv[1]), [x.split('=', 1) for x in sys.argv[2:]]; sys.argv = ['x', given[0][1]]
sys.path.insert(0, HERE + '/..'); import shipped; shipped.start(dict(given))
spec = importlib.util.spec_from_file_location('talk', HERE + '/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
N, MANY = 200, 2000
WHAT = ('ns a commit', 'ns a commit with the same input', 'ns a commit with other input', 'ns a motion', 'ns a step to a column')

def spent(w): return sum(int(open(f'/proc/{w.proc.pid}/task/{t}/schedstat').read().split()[0]) for t in os.listdir(f'/proc/{w.proc.pid}/task'))

class Session:
    def __init__(self, scoot, windows):
        self.w = w = talk.World(scoot, '[animation]\nenabled = false\n'); self.c = c = w.client('w')
        for i in range(windows): s = c.window(f'w{i}')
        self.s = s; comp = c.compositor; self.places = []
        for r in ((0, 0, 4000, 4000), (0, 0, 4001, 4000)): x = comp.create_region(); x.add(*r); self.places.append(x)
        c.bind('wl_seat').get_pointer(); w.move(640, 400)
        q = c.shell.create_positioner(); q.set_size(60, 60); q.set_anchor_rect(300, 200, 1, 1); q.set_gravity(8)
        m = comp.create_surface(); x = c.shell.get_xdg_surface(m); x.get_popup(s.xdg, q); m.commit(); c.sync(); w.still(); c.sync()
        x.ack_configure(c.value(x.label, 'configure')); m.attach(c.buffer(60, 60, 0xffffffff), 0, 0); m.commit(); c.sync(); w.still()
        s.set_input_region(self.places[0]); s.commit(); c.sync()
    def sent(self, *each):
        """MANY times what `each` gives, sent at once, and an answer."""
        data = b''.join(b''.join(struct.pack('=II', self.s.id, 8 + 4 * len(a) << 16 | op) + struct.pack(f'={len(a)}I', *a) for op, *a in f(i)) for i in range(MANY) for f in each)
        t = spent(self.w); self.c.sock.sendall(data); self.c.sync(); return (spent(self.w) - t) / MANY
    def asked(self, of):
        data = ''.join(json.dumps(of(i)) + '\n' for i in range(N)); t = spent(self.w); self.w.file.write(data); self.w.file.flush()
        for _ in range(N):
            if json.loads(self.w.file.readline()).get('type') == 'error': sys.exit('refused')
        self.c.sync(); return (spent(self.w) - t) / N
    def costs(self):
        a, b = (x.id for x in self.places); out = (self.sent(lambda i: [(6,)]), self.sent(lambda i: [(5, a), (6,)]), self.sent(lambda i: [(5, (b, a)[i % 2]), (6,)]),
            self.asked(lambda i: dict(type='pointer_move', x=600 + i % 7, y=400)),
            self.asked(lambda i: dict(type='action', action='focus_column', direction='left' if i // 4 % 2 else 'right')))
        self.c.log.clear(); self.c.got.clear(); return out

def chance(won, of): return min(1, 2 * sum(math.comb(of, k) for k in range(max(won, of - won), of + 1)) / 2 ** of)

kept = {}
for windows in map(int, os.environ.get('WINDOWS', '1 8').split()):
    all = [(n, Session(b, windows), []) for n, b in given]
    for i in range(rounds + 1):
        for n, s, rows in all[i % len(all):] + all[:i % len(all)]:
            r = s.costs()
            if i: rows.append(r)
    for k, what in enumerate(WHAT):
        kept[f'{windows} windows, {what}'] = {n: [r[k] for r in rows] for n, _, rows in all}
        first = [r[k] for r in all[0][2]]; line = f'{windows} windows, {what}: {all[0][0]} {statistics.median(first):.0f}'
        for n, _, rows in all[1:]:
            xs = [r[k] for r in rows]; won = sum(x < y for x, y in zip(first, xs)); line += f', {n} {statistics.median(xs):.0f} ({won} of {rounds} won, p {chance(won, rounds):.2g})'
        print(line, flush=True)
    for _, s, _ in all: s.w.end()
if os.environ.get('ROWS'): json.dump(kept, open(os.environ['ROWS'], 'w'))
