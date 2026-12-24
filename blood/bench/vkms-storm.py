#!/usr/bin/env python3
"""Takes the seat, the screen, the GPU and the clients away while the GPU feeds
the screen, at every point of a frame, and looks at what the card shows then.
    REFUSE_SO=refuse.so ALSO=/dev/dri/cardN vkms-storm.py SCOOT [points|random|real] [NAME...]
ALSO is vgem's card, for fences that stay open ("sudo modprobe vkms vgem").
points: the compositor is stopped just there (vkms-refuse.c), the thing happens,
and it goes on. random: SEEDS storms (0:4) of all of that without stopping.
real: away and back through the real seatd. SHOW=1 prints the compositor's log.
After each the card must show the last picture, the same as a screenshot, and
every client must be there, with all of its buffers but one, and nothing may
have grown."""
import importlib.util, itertools, os, random, re, signal, socket, struct, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location('screens', HERE + '/vkms-screens.py'); v = importlib.util.module_from_spec(spec); spec.loader.exec_module(v)
d = v.d
SCOOT, WHAT, NAMES = sys.argv[1], (sys.argv[2:] or ['points'])[0], sys.argv[3:]
W, H, RUST = v.W, v.H, 'rust' in SCOOT
BEFORE, AFTER, OPEN = 1000, 1001, 1002
CONFIG = d.QUIET


class Wrong(Exception): pass


def too_long(_, frame):
    where = []
    while frame and len(where) < 6: where.append(f'{frame.f_code.co_name}:{frame.f_lineno}'); frame = frame.f_back
    raise Wrong('it hangs in ' + ' < '.join(where))


signal.signal(signal.SIGALRM, too_long)


class Stage(v.Screen):
    """A compositor on the card whose seat and plug are ours."""

    def __init__(self, how, real=False):
        self.kept = []; self.no = v.Refusals([]); self.where = tempfile.mkdtemp(prefix='blood-dmabuf-seat.', dir='/tmp'); self.seat = None
        env = {'LD_PRELOAD': os.environ['REFUSE_SO'], 'REFUSE': self.no.path}
        if not real:
            open(self.where + '/seatd', 'w').write(f"#!/bin/sh\nexec {sys.executable} -I {HERE}/vkms-seat.py {self.where}/control /dev/dri/{v.CARD}\n"); os.chmod(self.where + '/seatd', 0o755); os.environ['SEATD'] = self.where + '/seatd'
        super().__init__(SCOOT, '--renderer', how, config=CONFIG, env=env)
        if not real: self.seat = socket.socket(socket.AF_UNIX); self.seat.connect(self.where + '/control')
        self.status = next(f'/sys/class/drm/{n}/status' for n in os.listdir('/sys/class/drm') if n.startswith(v.CARD + '-Virtual'))

    def tell_seat(self, word): self.seat.sendall(word.encode()); return self.seat.recv(64).decode().strip()

    def until(self, what, yes, seconds=3):
        end = time.time() + seconds
        while not yes():
            if time.time() > end: raise Wrong(what)
            if self.proc.poll() is not None: raise Wrong('it is gone')
            time.sleep(0.002)

    def is_stopped(self): return open(f'/proc/{self.pid}/stat').read().rsplit(')', 1)[1].split()[0] == 'T'

    def go_on(self):
        try: os.kill(self.pid, signal.SIGCONT)
        except ProcessLookupError: pass  # `until` says so.

    def fence_over(self, yes): self.no.map[4092:4096] = struct.pack('=I', yes)

    def plug(self, yes):
        subprocess.run(['sudo', '-n', 'sh', '-c', f"echo {'detect' if yes else 'off'} > {self.status}; echo change > /sys/class/drm/{v.CARD}/uevent"], check=True)

    def ends(self):
        self.go_on(); self.fence_over(1); self.plug(True); self.see.stdin.close(); self.see.wait(); up = self.proc.poll() is None
        try:
            if up: self.ask_to_end()
            code = self.proc.wait(15)
        except ProcessLookupError: up = False; code = self.proc.wait(15)
        except subprocess.TimeoutExpired: os.kill(self.pid, 9); code = 'it would not end'
        said = self.said(); self.err.close(); v.talk.shutil.rmtree(self.dir, ignore_errors=True); subprocess.run(['sudo', '-n', 'rm', '-rf', self.where]); os.unlink(self.no.path)
        return code if up else f'GONE with {code}', said


