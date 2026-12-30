#!/usr/bin/env python3
"""The same scenes on a screen that vkms pretends, drawn by the CPU, by the GPU,
and by the Rust compositor: what the card shows is read by another program
(vkms-see.py) and must be the same picture, and the same as a screenshot.
    vkms-screens.py RUST_SCOOT BLOOD_SCOOT [SCENE...]
    REFUSE_SO=refuse.so vkms-screens.py RUST_SCOOT BLOOD_SCOOT refusals
    ROUNDS=12 vkms-screens.py BEFORE AFTER frames|first
BEFORE plays twice in each round, which shows how far apart equal programs are.
ONLY="gpu | a client's own buffer" times that row alone.
The second lets the card and the GPU say no (vkms-refuse.c).
Needs sudo, vkms, and SEATD as vkms-room.sh does."""
import atexit, importlib.util, json, os, re, signal, struct, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [HERE, HERE + '/../compositor']
spec = importlib.util.spec_from_file_location('talk', os.path.join(HERE, '../compositor/compositor-talk.py')); talk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(talk)
import compositor_dmabuf_scenes as d

CARD = os.environ.get('CARD') or next(c for c in ('card1', 'card2', 'card3', 'card0') if os.path.exists('/sys/devices/faux/vkms/drm/' + c)); NUMBER = CARD[4:]
W, H = 1024, 768


