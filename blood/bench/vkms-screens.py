#!/usr/bin/env python3
"""The same scenes on a screen that vkms pretends, drawn by the CPU, by the GPU,
and by the Rust compositor: what the card shows is read by another program
(vkms-see.py) and must be the same picture, and the same as a screenshot.
    vkms-screens.py RUST_SCOOT BLOOD_SCOOT [SCENE...]
Needs sudo, vkms, and SEATD as vkms-room.sh does."""
import importlib.util, json, os, re, struct, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location('talk', os.path.join(HERE, 'compositor-talk.py')); talk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(talk)
import compositor_dmabuf_scenes as d

CARD = next(c for c in ('card1', 'card2', 'card3', 'card0') if os.path.exists('/sys/devices/faux/vkms/drm/' + c)); NUMBER = CARD[4:]
W, H = 1024, 768


class Screen(talk.World):
    """A compositor on the card, in the closed room, and the reader beside it."""

    def __init__(self, scoot, *flags, config=d.QUIET, env={}):
        self.dir = tempfile.mkdtemp(prefix='blood-dmabuf-screen.', dir='/tmp'); os.makedirs(self.dir + '/config/scoot'); open(self.dir + '/config/scoot/config.toml', 'w').write(config)
        env = dict(os.environ, XDG_RUNTIME_DIR=self.dir, XDG_CONFIG_HOME=self.dir + '/config', RUST_LOG='info', NO_COLOR='1', **env); env.pop('WAYLAND_DISPLAY', None); env.pop('SCOOT_SOCKET', None)
        self.err = open(self.dir + '/err', 'w')
        self.proc = subprocess.Popen(['bash', HERE + '/vkms-room.sh', scoot, '--tty', '--socket', self.dir + '/s', *flags], env=env, stdout=self.err, stderr=self.err)
        self.clients, self.lines, self.knows, self.scoot, self.shots = [], [], [], scoot, []
        end = time.time() + 20
        while not (os.path.exists(self.dir + '/s') and os.path.exists(self.dir + '/wayland-1')) and time.time() < end and self.proc.poll() is None: time.sleep(0.02)
        if not os.path.exists(self.dir + '/s'): raise SystemExit(open(self.dir + '/err').read())
        self.ipc = talk.socket.socket(talk.socket.AF_UNIX); self.ipc.connect(self.dir + '/s'); self.file = self.ipc.makefile('rw')
        self.still(200)
        self.pid = int(subprocess.run(['pgrep', '-f', f'^{re.escape(scoot)} --tty --socket {self.dir}/s'], capture_output=True, text=True).stdout.split()[0])
        self.see = subprocess.Popen(['sudo', '-n', sys.executable, '-I', HERE + '/vkms-see.py', '/dev/dri/' + CARD, NUMBER, str(W), str(H)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); self.see.stdout.readline()

    def screen(self, still=True):
        """What the card shows, as RGB, and how."""
        if still: self.still(60); time.sleep(0.05)
        self.see.stdin.write(f'see {self.dir}/seen\n'); self.see.stdin.flush(); how = json.loads(self.see.stdout.readline())
        p = open(self.dir + '/seen', 'rb').read(); out = bytearray(W * H * 3)
        for c, to in ((2, 0), (1, 1), (0, 2)): out[to::3] = p[c::4]
        return bytes(out), how

    def said(self): return re.sub(r'\x1b\[[0-9;]*m', '', open(self.dir + '/err').read())

    def end(self):
        self.see.stdin.close(); self.see.wait()
        up = self.proc.poll() is None
        if up: self.ask_to_end()
        try: code = self.proc.wait(15)
        except subprocess.TimeoutExpired: self.proc.kill(); code = 'it would not end'
        said = self.said(); self.err.close(); talk.shutil.rmtree(self.dir, ignore_errors=True)
        return (code if up else f'GONE with {code}'), said

    def ask_to_end(self): os.kill(self.pid, 15)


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


def steps(w):
    """Moments to look at the screen."""
    yield 'nothing'
    c = d._client(w); a = c.window('a', 0xff336699); yield 'a window'
    b = c.window('b', 0xffcc8844); yield 'two windows'
    w.move(300, 300); yield 'the pointer moved'
    w.move(1020, 765); yield 'the pointer in the corner'
    w.move(0, 0); yield 'the pointer at the origin'
    s = d._window(c, 400, 700); fd, m = d.dmabuf(d.picture(400, 700, 1600)); d._show(s, d._params(c, (fd, 0, 1600)).create_immed(400, 700, d.XR, 0)); c.sync(); yield 'a window in a dma-buf'
    w.act('focus-column-left'); yield 'scrolled'
    s.top.destroy(); s.xdg.destroy(); s.destroy(); c.sync(); yield 'a window less'
    w.key('super+f') if False else w.act('fullscreen'); yield 'one over all of it'


def full(w):
    """A client that fills the screen with buffers a card can show."""
    c = d._client(w); s = d._window(c, W, H); s.top.set_fullscreen(None); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure'))
    bs = []
    for k in range(3): fd, m = d.dmabuf(bytes(((x * (k + 1)) & 255) for x in range(W * 4)) * H); bs.append(d._params(c, (fd, 0, W * 4)).create_immed(W, H, d.XR, 0))
    for i in range(6): d._show(s, bs[i % 3]); c.sync(); yield f'full, buffer {i}'
    w.move(500, 400); yield 'full, the pointer over it'
    c2 = w.client('b'); c2.shm = c2.bind('wl_shm')
    p = c2.bind('wl_compositor').create_surface(); l = c2.bind('zwlr_layer_shell_v1').get_layer_surface(p, None, 3, 'x'); l.set_size(200, 40); l.set_anchor(1); p.commit(); c2.sync(); l.ack_configure(c2.value(l.label, 'configure')); p.attach(c2.buffer(200, 40, 0xffff0000), 0, 0); p.commit(); c2.sync(); yield 'a strip over it'
    l.destroy(); p.destroy(); c2.sync(); yield 'the strip is gone'
    d._show(s, bs[1]); yield 'full again'
    s.top.unset_fullscreen(); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure')); d._show(s, bs[2]); yield 'not full any more'
    c.sock.close(); yield 'the client left'


SCENES = {'steps': steps, 'full': full}

if __name__ == '__main__':
    rust, blood = sys.argv[1:3]; bad = 0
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
            print(f'{name} | {run} | ended with {code}'); bad += code != 0
            for l in said.splitlines():
                if re.search('renderer chosen|shows|scanout|direct|plane|refused|fail|warn|error', l, re.I): print('    ', l[-230:])
        first = runs[0][0]
        for run in list(seen)[1:]:
            for (step, a), (_, b) in zip(seen[first], seen[run]):
                n, most = apart(a, b); print(f"{name} | {step} | {run} from {first}: {n} by {most}{'  WRONG' if most > 3 and run.startswith('blood') else ''}"); bad += most > 3 and run.startswith('blood')
    print(f'{bad} wrong'); sys.exit(bad > 0)