class Player:
    """A client with three buffers, of which it uses only those it got back."""

    def __init__(self, w, name, wide, high, full):
        self.w, self.c, self.size = w, d._client(w, name), (wide, high); self.s = d._window(self.c, wide, high)
        if full: self.s.top.set_fullscreen(None); self.c.sync(); w.still(); self.c.sync(); self.s.xdg.ack_configure(self.c.value(self.s.xdg.label, 'configure'))
        self.bs, self.maps, self.free, self.n = [], [], [], 0
        for k in range(3):
            fd, m = d.dmabuf(bytes(wide * high * 4)); self.bs.append(d._params(self.c, (fd, 0, wide * 4)).create_immed(wide, high, d.XR, 0)); self.maps.append(m); self.free.append(k); os.close(fd)

    def hear(self):
        self.c.sync()
        for t, name, _ in self.c.got:
            if name == 'release' and t in self.bs: self.free.append(self.bs.index(t))
        self.c.got.clear()

    def draw(self):
        """Another color; which."""
        end = time.time() + 3
        while not self.free:
            self.hear()
            if time.time() > end: raise Wrong('no buffer came back to the client')
            time.sleep(0.005)
        k = self.free.pop(0); self.n += 1; self.color = bytes((self.n * 37 & 255, self.n * 91 & 255, self.n * 53 + 40 & 255)); self.maps[k][:self.size[0] * self.size[1] * 4] = (self.color + b'\xff') * (self.size[0] * self.size[1])
        self.s.attach(self.bs[k], 0, 0); self.s.damage_buffer(0, 0, 9999, 9999); self.call = self.s.frame(); self.s.commit(); self.c.sock.setblocking(True)

    def leave(self): self.c.sock.close(); self.w.clients.remove(self.c)


# How the frames go. The bystander is there all the time.
WAYS = {'drawn': lambda w: Shm(w), 'client': lambda w: Player(w, 'full', W, H, True), 'window': lambda w: Player(w, 'part', 400, 300, False)}


class Shm(Player):
    """The same in shared memory, which the GPU has to draw."""

    def __init__(self, w):
        self.w, self.c, self.size, self.n = w, w.client('drawn'), (400, 300), 0; self.s = self.c.window('drawn', 0xff000000, (400, 300)); self.call = None

    def draw(self):
        self.n += 1; self.color = bytes((self.n * 37 & 255, self.n * 91 & 255, self.n * 53 + 40 & 255)); b, g, r = self.color
        old, self.b = getattr(self, 'b', None), self.c.buffer(400, 300, 0xff000000 | r << 16 | g << 8 | b); self.s.attach(self.b, 0, 0); self.s.damage_buffer(0, 0, 9999, 9999); self.call = self.s.frame(); self.s.commit(); old and old.destroy()


POINTS = {
    'drawn, not sent': [(v.GL, BEFORE, 1)],
    'before the flip': [(v.CHANGE, BEFORE, 1)],
    'after the flip': [(v.CHANGE, AFTER, 1)],
    'the fence is open': [(v.CHANGE, OPEN, 1), (v.CHANGE, AFTER, 1)],
    'the answer is not read': [(v.CHANGE, AFTER, 1)],
}


def away(w, p, then=lambda: None, other=True, back=True):
    w.tell_seat('away'); then(); w.go_on(); w.until('it does not let go of the seat', lambda: w.tell_seat('acked') == 'yes'); w.fence_over(1)
    def clear():
        try: return not any(q['type'] == 0 for q in w.screen()[1]['planes'])
        except (ValueError, IndexError): return True  # Nothing is on.
    w.until("a window's plane stays over whoever has the screen next", clear, 1)
    if other: w.tell_seat('other'); time.sleep(0.05); w.tell_seat('leave')
    if back: w.tell_seat('back')