class Screen(talk.World):
    """A compositor on the card, in the closed room, and the reader beside it."""

    def __init__(self, scoot, *flags, config=os.environ.get('CONFIG', d.QUIET), env={}):
        self.dir = tempfile.mkdtemp(prefix='blood-dmabuf-screen.', dir='/tmp'); os.makedirs(self.dir + '/config/scoot'); open(self.dir + '/config/scoot/config.toml', 'w').write(config)
        env = dict(os.environ, XDG_RUNTIME_DIR=self.dir, XDG_CONFIG_HOME=self.dir + '/config', RUST_LOG='info', NO_COLOR='1', **env); env.pop('WAYLAND_DISPLAY', None); env.pop('SCOOT_SOCKET', None)
        if 'APPLE' in os.environ: env.setdefault('LD_PRELOAD', os.environ['REFUSE_SO'])
        self.err, self.wrong, self.direct = open(self.dir + '/err', 'w'), [], 'gpu' in flags and 'REFUSE' not in env
        self.proc = subprocess.Popen(['bash', HERE + '/vkms-room.sh', scoot, '--tty', '--socket', self.dir + '/s', *flags], env=env, stdout=self.err, stderr=self.err)
        self.clients, self.lines, self.knows, self.scoot, self.shots, self.pid = [], [], [], scoot, [], 0
        atexit.register(self.empty_room); signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
        # Others may have the card for a while.
        end = time.time() + 1800
        while 'the room has ' not in open(self.dir + '/err').read() and time.time() < end and self.proc.poll() is None: time.sleep(0.05)
        end = time.time() + 20
        while not (os.path.exists(self.dir + '/s') and os.path.exists(self.dir + '/wayland-1')) and time.time() < end and self.proc.poll() is None: time.sleep(0.02)
        if not os.path.exists(self.dir + '/s'): raise SystemExit(open(self.dir + '/err').read())
        self.ipc = talk.socket.socket(talk.socket.AF_UNIX); self.ipc.connect(self.dir + '/s'); self.file = self.ipc.makefile('rw')
        self.still(200)
        self.pid = int(subprocess.run(['pgrep', '-f', f'^{re.escape(scoot)} --tty --socket {self.dir}/s'], capture_output=True, text=True).stdout.split()[0])
        self.see = subprocess.Popen(['sudo', '-n', sys.executable, '-I', HERE + '/vkms-see.py', '/dev/dri/' + CARD, NUMBER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); self.see.stdout.readline()

    def screen(self, n=None):
        """What the card shows, as RGB, and how: on the nth screen, or on the only one."""
        self.still(60); time.sleep(0.05)
        self.see.stdin.write(f'see {self.dir}/seen\n'); self.see.stdin.flush(); how = json.loads(self.see.stdout.readline())
        got = []
        for i, s in enumerate(how['screens']):
            p = open(f'{self.dir}/seen{i}', 'rb').read(); out = bytearray(len(p) // 4 * 3)
            for c, to in ((2, 0), (1, 1), (0, 2)): out[to::3] = p[c::4]
            got.append((bytes(out), dict(s, frames=how['frames'])))
        return got[n or 0] if n is not None or len(got) == 1 else got

    def said(self): return re.sub(r'\x1b\[[0-9;]*m', '', open(self.dir + '/err').read())

    def end(self):
        self.see.stdin.close(); self.see.wait()
        up = self.proc.poll() is None
        if up: self.ask_to_end()
        try: code = self.proc.wait(15)
        except subprocess.TimeoutExpired: self.empty_room(); code = 'it would not end'
        said = self.said(); self.err.close(); talk.shutil.rmtree(self.dir, ignore_errors=True)
        return (code if up else f'GONE with {code}'), said

    def ask_to_end(self): os.kill(self.pid, 15)

    def empty_room(self):
        """However a scene ends, also before its program was up: the room and its seat go with the program in it."""
        for how in 15, 9:
            if self.proc.poll() is not None: return
            for p in subprocess.run(['pgrep', '-f', '--', re.escape(f'--tty --socket {self.dir}/s')], capture_output=True, text=True).stdout.split():
                try: int(p) == self.proc.pid or os.kill(int(p), how)
                except ProcessLookupError: pass
            try: self.proc.wait(10)
            except subprocess.TimeoutExpired: pass


def apart(a, b):
    """How many channels differ, and by how much at most."""
    if a == b: return 0, 0
    if len(a) != len(b): return -1, 255
    n, most = 0, 0
    for i in range(0, len(a), 4096):
        if a[i:i + 4096] != b[i:i + 4096]:
            for x, y in zip(a[i:i + 4096], b[i:i + 4096]):
                if x != y: n += 1; most = max(most, abs(x - y))
    return n, most


def captured(w, c):
    """The first output as a client captures it, as RGB."""
    out = c.bind('wl_output'); c.source = c.bind('ext_output_image_capture_source_manager_v1').create_source(out)
    s = c.bind('ext_image_copy_capture_manager_v1').create_session(c.source, 1); c.sync()
    wide, high = c.value(s.label, 'buffer_size', slice(None))[:2]
    fd = os.memfd_create('capture'); os.ftruncate(fd, wide * high * 4)
    b = c.shm.create_pool(fd, wide * high * 4).create_buffer(0, wide, high, wide * 4, 1); f = s.create_frame()
    f.attach_buffer(b); f.damage_buffer(0, 0, wide, high); f.capture(); end = time.time() + 3
    while time.time() < end and not any(t is f and n in ('ready', 'failed') for t, n, _ in c.got): c.hear(0.05)
    data = os.pread(fd, wide * high * 4, 0); os.close(fd); rgb = bytearray(wide * high * 3)
    for k, to in ((2, 0), (1, 1), (0, 2)): rgb[to::3] = data[k::4]
    return bytes(rgb)


def steps(w):
    """Moments to look at the screen."""
    yield 'nothing'
    c = d._client(w); a = c.window('a', 0xff336699); yield 'a window'
    b = c.window('b', 0xffcc8844); yield 'two windows'
    w.move(300, 300); yield 'the pointer moved'
    w.move(1020, 765); yield 'the pointer in the corner'
    w.move(0, 0); yield 'the pointer at the origin'
    s = d._window(c, 400, 700); fd, m = d.dmabuf(d.picture(400, 700, 1600)); d._show(s, d._params(c, (fd, 0, 1600)).create_immed(400, 700, d.XR, 0)); c.sync(); yield 'a window in a dma-buf'
    p = c.bind('wl_seat').get_pointer(); w.move(200, 300); c.sync(); hand = c.compositor.create_surface(); frames = []
    for k, color in enumerate((0xffff0000, 0xff00ff00)):
        if k == 0: p.set_cursor(c.value(p.label, 'enter'), hand, 3, 3)
        hand.attach(c.buffer(24, 24, color), 0, 0); hand.damage(0, 0, 24, 24); hand.commit(); c.sync(); yield f'a pointer of the client {k}'
        if w.direct: frames += [p['FB_ID'] for p in w.screen()[1]['planes'] if p['type'] == (0 if BARE else 2)]
    if BARE and w.direct and len(frames) != 2: w.wrong.append('the pointer has no plane')
    if len(frames) == 2 and frames[0] == frames[1]: w.wrong.append('the pointer was drawn anew in the buffer that the screen reads')
    # What a client captures, without a screenshot before that would bring memory up to date.
    b.attach(c.buffer(500, 700, 0xff10d0f0), 0, 0); b.damage(0, 0, 9999, 9999); b.commit(); c.sync(); w.still(60); now = captured(w, c); yield 'captured'
    p2 = w.screen()[0]; far = apart(now, p2)
    if far[1] > 3: w.wrong.append(f'a capture is not what the screen shows: {far[0]} by {far[1]}')
    w.act('focus-column-left'); yield 'scrolled'
    e = c.window('e', 0xff302010, (900, 700)); yield 'a wide one beside it'
    d._show(s, d._params(c, (d.dmabuf(d.picture(400, 700, 1600, 7))[0], 0, 1600)).create_immed(400, 700, d.XR, 0)); c.sync(); yield 'a window that is cut off changes'
    s.top.destroy(); s.xdg.destroy(); s.destroy(); c.sync(); yield 'a window less'
    w.key('super+f') if False else w.act('fullscreen'); yield 'one over all of it'


def full(w):
    """A client that fills the screen with buffers a card can show."""
    c = d._client(w); s = d._window(c, W, H); s.top.set_fullscreen(None); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure'))
    bs = []
    for k in range(3): fd, m = d.dmabuf(bytes(((x * (k + 1)) & 255) for x in range(W * 4)) * H); bs.append(d._params(c, (fd, 0, W * 4)).create_immed(W, H, d.XR, 0))
    back = lambda b: sum(t is b and name == 'release' for t, name, _ in c.got)
    for i in range(6):
        d._show(s, bs[i % 3]); c.sync(); yield f'full, buffer {i}'
        # The one before comes back; one that the screen itself reads does not.
        c.sync()
        if i and not back(bs[(i - 1) % 3]): w.wrong.append(f'buffer {i - 1} did not come back')
        if w.direct and back(bs[i % 3]) > i // 3: w.wrong.append(f'buffer {i} came back while the screen reads it')
    w.move(500, 400); yield 'full, the pointer over it'
    c2 = w.client('b'); c2.shm = c2.bind('wl_shm')
    p = c2.bind('wl_compositor').create_surface(); l = c2.bind('zwlr_layer_shell_v1').get_layer_surface(p, None, 3, 'x'); l.set_size(200, 40); l.set_anchor(1); p.commit(); c2.sync(); l.ack_configure(c2.value(l.label, 'configure')); p.attach(c2.buffer(200, 40, 0xffff0000), 0, 0); p.commit(); c2.sync(); yield 'a strip over it'
    l.destroy(); p.destroy(); c2.sync(); yield 'the strip is gone'
    d._show(s, bs[1]); yield 'full again'
    s.top.unset_fullscreen(); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure')); d._show(s, bs[2]); yield 'not full any more'
    c.sock.close(); yield 'the client left'


def beyond(w):
    """A client with two buffers, which waits for the one before, draws only what nobody sees: over
    the screen's edge, and on all of the screen what is said to be nothing new. It has to go on."""
    c = d._client(w); s = d._window(c, 700, 500)
    make = lambda wide, high: [d._params(c, (d.dmabuf(bytes([40, 90, 200, 255]) * (wide * high))[0], 0, wide * 4)).create_immed(wide, high, d.XR, 0) for _ in range(2)]

    def draws(bs, n, *part):
        for i in range(n):
            call = s.frame(); s.attach(bs[i % 2], 0, 0); part and s.damage_buffer(*part); s.commit(); other = bs[(i + 1) % 2]; end = time.time() + 2
            has = lambda x, what: any(t is x and name == what for t, name, _ in c.got)
            while not (has(call, 'done') and (has(other, 'release') or not i)) and time.time() < end: c.hear(0.02)
            if time.time() >= end: w.wrong.append(f'after {i} pictures the client still waits: called {has(call, "done")}, given back {has(other, "release")}'); return
            c.got.clear()
    s.top.set_fullscreen(None); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure')); bs = make(W, H); draws(bs, 12, 0, 0, 9999, 9999); w.still(); yield 'on all of the screen'
    draws(bs, 12); yield 'nothing is new'
    s.top.unset_fullscreen(); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure')); bs = make(700, 500); draws(bs, 2, 0, 0, 9999, 9999)
    w.client('b').window('b', 0xff806040, (900, 700)); w.still(); draws(bs, 20, 0, 0, 9999, 9999); yield 'over the edge'
    draws(bs, 20, 0, 0, 40, 500); yield 'what lies beyond the edge is new'


def cost(scoot, how, frames=240):
    """Processor milliseconds a frame, and frames a second, for a window that is
    drawn anew, for one over the whole screen, and for the pointer alone."""
    w = Screen(scoot, '--renderer', how); c = d._client(w); out = []
    spent = lambda: sum(int(open(f'/proc/{w.pid}/task/{t}/schedstat').read().split()[0]) for t in os.listdir(f'/proc/{w.pid}/task')) / 1e6

    def play(s, bs, wide, high):
        w.still(300); c.sync(); c.got.clear(); at, clock = spent(), time.time()
        for i in range(frames):
            call = s.frame(); s.attach(bs[i % 3], 0, 0); s.damage_buffer(0, 0, wide, high); s.commit(); end = time.time() + 1
            while not any(t is call for t, _, _ in c.got) and time.time() < end: c.hear(0.1)
            c.got.clear()
        out.append(((spent() - at) / frames, frames / (time.time() - clock)))

    make = lambda wide, high: [d._params(c, (d.dmabuf(bytes(((x * (k + 1)) & 255) for x in range(wide * 4)) * high)[0], 0, wide * 4)).create_immed(wide, high, d.XR, 0) for k in range(3)]
    s = d._window(c, 500, 700); bs = make(500, 700); d._show(s, bs[0]); play(s, bs, 500, 700)
    s.top.set_fullscreen(None); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure')); bs = make(W, H); d._show(s, bs[0]); play(s, bs, W, H)
    w.still(300); at, clock = spent(), time.time()
    for i in range(frames): w.move(100 + i, 100 + i); time.sleep(max(0, clock + (i + 1) / 60 - time.time()))
    out.append(((spent() - at) / frames, frames / (time.time() - clock)))
    assert w.end()[0] in (0, 143)
    return out



def frames(scoot, how, n=120):
    """Processor milliseconds a frame on the way to the card: a line of text and all
    of the screen from shared memory, and a client's own buffer over the screen."""
    w = Screen(scoot, '--renderer', how); out = {}; only = os.environ.get('ONLY', '')
    spent = lambda: sum(int(open(f'/proc/{w.pid}/task/{t}/schedstat').read().split()[0]) for t in os.listdir(f'/proc/{w.pid}/task')) / 1e6

    def play(what, c, s, bs, *part):
        if only and what not in only: return
        w.still(300); c.sync(); c.got.clear(); at = spent()
        for i in range(n):
            call = s.frame(); s.attach(bs[i % 3], 0, 0); s.damage_buffer(*part); s.commit(); end = time.time() + 1
            while not any(t is call for t, _, _ in c.got) and time.time() < end: c.hear(0.1)
            c.got.clear()
        out[what] = (spent() - at) / n

    fill = lambda c, s: (s.top.set_fullscreen(None), c.sync(), w.still(), c.sync(), s.xdg.ack_configure(c.value(s.xdg.label, 'configure')))
    c = w.client('a'); s = c.window('a', 0xff336699, (500, 700)); bs = [c.buffer(500, 700, 0xff000000 | k * 0x204060) for k in range(1, 4)]; play('a line of text', c, s, bs, 0, 300, 500, 20)
    fill(c, s); bs = [c.buffer(W, H, 0xff000000 | k * 0x204060) for k in range(1, 4)]; play('the whole screen', c, s, bs, 0, 0, W, H); c.sock.close(); w.clients.remove(c)
    c = d._client(w); s = d._window(c, W, H); fill(c, s); bs = [d._params(c, (d.dmabuf(bytes([60 * k] * 4) * (W * H))[0], 0, W * 4)).create_immed(W, H, d.XR, 0) for k in range(3)]; play("a client's own buffer", c, s, bs, 0, 0, W, H)
    code, said = w.end(); assert code in (0, 143), said
    return out


def first(scoot, how, n=10):
    """Milliseconds by the clock from a new panel's picture until the screen shows it, where the picture comes so long
    after the empty commit with which it asked for its size."""
    import random, statistics
    w = Screen(scoot, '--renderer', how); c = w.client('panel'); comp, shell = c.bind('wl_compositor'), c.bind('zwlr_layer_shell_v1'); b = c.buffer(200, 100, 0xffc08040); out = {}
    for gap in (1.5, 60):
        got = []
        for _ in range(n):
            w.still(100); time.sleep(random.uniform(0, .02)); s = comp.create_surface(); l = shell.get_layer_surface(s, None, 3, 'first'); l.set_size(200, 100); s.commit(); c.sync()
            time.sleep(gap / 1e3); l.ack_configure(c.value(l.label, 'configure')); call = s.frame(); s.attach(b, 0, 0); s.damage_buffer(0, 0, 200, 100); c.got.clear(); at = time.perf_counter(); s.commit(); end = time.time() + 1
            while not any(t is call for t, _, _ in c.got): c.hear(.1); assert time.time() < end, 'it never shows'
            got.append((time.perf_counter() - at) * 1e3); l.destroy(); s.destroy(); c.sync()
        out[f'a panel, its picture {gap:g} ms after its empty commit'] = statistics.median(got)
    code, said = w.end(); assert code in (0, 143), said
    return out


def all_frames(before, after, play=frames):
    import statistics
    got, names, order = {}, {'before': before, 'after': after, 'again': before}, ['before', 'after', 'again']
    for r in range(int(os.environ.get('ROUNDS', 12))):
        for how in ('cpu', 'gpu'):
            if how not in os.environ.get('ONLY', how): continue
            # Each comes first, second and last as often.
            for name in (order[r % 3:] + order[:r % 3])[::1 if r % 2 else -1]:
                for what, ms in play(names[name], how).items(): got.setdefault((how, what), {n: [] for n in names})[name].append(ms); print(f'round {r} | {how} | {what} | {name} | {ms:.4f}', flush=True)
    for (how, what), x in got.items():
        a = x['before']; print(f'{how} | {what} | {statistics.median(a):.4f} ms before' + ''.join(f'; {n} {statistics.median(x[n]):.4f}, less in {sum(q < p for p, q in zip(a, x[n]))} of {len(a)}, by {statistics.median(q - p for p, q in zip(a, x[n])):+.4f}' for n in ('after', 'again')))


def copies(scoot, name, frames=120):
    """What goes to the GPU for a window in shared memory, by what changes in it:
    all of it, as in a terminal that scrolls, or a line after a scroll."""
    out = []
    for what, lines in (('scrolls', [(0, 700)]), ('a line, all of it, by turns', [(0, 700), (300, 20)]), ('two lines', [(10, 20), (650, 20)])):
        w = Screen(scoot, '--renderer', 'gpu', config='[appearance]\ncorner_radius = 12\n[animation]\nenabled = false\n', env={'LD_PRELOAD': os.environ['REFUSE_SO'], 'COUNT': '1'})
        c = w.client('a'); s = c.window('a', 0xff336699, (500, 700)); other = w.client('b'); other.window('b', 0xffcc8844); bs = [c.buffer(500, 700, 0xff000000 | k * 0x204060) for k in range(1, 4)]; w.still(300); c.got.clear(); w.move(250, 300)
        spent = lambda: sum(int(open(f'/proc/{w.pid}/task/{t}/schedstat').read().split()[0]) for t in os.listdir(f'/proc/{w.pid}/task')) / 1e6
        at = spent()
        for i in range(frames):
            call = s.frame(); s.attach(bs[i % 3], 0, 0)
            for y, high in (lines if what == 'two lines' else [lines[i % len(lines)]]): s.damage_buffer(0, y, 500, high)
            s.commit(); end = time.time() + 1
            while not any(t is call for t, _, _ in c.got) and time.time() < end: c.hear(0.1)
            c.got.clear()
        ms = (spent() - at) / frames; code, said = w.end(); m = re.findall(r'count: (\d+) flushes, (\d+) copies, (\d+) bytes, (\d+) after a drawing, (\d+) drawings', said)
        n = [int(x) for x in m[-1]] if m else [0] * 5; n = [x / (n[0] or frames) for x in n]
        print(f'{name} | {what} | {ms:.2f} ms a frame, and for each: {n[1]:.1f} copies, {n[2] / 1024:.0f} KB, {n[3]:.1f} of them after a drawing, {n[4]:.1f} drawings{"" if code in (0, 143) else f" | ended with {code}"}', flush=True)


def costs(rust, blood):
    import statistics
    got = {}
    for _ in range(int(os.environ.get('ROUNDS', 3))):
        for how in ('gpu', 'cpu'):
            for n, s in (('rust', rust), ('blood', blood)): got.setdefault((how, n), []).append(cost(s, how))
    print('load', open('/proc/loadavg').read().split()[0])
    for (how, n), rounds in got.items():
        print(f'{how} {n}: ' + ', '.join(f'{what} {statistics.median(r[i][0] for r in rounds):.2f} ms at {statistics.median(r[i][1] for r in rounds):.0f} a second' for i, what in enumerate(('a window', 'the whole screen', 'the pointer'))))


def leaks(scoot, how):
    """What stays behind when clients come, fill the screen and go."""
    w = Screen(scoot, '--renderer', how); all = []
    for turn in range(int(os.environ.get('ROUNDS', 5))):
        for scene in (full, steps):
            for step in scene(w): w.still(5)
            for c in w.clients: c.sock.close()
            w.clients.clear(); w.still(80)
        _, facts = w.screen(); pss = next(int(l.split()[1]) for l in open(f'/proc/{w.pid}/smaps_rollup') if l.startswith('Pss:'))
        all.append((len(os.listdir(f'/proc/{w.pid}/fd')), facts['frames'], pss))
    code, _ = w.end(); bad = code not in (0, 143) or all[-1][0] > all[2][0] or all[-1][1] > all[2][1] or all[-1][2] > all[2][2] * 1.05
    print(f"{how}: descriptors, framebuffers, PSS in kB after each round: {all}{'  WRONG' if bad else ''}"); return bad


SETCRTC, FLIP, DUMB, FRAME, CHANGE, GL = 0xa2, 0xb0, 0xb2, 0xb8, 0xbc, 1
# The card has no plane made for the pointer (vkms enable_cursor=0).
BARE = os.path.exists('/sys/module/vkms/parameters/enable_cursor') and open('/sys/module/vkms/parameters/enable_cursor').read().strip() == 'N'
BIG, SMALL, EVER, EINVAL, EBUSY, ENOMEM, ERANGE = 33, 78, 1 << 31, 22, 16, 12, 34


class Refusals:
    """The table that vkms-refuse.c looks at."""

    def __init__(self, rules):
        fd, self.path = tempfile.mkstemp(prefix='blood-dmabuf-refuse.', dir='/tmp'); os.ftruncate(fd, 4096); self.map = d.mmap.mmap(fd, 4096); os.close(fd); self.n = 0
        for r in rules: self.add(*r)

    def add(self, what, code, times=EVER, skip=0, plane=0, since=0):
        self.map[self.n * 32:self.n * 32 + 32] = struct.pack('=8I', what, code, skip, times, plane, since, 0, 0); self.n += 1

    def stop(self):
        for i in range(self.n): self.map[i * 32 + 12:i * 32 + 16] = bytes(4)

    def hits(self): return [struct.unpack_from('=I', self.map, i * 32 + 28)[0] for i in range(self.n)]


# What says no from the start, what says no once all is well, and what the log
# must and must not say then. The picture has to stay right throughout.
REFUSED = {
    'any buffer': ([(FRAME, EINVAL)], [], 'takes no buffers that the GPU draws', 'shows buffers'),
    'no memory for one of two': ([(FRAME, ENOMEM, 1, 1)], [], 'shows', '#'),
    'any change of planes': ([(CHANGE, EINVAL)], [], 'through memory from now on', '#'),
    'any change, later': ([], [(CHANGE, EINVAL)], 'through memory from now on', '#'),
    'busy for a while': ([], [(CHANGE, EBUSY, 3)], 'pointer on its own plane', 'through memory'),
    'the pointer': ([(CHANGE, EINVAL, EVER, 0, SMALL)], [], 'the pointer drawn in', 'through memory'),
    'the pointer, later': ([], [(CHANGE, EINVAL, EVER, 0, SMALL)], 'the pointer drawn in', 'through memory'),
    'buffers for the pointer': ([(DUMB, ENOMEM, EVER, 4)], [], 'the pointer drawn in', 'through memory'),
    "the client's buffers": ([(FRAME, EINVAL, EVER, 2)], [], 'the pointer on its own plane', "client's own"),
    "to show the client's": ([(CHANGE, EINVAL, EVER, 0, BIG, 3)], [], 'the pointer on its own plane', "client's own"),
    'the first light': ([(CHANGE, EINVAL, 1), (SETCRTC, EINVAL, 1)], [], 'shows', '#'),
    'the GPU breaks': ([], [(GL, 0x0505)], 'takes nothing that the GPU drew', '#'),
    'the GPU is reset once': ([], [(GL, 0x0507, 1)], 'the GPU was reset; the CPU draws from now on', '#'),
}


def lent(scoot, so):
    """A client's buffer does not come back before the screen reads another."""
    no = Refusals([]); w = Screen(scoot, '--renderer', 'gpu', env={'LD_PRELOAD': so, 'REFUSE': no.path}); c = d._client(w); s = d._window(c, W, H)
    s.top.set_fullscreen(None); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure'))
    bs = [d._params(c, (d.dmabuf(bytes([60 * k] * 4) * (W * H))[0], 0, W * 4)).create_immed(W, H, d.XR, 0) for k in range(3)]
    back = lambda b: (time.sleep(0.2), c.sync(), any(t is b and name == 'release' for t, name, _ in c.got))[-1]
    for b in bs[:2]: d._show(s, b); c.sync(); w.still(); time.sleep(0.1)
    no.add(CHANGE, EBUSY); d._show(s, bs[2]); early = back(bs[1]); no.stop(); time.sleep(1.5); late = back(bs[1])
    # A client that leaves takes no picture from a screen that still reads it.
    d._show(s, bs[0]); c.sync(); w.still(); time.sleep(0.2); before = w.screen()[1]; no.add(CHANGE, EBUSY); c.sock.close(); time.sleep(0.2); after = w.screen()[1]; dark = [p['FB_ID'] for p in before['planes'] if p['type'] == 1] != [p['FB_ID'] for p in after['planes'] if p['type'] == 1]
    no.stop(); hits = no.hits(); code, said = w.end(); os.unlink(no.path)
    bad = early or dark or not late or not hits[0] or code != 0 or "client's own" not in said
    print(f"lent: the last one came back while the screen could not take the next: {early}, after that: {late}, it was taken away with its client: {dark}, {hits} times refused{'  WRONG' if bad else ''}"); return bad


def ridden(scoot, so):
    """A window that changes by itself has a plane, which the card then refuses:
    a few times, for good, and only at some places."""
    bad = 0
    for name, code, times in (('busy for a while', EBUSY, 3), ('for good', EINVAL, EVER), ('its size', ERANGE, EVER), ('its buffers', 0, 0)):
        no = Refusals([] if times else [(FRAME, EINVAL, EVER, 2)]); w = Screen(scoot, '--renderer', 'gpu', env={'LD_PRELOAD': so, 'REFUSE': no.path}); wrong = []; by = w.client('b'); by.window('b', 0xff806040); c = d._client(w); s = d._window(c, 300, 200)
        apple = 'APPLE' in os.environ; bs = [d._params(c, (d.dmabuf(bytes([50 * k + 40, 90, 200 - 50 * k, 255]) * (300 * 200))[0], 0, 1200)).create_immed(300, 200, d.AR if apple else d.XR, 0) for k in range(4)]; k = 0
        if apple: r = c.compositor.create_region(); r.add(0, 0, 300, 200); s.set_opaque_region(r)  # Its plane reads nothing without alpha.

        def play(n, what):
            nonlocal k
            on = 0
            for _ in range(n):
                d._show(s, bs[k % 4]); k += 1; c.sync(); w.still(20); p, facts = w.screen(); n_, most = apart(p, w.pixels(cursor=True)); on += any(q['type'] == 0 for q in facts['planes'])
                if most > 3 or not facts['kernel agrees'] or not facts['still']: wrong.append(f'{what}: {n_} by {most}, {facts}')
            return on
        play(25, 'before'); rides = [q for q in w.screen()[1]['planes'] if q['type'] == 0]
        if bool(rides) != bool(times): wrong.append(f'planes: {rides}')
        if times and rides: no.add(CHANGE, code, times, 0, rides[0]['id'])
        play(4, 'meanwhile'); no.stop() if times else None; after = play(25, 'after'); w.move(500, 300); play(3, 'the pointer'); c.sync()
        if len({t for t, n_, _ in c.got if n_ == 'release'}) < 4: wrong.append('a buffer did not come back')
        if name == 'busy for a while' and not after: wrong.append('it has no plane any more')
        hits = no.hits(); over, said = w.end(); os.unlink(no.path)
        if not hits or not hits[0]: wrong.append('nothing was refused')
        if over or 'through memory' in said: wrong.append(f'ended with {over}, or gave the GPU up')
        print(f"a window's plane is refused: {name} | {hits} times, then on a plane {after} of 25 times | {'as it should' if not wrong else 'WRONG'}", flush=True); bad += bool(wrong)
        for l in wrong[:6]: print('    ', l)
        if wrong: print('\n'.join('     ' + l for l in said.splitlines()[-10:]))
    return bad


def beneath(scoot):
    """What changes below a window that has a plane is there when that goes."""
    w = Screen(scoot, '--renderer', 'gpu'); wrong = []; a = w.client('a'); low = a.window('a', 0xff336699, (900, 700)); c = d._client(w); s = d._window(c, 300, 200)
    bs = [d._params(c, (d.dmabuf(bytes([50 * k + 40, 90, 200, 255]) * (300 * 200))[0], 0, 1200)).create_immed(300, 200, d.XR, 0) for k in range(4)]
    d._show(s, bs[0]); w.act('toggle-floating'); c.sync(); w.still()
    for k in range(20): d._show(s, bs[k % 4]); c.sync(); w.still(20)
    over = [q for q in w.screen()[1]['planes'] if q['type'] == 0]
    if over:
        # Of the lower one a part that lies below all of it, and one that is seen, so that there is a frame.
        at = next(x for x in w.ask(type='windows')['windows'] if x.get('app_id') == 'a'); g = at.get('rect') or at.get('geometry'); x, y = over[0]['CRTC_X'] + 40, over[0]['CRTC_Y'] + 40
        b = a.buffer(900, 700, 0xff10d0f0); low.attach(b, 0, 0); low.damage_buffer(x - g['x'], y - g['y'], 60, 60); low.damage_buffer(0, 0, 9, 9); low.commit(); a.sync(); w.still()
        for k in range(4): d._show(s, bs[k]); c.sync(); w.still(20)
        s.top.destroy(); s.xdg.destroy(); s.destroy(); c.sync(); w.still(200); p = w.screen()[0]; i = ((y + 10) * W + x + 10) * 3
        if p[i:i + 3] != b'\x10\xd0\xf0': wrong.append(f'below it is {p[i:i + 3].hex()}')
    else: wrong.append('the window has no plane')
    code, said = w.end(); wrong += [f'ended with {code}'] if code else []
    print(f"below a window on a plane | {'as it should' if not wrong else 'WRONG ' + '; '.join(wrong)}", flush=True); return bool(wrong)


def refusals(scoot, so):
    bad = 0 if os.environ.get('CASE', 'none') != 'none' else lent(scoot, so) + ridden(scoot, so) + (0 if BARE else beneath(scoot))
    for name, (first, later, says, never) in REFUSED.items():
        if os.environ.get('CASE') and name not in os.environ['CASE'].split('|'): continue
        no = Refusals(first); w = Screen(scoot, '--renderer', 'gpu', env={'LD_PRELOAD': so, 'REFUSE': no.path}); wrong = []; looks = 0
        try:
            for r in later: no.add(*r)
            for scene in (steps, full)[bool(os.environ.get('SHORT') and 'GPU' not in name):]:
                for step in scene(w):
                    p, facts = w.screen(); n, most = apart(p, w.pixels(cursor=True)); looks += 1
                    if most > 3 or not facts['kernel agrees'] or not facts['still']: wrong.append(f'{step}: {n} by {most}, {facts}')
        finally: code, said = w.end()
        wrong += w.wrong
        if says not in said: wrong.append('it did not say: ' + says)
        if never in said: wrong.append('it said: ' + never)
        if code: wrong.append(f'ended with {code}')
        if not all(no.hits()): wrong.append('nothing was refused')
        os.unlink(no.path); bad += bool(wrong)
        print(f"refused: {name} | {no.hits()} times, {looks} looks | {'as it should' if not wrong else 'WRONG'}", flush=True)
        for l in wrong: print('    ', l)
        if wrong or os.environ.get('CASE'): print('\n'.join('     ' + l for l in said.splitlines()[-14:]))
    return bad


def several(rust, blood):
    """Screens of different sizes on one card, each with its own windows; needs
    a card that has them (CARD=card0, see vkms-room.sh). In shared memory, as
    virtio's driver takes no udmabufs, neither for Blood nor for Rust."""
    bad, first = 0, None
    for run, scoot, how in (('blood cpu', blood, 'cpu'), ('blood gpu', blood, 'gpu'), ('rust gpu', rust, 'gpu')):
        w = Screen(scoot, '--renderer', how); seen = []; names = [o['id'] for o in w.ask(type='outputs')['outputs']]

        def look(step):
            nonlocal bad
            shots = [w.pixels(cursor=True, output=n) for n in names]; got = w.screen(); got = got if isinstance(got, list) else [got]
            for i, (p, facts) in enumerate(got):
                shot = min(shots, key=lambda s: apart(p, s)[0] if len(s) == len(p) else 1 << 40); n, most = apart(p, shot); seen.append((step, i, p)); os.environ.get('KEEP') and open(f"{os.environ['KEEP']}/{run[-3:]}{len(seen)}.ppm", 'wb').write(b'P6 %d %d 255\n' % (facts['w'], facts['h']) + p); wrong = most > 3 or not facts['still'] or len(got) != len(names)
                wrong = wrong and run != 'rust gpu'  # Its pointer is on a plane that virtio tells nobody of.
                print(f"{run} | {step} | {facts['w']}x{facts['h']} | {len(facts['planes'])} planes | from the screenshot {n} by {most}{'  WRONG' if wrong else ''}", flush=True); bad += wrong
        look('nothing'); c = d._client(w); c.window('a', 0xff336699); look('a window on the first')
        w.act('focus-output-right'); s = c.window('b', 0xffcc8844); look('a window on the second')
        w.move(100, 100); look('the pointer on the first'); w.move(1700, 200); look('the pointer on the second')
        s.top.set_fullscreen(None); c.sync(); w.still(); c.sync(); wide, high = c.last[s.top.label, 'configure'][:2]; s.xdg.ack_configure(c.value(s.xdg.label, 'configure'))
        s.attach(c.buffer(wide, high, 0xff20c040), 0, 0); s.commit(); c.sync(); look('one over all of a screen')
        print(f'{run} | the client', 'was cut off: ' + str(c.last.get(('wl_display', 'error'))) if c.gone else 'is well'); c.sock.close(); look('the client left')
        code, said = w.end(); print(f'{run} | ended with {code}'); print('\n'.join('     ' + l[-200:] for l in said.splitlines() if l.startswith('scoot:'))); bad += code not in (0, 143)
        if first is None: first = seen; continue
        for (step, i, a), (_, _, b) in zip(first, seen):
            n, most = apart(a, b); print(f"{step} | screen {i} | {run} from blood cpu: {n} by {most}{'  WRONG' if most > 3 and run != 'rust gpu' else ''}"); bad += most > 3 and run != 'rust gpu'
    print(f'{bad} wrong'); return bad


def hands(rust, blood):
    """Where the pointer's plane is at scale 1.5, and where on the screen the
    point is that clicks: a client's pointer has four blue pixels a side around
    its hot spot. Our own arrow is held against Rust's."""
    bad, seen, back = 0, {}, (0x30, 0x20, 0x10); X, Y = 8, 6
    for run, scoot, how in (('rust gpu', rust, 'gpu'), ('blood cpu', blood, 'cpu'), ('blood gpu', blood, 'gpu')):
        w = Screen(scoot, '--renderer', how, config=d.QUIET + '[output]\nscale = 1.5\n'); c = d._client(w); s = c.window('a', 0xff302010)
        s.top.set_fullscreen(None); c.sync(); w.still(); c.sync(); wide, high = c.last[s.top.label, 'configure'][:2]; s.xdg.ack_configure(c.value(s.xdg.label, 'configure'))
        s.attach(c.buffer(wide, high, 0xff302010), 0, 0); s.damage(0, 0, 9999, 9999); s.commit(); c.sync(); p = c.bind('wl_seat').get_pointer()
        for whose in ('ours', "a client's"):
            if whose != 'ours':
                w.move(200, 200); c.sync(); hand = c.compositor.create_surface(); p.set_cursor(c.value(p.label, 'enter'), hand, X, Y); fd = os.memfd_create('hand')
                os.write(fd, b''.join(struct.pack('=I', 0xff0000ff if abs(x + .5 - X) < 2 and abs(y + .5 - Y) < 2 else 0xffffffff) for y in range(24) for x in range(24)))
                hand.attach(c.shm.create_pool(fd, 2304).create_buffer(0, 24, 24, 96, 0), 0, 0); hand.damage(0, 0, 24, 24); hand.commit(); c.sync()
            for x, y in ((100, 100), (101, 100), (333, 217), (640, 470), (0, 0), (682, 511), (3, 400), (680, 3)):
                w.move(x, y); c.sync(); got, facts = w.screen(); wrong = []; far = apart(got, w.pixels(cursor=True))
                if far[1] > 3 or not facts['kernel agrees'] or not facts['still']: wrong.append(f'the screenshot is {far} from it, {facts["kernel agrees"]}, {facts["still"]}')
                at = [(a, b) for b in range(max(0, y * 3 // 2 - 80), min(H, y * 3 // 2 + 80)) for a in range(max(0, x * 3 // 2 - 80), min(W, x * 3 // 2 + 80)) if tuple(got[(b * W + a) * 3:][:3]) != back]
                box = (min(a for a, _ in at), min(b for _, b in at), max(a for a, _ in at) + 1, max(b for _, b in at) + 1) if at else None
                plane = next(((q['CRTC_X'], q['CRTC_Y']) for q in facts['planes'] if q['type'] == (0 if BARE else 2)), None); inside = 50 < x < 660 and 50 < y < 480
                if inside and plane is None and run == 'blood gpu': wrong.append('the pointer has no plane')
                if inside and whose != 'ours':
                    blue = [(a, b) for a, b in at if got[(b * W + a) * 3] < 100 and got[(b * W + a) * 3 + 2] > 200]; mid = [sum(q[k] + .5 for q in blue) / max(1, len(blue)) for k in (0, 1)]
                    if abs(mid[0] - x * 1.5) > 1 or abs(mid[1] - y * 1.5) > 1: wrong.append(f'the hot spot is at {mid} and not {x * 1.5}, {y * 1.5}')
                    if plane and max(abs(plane[0] + X * 1.5 - x * 1.5), abs(plane[1] + Y * 1.5 - y * 1.5)) > 1: wrong.append(f'the plane is at {plane}')
                was = seen.setdefault((whose, x, y), box)
                if (box is None) != (was is None) or box and max(abs(a - b) for a, b in zip(box, was)) > 1: wrong.append(f"Rust's is at {was}")
                print(f"{run} | {whose} at {x}, {y} | plane {plane} | seen {box}{'  WRONG ' + '; '.join(wrong) if wrong else ''}", flush=True); bad += bool(wrong) and run != 'rust gpu'
        code, said = w.end(); bad += code not in (0, 143); print(f'{run} | ended with {code} | ' + '; '.join(l[-110:] for l in said.splitlines() if 'pointer' in l))
    print(f'{bad} wrong'); return bad


SCENES = {'steps': steps, 'full': full, 'beyond': beyond}

if __name__ == '__main__':
    rust, blood = sys.argv[1:3]; bad = 0
    if sys.argv[3:] == ['several']: sys.exit(several(rust, blood) > 0)
    if sys.argv[3:] == ['hands']: sys.exit(hands(rust, blood) > 0)
    if sys.argv[3:] == ['cost']: costs(rust, blood); sys.exit()
    if sys.argv[3:] == ['frames']: all_frames(rust, blood); sys.exit()
    if sys.argv[3:] == ['first']: all_frames(rust, blood, first); sys.exit()
    if sys.argv[3:] == ['copies']: [copies(s, n) for s, n in ((rust, 'rust'), (blood, 'blood')) if s != '-']; sys.exit()
    if sys.argv[3:] == ['leaks']: bad = sum(leaks(s, how) for s in (blood, rust) if s != '-' for how in ('gpu', 'cpu')); sys.exit(bad > 0)
    if sys.argv[3:] == ['refusals']: bad = refusals(blood, os.environ['REFUSE_SO']); print(f'{bad} wrong'); sys.exit(bad > 0)
    runs = [('blood cpu', blood, 'cpu'), ('blood gpu', blood, 'gpu'), ('rust gpu', rust, 'gpu'), ('rust cpu', rust, 'cpu')]
    if os.environ.get('ONLY'): runs = [r for r in runs if r[0] in os.environ['ONLY'].split(',')]
    for name in sys.argv[3:] or SCENES:
        seen = {}
        for run, scoot, how in runs:
            w = Screen(scoot, '--renderer', how); got = seen[run] = []
            try:
                for step in SCENES[name](w):
                    p, facts = w.screen(); shot = w.pixels(cursor=True); got.append((step, p))
                    kinds = ' '.join(f"{p['type']}@{p['CRTC_X']},{p['CRTC_Y']}" for p in facts['planes']); n, most = apart(p, shot)
                    wrong = not facts['still'] or not facts['kernel agrees']
                    print(f"{name} | {run} | {step} | planes {kinds} | kernel {'agrees' if facts['kernel agrees'] else 'has another sum'}{'' if facts['still'] else ', NOT STILL'} | from the screenshot {n} by {most}{'  WRONG' if wrong or most > 3 else ''}", flush=True); bad += wrong or most > 3
                    if os.environ.get('KEEP') and most > 3: open(f"{os.environ['KEEP']}/{run}-{step}.screen".replace(' ', '_'), 'wb').write(p); open(f"{os.environ['KEEP']}/{run}-{step}.shot".replace(' ', '_'), 'wb').write(shot)
            finally:
                code, said = w.end()
            print(f'{name} | {run} | ended with {code}'); bad += code not in (0, 143)
            for l in w.wrong: print(f'{name} | {run} | {l}  WRONG'); bad += run.startswith('blood')
            for l in said.splitlines():
                if (l.startswith('scoot:') or re.search('renderer chosen|driving this', l)): print('    ', l[-230:])
        first = runs[0][0]
        for run in list(seen)[1:]:
            for (step, a), (_, b) in zip(seen[first], seen[run]):
                n, most = apart(a, b); print(f"{name} | {step} | {run} from {first}: {n} by {most}{'  WRONG' if most > 3 and run.startswith('blood') else ''}"); bad += most > 3 and run.startswith('blood')
    print(f'{bad} wrong'); sys.exit(bad > 0)