def unplugged(w, p): w.plug(False); w.go_on(); time.sleep(0.15); w.fence_over(1); time.sleep(0.1); w.plug(True); time.sleep(0.1)


def plugged_again(w, p): w.plug(False); w.plug(True); w.go_on(); time.sleep(0.05); w.fence_over(1)


def both(w, p):
    away(w, p, then=lambda: w.plug(False), back=False); time.sleep(0.05); w.tell_seat('back'); time.sleep(0.1); w.plug(True); time.sleep(0.1)


def left(w, p): p.leave(); w.go_on(); time.sleep(0.05); w.fence_over(1)


def left_away(w, p): away(w, p, then=p.leave)


def dark(w, p):
    w.go_on(); out = w.ask(type='outputs')['outputs'][0]['id']; w.ask(type='output_power', output=out, on=False); time.sleep(0.05); w.fence_over(1); time.sleep(0.05); w.ask(type='output_power', output=out, on=True)


def reset(w, p): w.no.add(v.GL, 0x0507, 1); w.go_on(); time.sleep(0.05); w.fence_over(1)


def stolen(w, p): w.tell_seat('steal'); w.go_on(); time.sleep(0.1); w.fence_over(1); time.sleep(0.2); w.tell_seat('mend')


def nothing(w, p): w.go_on(); time.sleep(0.05); w.fence_over(1)


HAPPENS = {'nothing': nothing, 'away': away, 'away, nobody else there': lambda w, p: away(w, p, other=False), 'unplugged': unplugged, 'unplugged and plugged': plugged_again, 'away and unplugged': both, 'the client leaves': left, 'the client leaves while away': left_away, 'dark': dark, 'stolen': stolen, 'reset': reset, 'reset while away': lambda w, p: away(w, p, then=lambda: w.no.add(v.GL, 0x0507, 1))}
LAST = ('reset', 'reset while away')  # The CPU draws after that.


def ready(w, ps, by, way):
    """Until every buffer was used once."""
    for _ in range(4):
        for p in [*ps, by]: p.draw()
        w.still(20)
    return right(w, ps, by, way)


def right(w, ps, by, way):
    """Everything is as if nothing had happened."""
    for p in [*ps, by]: p.draw()
    time.sleep(0.05); end = time.time() + 3
    while True:
        try: p, facts = w.screen()
        except ValueError:
            if time.time() > end: raise Wrong('the screen is dark')
            time.sleep(0.05); continue
        shot = w.pixels(cursor=True); n, most = v.apart(p, shot); seen = [bytes(reversed(x.color)) in p for x in ([*ps] if way == 'client' and ps else [*ps, by])]
        if not most and facts['kernel agrees'] and facts['still'] and all(seen): break
        if time.time() > end: raise Wrong(f"the screen is not right: {n} by {most} from the screenshot, the kernel {'agrees' if facts['kernel agrees'] else 'differs'}, still {facts['still']}, the last colors are there: {seen}, planes {[(q['type'], q['FB_ID']) for q in facts['planes']]}")
        time.sleep(0.05)
    for x in [*ps, by]:
        end = time.time() + 2
        while True:
            x.c.sync()
            if x.c.gone: raise Wrong(f"client {x.c.name} was cut off: {x.c.last.get(('wl_display', 'error'))}")
            if any(t is x.call for t, _, _ in x.c.got): break
            if way == 'client' and x is by and ps: break  # It is behind the other.
            if time.time() > end: raise Wrong(f'client {x.c.name} is not told that its frame was shown')
            time.sleep(0.01)
        if hasattr(x, 'bs'):
            end = time.time() + 2; x.hear()
            while len(x.free) < 2 and time.time() < end: time.sleep(0.02); x.hear()
            if len(x.free) != 2: raise Wrong(f'client {x.c.name} has {len(x.free)} of its buffers back')
        else: x.c.got.clear()
    held = [os.readlink(f'/proc/{w.pid}/fd/{n}') for n in os.listdir(f'/proc/{w.pid}/fd')]; w.kept.append(sorted(re.sub(r'\d{3,}', '', h) for h in held)); return len(held), facts['frames']


def grown(w, base, after):
    """What there is more of than when nothing had happened."""
    if after[0] <= base[0] and after[1] <= base[1]: return ''
    new = list(w.kept[-1]); [new.remove(x) for x in w.kept[0] if x in new]; return f'descriptors and framebuffers were {base} and are {after}: {new}'


def points():
    bad = tried = 0
    for way, (what, happens) in itertools.product(WAYS, HAPPENS.items()):
        w = None
        for point, rules in POINTS.items():
            name = f'{way}, {point}, {what}'
            if NAMES and not any(n in name for n in NAMES): continue
            wrong = ''; tried += 1; same = ''; began = time.time(); signal.alarm(60)
            try:
                if w is None: w = Stage('gpu'); by = Shm(w); p = WAYS[way](w); base = None
                if p is None: p = WAYS[way](w)
                base = base or ready(w, [p], by, way)
                w.fence_over(0); w.no.map[:512] = bytes(512); w.no.n = 0
                for r in rules: w.no.add(*r)
                if point.startswith('drawn'): by.draw()
                p.draw()
                try: w.until('no stop', w.is_stopped, 0.6)
                except Wrong: same = 'no such point'; w.no.map[:512] = bytes(512); time.sleep(0.02); w.go_on()
                if point.startswith('the answer'): time.sleep(0.04)
                happens(w, p)
                if 'leaves' in what: p = None
                after = right(w, [p] if p else [], by, way if p else 'drawn')
                if p is None: p = WAYS[way](w); after = ready(w, [p], by, way)
                if what not in LAST: wrong = grown(w, base, after)
            except (Wrong, OSError, ValueError, RuntimeError, v.talk.Gone) as e: wrong = f'{type(e).__name__}: {e}'
            signal.alarm(0); bad += bool(wrong); print(f"{name} | {same or 'stopped there'} | {time.time() - began:.1f} s | {'WRONG: ' + wrong if wrong else 'right'}", flush=True)
            if wrong or what in LAST or NAMES and os.environ.get('SHOW'): code, said = w.ends(); print(f'     ended with {code}\n' + '\n'.join('     ' + l for l in said.splitlines()[-12:]) if wrong or os.environ.get('SHOW') else '', end='\n' if wrong or os.environ.get('SHOW') else ''); w = None
        if w:
            code, said = w.ends()
            if code != 0: bad += 1; print(f'{way}, {what}: ended with {code} WRONG')
            if what not in LAST and 'through memory' in said: print('     it says: ' + next(l for l in said.splitlines() if 'through memory' in l))
    print(f'{bad} of {tried} wrong'); return bad


def storm(seed):
    """All of it in any order and at any time, for eight seconds."""
    r = random.Random(seed); w = Stage('gpu'); by = Shm(w); ps = {}; done = []; plugged, here = True, True; base = ready(w, [], by, 'drawn'); end = time.time() + 8
    try:
        while time.time() < end:
            for p in ps.values(): p.hear(); p.free and r.random() < .8 and p.draw()
            by.draw(); what = r.choice(['away', 'back', 'back', 'plug', 'plug', 'come', 'come', 'go', 'point', 'point', 'wait', 'wait', 'wait', 'capture'])
            if what == 'away' and here: w.tell_seat('away'); here = False; r.random() < .5 and w.tell_seat('acked') == 'yes' and w.tell_seat('other') == 'ok' and w.tell_seat('leave')
            elif what == 'back' and not here: here = w.tell_seat('back') == 'ok'
            elif what == 'plug': plugged = not plugged; w.plug(plugged)
            elif what == 'come' and len(ps) < 2: way = r.choice(['client', 'window']); way not in ps and ps.update({way: WAYS[way](w)})
            elif what == 'go' and ps: ps.pop(r.choice(list(ps))).leave()
            elif what == 'point': w.move(r.randrange(W), r.randrange(H))
            elif what == 'capture': w.pixels(cursor=r.random() < .5)
            done.append(what); time.sleep(r.random() * 0.04)
        if not plugged: w.plug(True)
        w.until('it does not let go', lambda: here or w.tell_seat('acked') == 'yes'); here or w.tell_seat('back'); time.sleep(0.3)
        if 'client' in ps and 'window' in ps: ps.pop('window').leave()
        right(w, list(ps.values()), by, 'client' if 'client' in ps else 'drawn')
        for p in ps.values(): p.leave()
        after = right(w, [], by, 'drawn'); wrong = grown(w, base, after)
        if 0 < after[0] - base[0] < 2 and after[1] <= base[1] and wrong.endswith("['/dmabuf:']"):
            # Mesa's software driver keeps a hold on one texture that it drew last
            # (its descriptor, not ours). One stays one, however many come and go.
            for k in range(6): q = WAYS[('client', 'window')[k % 2]](w); [(q.draw(), by.draw(), w.still(20)) for _ in range(1 + k % 3)]; q.leave(); more = right(w, [], by, 'drawn')
            wrong = grown(w, after, more)
    except (Wrong, OSError, ValueError, RuntimeError, v.talk.Gone) as e: wrong = f'{type(e).__name__}: {e} after {" ".join(done[-12:])}'
    code, said = w.ends(); wrong = wrong or ('' if code == 0 else f'it ended with {code}') or ('it gave up on the GPU' if 'through memory' in said else '')
    print(f"storm {seed} | {len(done)} things | {'WRONG: ' + wrong if wrong else 'right'}", flush=True)
    if wrong or os.environ.get('SHOW'): print('\n'.join('     ' + l for l in said.splitlines()[-14:]))
    return bool(wrong)


def real():
    """Another client of the real seatd takes its turn, and leaves."""
    w = Stage('gpu', real=True); by = Shm(w); p = WAYS['client'](w); bad = 0; ready(w, [p], by, 'client'); inside = subprocess.run(['pgrep', '-f', f'^{SCOOT} --tty --socket {w.dir}/s'], capture_output=True, text=True).stdout.split()[0]
    thief = 'import socket,struct,time,sys; s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); s.sendall(struct.pack("=HH",1,0)); n=0\nwhile n<2:\n  b=s.recv(4096)\n  n+=b.count(struct.pack("=HH",0x8006,0))+b.count(struct.pack("=H",0x8001)); print(b,flush=True)\ntime.sleep(.2)'
    try:
        for i in range(8):
            before = right(w, [p], by, 'client'); t = subprocess.Popen(['sudo', '-n', sys.executable, '-I', '-c', thief, f'/proc/{inside}/root/run/seatd.sock'], stdout=subprocess.PIPE, text=True); t.stdout.readline(); p.draw(); time.sleep(0.004 * i); w.ask(type='key', keys='ctrl+alt+F2'); out = t.communicate(timeout=5)[0]
            after = right(w, [p], by, 'client'); print(f'real seat, turn {i} | the other had it: {"x06" in out} | {before} {after} | right'); bad += 'x06' not in out or after > before
    except (Wrong, OSError, ValueError, RuntimeError, subprocess.TimeoutExpired, v.talk.Gone) as e: bad += 1; print(f'real seat | WRONG {type(e).__name__}: {e}')
    code, said = w.ends(); print('\n'.join('     ' + l for l in said.splitlines()[-12:])); return bad or code != 0


if __name__ == '__main__':
    if WHAT == 'points': bad = points()
    elif WHAT == 'random': a, b = map(int, os.environ.get('SEEDS', '0:4').split(':')); bad = sum(storm(s) for s in range(a, b))
    else: bad = real()
    sys.exit(bool(bad))