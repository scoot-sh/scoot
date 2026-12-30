#!/usr/bin/env python3
"""Plays the same Wayland clients against several compositors and compares what
each client was told, event by event.

    compositor-talk.py RUST_SCOOT BLOOD_SCOOT [SCENE ...]

Each scene is a function in compositor_scenes.py. It runs against Rust, Blood
and Rust again, each a headless compositor of its own; the third run is the
control. The protocols are read from src/scoot-protocols/xml, so any request
can be written down by name. Serials, times and descriptors are shown as #, t
and fd.
"""
import array, errno, json, os, re, select, shutil, signal, socket, struct, subprocess, sys, tempfile, time
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(HERE, '..'))
import stopped
XML = os.path.join(HERE, '..', '..', 'src', 'scoot-protocols', 'xml')
IFACES = {}
# With APART=n pictures may differ by n in a channel, as two GPU renderers' do.
APART = os.environ.get('APART')
for name in os.listdir(XML):
    for i in ET.parse(os.path.join(XML, name)).getroot().iter('interface'):
        read = lambda tag: [(m.get('name'), [(a.get('name'), a.get('type'), a.get('interface'), a.get('allow-null') == 'true') for a in m.iter('arg')]) for m in i.iter(tag)]
        IFACES[i.get('name')] = (read('request'), read('event'))


class Gone(Exception):
    pass


class Thing:
    """An object of a client's: thing.request(...) sends the request."""

    def __init__(self, client, iface, id, version, label):
        self.client, self.iface, self.id, self.version, self.label = client, iface, id, version, label

    def __getattr__(self, name):
        requests = IFACES[self.iface][0]
        for op, (n, args) in enumerate(requests):
            if n == name.rstrip('_'):
                return lambda *given: self.client.send(self, op, args, given)
        raise AttributeError(f'{self.iface} has no request {name}')


class Client:
    # How long to try again when no descriptor may be sent.
    patience = 0

    def __init__(self, world, name, quiet=()):
        self.world, self.name = world, name
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.connect(os.path.join(world.dir, 'wayland-1'))
        self.sock.settimeout(5)
        self.things, self.counts, self.free = {}, {}, []
        self.next, self.have, self.fds, self.gone, self.sent = 2, b'', [], False, 0
        # What was said since the last look, and the last event of each kind.
        self.log, self.last, self.got = [], {}, []
        self.display = self.thing('wl_display', 1, 1)
        self.registry = self.display.get_registry()
        self.globals, self.outputs, self.bound = {}, [], set()
        self.sync()
        self.log.clear()

    def thing(self, iface, id, version):
        n = self.counts[iface] = self.counts.get(iface, 0) + 1
        t = self.things[id] = Thing(self, iface, id, version, f'{iface}{n}')
        return t

    def bind(self, iface, version=None):
        name, most = self.globals[iface]
        return self.registry.bind(name, iface, min(version or most, most))

    def send(self, thing, op, args, given):
        body, fds, made, given = b'', [], None, list(given)
        for name, kind, iface, null in args:
            if kind == 'new_id':
                version = thing.version
                if iface is None:
                    iface, version = given.pop(0), given.pop(0)
                    s = iface.encode() + b'\0'
                    body += struct.pack('=I', len(s)) + s + b'\0' * (-len(s) % 4) + struct.pack('=I', version)
                id = self.free.pop() if self.free else self.next
                if id == self.next: self.next += 1
                made = self.thing(iface, id, version)
                body += struct.pack('=I', id)
                continue
            x = given.pop(0)
            if kind == 'object': body += struct.pack('=I', x.id if x else 0)
            elif kind == 'uint': body += struct.pack('=I', x & 0xffffffff)
            elif kind == 'int': body += struct.pack('=i', x)
            elif kind == 'fixed': body += struct.pack('=i', int(x * 256))
            elif kind == 'fd': fds.append(x)
            elif kind == 'string' and x is None: body += struct.pack('=I', 0)
            else:
                s = x if isinstance(x, bytes) else x.encode() + b'\0' if kind == 'string' else x
                body += struct.pack('=I', len(s)) + s + b'\0' * (-len(s) % 4)
        # When each surface committed last, for whoever asks what counts already.
        self.sent += 1
        if thing.iface == 'wl_surface' and IFACES[thing.iface][0][op][0] == 'commit': thing.committed = self.sent
        data = struct.pack('=II', thing.id, (len(body) + 8) << 16 | op) + body
        until = time.time() + self.patience
        while True:
            try: self.sock.sendmsg([data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', fds))] if fds else [])
            except OSError as e:
                # Too many descriptors of this user are on their way, whoever sent them.
                if e.errno == errno.ETOOMANYREFS and time.time() < until: time.sleep(.05); continue
                # Else what it was told last is still to be read.
            break
        return made

    def hear(self, wait=0.0):
        """Reads what is there; true when something was."""
        if self.gone or not select.select([self.sock], [], [], wait)[0]: return False
        try:
            data, control, _, _ = self.sock.recvmsg(65536, 4096)
        except OSError:
            data = b''; control = []
        for level, kind, value in control:
            fds = array.array('i'); fds.frombytes(value[:len(value) // 4 * 4]); self.fds += fds
        if not data:
            self.gone = True
            self.log.append('cut off')
            return False
        self.have += data
        while len(self.have) >= 8:
            id, head = struct.unpack('=II', self.have[:8])
            if len(self.have) < head >> 16: break
            body, self.have = self.have[8:head >> 16], self.have[head >> 16:]
            self.event(id, head & 0xffff, body)
        return True

    def event(self, id, op, body):
        thing = self.things.get(id)
        if thing is None: self.log.append(f'an event to nothing: {id}'); return
        name, args = IFACES[thing.iface][1][op]
        shown, values, at = [], [], 0
        for a, kind, iface, null in args:
            if kind == 'fd':
                x = self.fds.pop(0) if self.fds else None
                shown.append('fd'); values.append(x)
                continue
            x, = struct.unpack_from('=i' if kind in ('int', 'fixed') else '=I', body, at); at += 4
            if kind in ('string', 'array'):
                raw = body[at:at + x]; at += (x + 3) // 4 * 4
                x = sorted(struct.unpack(f'={len(raw) // 4}I', raw)) if a in ('states', 'state', 'capabilities') else (raw[:-1].decode('utf8', 'replace') if x else None) if kind == 'string' else list(struct.unpack(f'={len(raw) // 4}I', raw)) if len(raw) % 4 == 0 else list(raw)
                shown.append(json.dumps(x) if a not in ('identifier', 'name') or kind == 'array' else json.dumps(x) if not x or len(x) < 20 else 'id')
            elif kind == 'new_id':
                x = self.thing(iface, x, thing.version); shown.append(x.label)
            elif kind == 'object':
                x = self.things.get(x) if x else None; shown.append(x.label if x else 'null')
            elif kind == 'fixed': x /= 256; shown.append(f'{x:g}')
            elif 'serial' in a or thing.iface == 'wl_registry' and a == 'name': shown.append('#')
            elif a in ('time', 'tv_nsec', 'tv_sec_lo', 'tv_sec_hi', 'seq_lo', 'utime_hi', 'utime_lo'): shown.append('t')
            else: shown.append(str(x))
            values.append(x)
        self.last[thing.label, name] = self.last[thing.iface, name] = values
        if thing.iface == 'wl_registry' and name == 'global': 
            self.globals[values[1]] = (values[0], values[2])
            if values[1] == 'wl_output': self.outputs.append(values[0])
        if thing.iface == 'wl_display' and name == 'delete_id':
            if self.things.pop(values[0], None) and values[0] < 0xff000000: self.free.append(values[0]); self.free.sort(reverse=True)
            return
        if thing.iface == 'wl_display' and name == 'error': shown = [shown[0], shown[1], '...']
        if thing.iface == 'wl_callback' and thing.label in self.syncs: self.syncs.discard(thing.label); return
        self.log.append(f'{thing.label}.{name}({", ".join(shown)})')
        self.got.append((thing, name, values))

    syncs = frozenset()

    def sync(self):
        if self.gone: return
        cb = self.display.sync()
        if not self.syncs: self.syncs = set()
        self.syncs.add(cb.label)
        end = time.time() + 5
        while cb.label in self.syncs and not self.gone and time.time() < end: self.hear(0.5)
        if cb.label in self.syncs and not self.gone: self.log.append('no answer')

    def value(self, of, name, at=0):
        return self.last[of, name][at]

    # Small things every scene needs.

    def window(self, title='w', color=0xff336699, size=None):
        for need, attr in (('wl_compositor', 'compositor'), ('wl_shm', 'shm'), ('xdg_wm_base', 'shell')):
            if not hasattr(self, attr): setattr(self, attr, self.bind(need))
        s = self.compositor.create_surface()
        x = self.shell.get_xdg_surface(s)
        t = x.get_toplevel()
        t.set_title(title); t.set_app_id(title)
        s.commit()
        self.sync(); self.world.still()
        self.sync()
        w, h = size or self.last[t.label, 'configure'][:2]
        s.first = self.value(x.label, 'configure'); x.ack_configure(s.first)
        s.attach(self.buffer(w or 300, h or 200, color), 0, 0)
        s.commit()
        self.sync(); self.world.still(); self.sync()
        s.xdg, s.top = x, t
        return s

    def buffer(self, w, h, color, format=0):
        if not hasattr(self, 'shm'): self.shm = self.bind('wl_shm')
        fd = os.memfd_create('talk')
        os.write(fd, struct.pack('=I', color) * (w * h))
        pool = self.shm.create_pool(fd, w * h * 4)
        b = pool.create_buffer(0, w, h, w * 4, format)
        pool.destroy(); os.close(fd)
        return b


class World:
    # Those that run, for a script that is told to end.
    up = set()

    def __init__(self, scoot, config='', flags=(), env={}, size=(1280, 800), inside=None):
        self.dir = tempfile.mkdtemp(prefix='blood-session-talk.', dir='/tmp')
        os.makedirs(self.dir + '/config/scoot')
        open(self.dir + '/config/scoot/config.toml', 'w').write(config)
        env = dict(os.environ, XDG_RUNTIME_DIR=self.dir, XDG_CONFIG_HOME=self.dir + '/config', **env)
        env.pop('WAYLAND_DISPLAY', None); env.pop('SCOOT_SOCKET', None)
        if inside: env['WAYLAND_DISPLAY'] = inside.dir + '/wayland-1'
        if 'SCOOT_TEST_HOTPLUG' in env:
            env['SCOOT_TEST_HOTPLUG'] = self.dir + '/plug'; os.mkfifo(self.dir + '/plug')
            self.plug = os.open(self.dir + '/plug', os.O_RDWR | os.O_NONBLOCK)
        self.err = open(self.dir + '/err', 'w')
        self.proc = subprocess.Popen([scoot, '--nested' if inside else '--headless', '--width', str(size[0]), '--height', str(size[1]), '--socket', self.dir + '/s', *flags], env=env, stdout=self.err, stderr=self.err, preexec_fn=stopped.tied())
        World.up.add(self)
        self.clients, self.lines, self.knows, self.scoot, self.shots = [], [], [], sys.argv[1], []
        end = time.time() + 10
        while not (os.path.exists(self.dir + '/s') and os.path.exists(self.dir + '/wayland-1')) and time.time() < end: time.sleep(0.02)
        self.ipc = socket.socket(socket.AF_UNIX); self.ipc.connect(self.dir + '/s'); self.file = self.ipc.makefile('rw')
        self.still()

    def client(self, name):
        c = Client(self, name); self.clients.append(c); return c

    def ask(self, **request):
        self.file.write(json.dumps(request) + '\n'); self.file.flush()
        r = json.loads(self.file.readline())
        if r.get('type') == 'error': self.note('refused', r['message'])
        return r

    def still(self, ms=40):
        # wait_idle ends its connection.
        s = socket.socket(socket.AF_UNIX); s.connect(self.dir + '/s'); f = s.makefile('rw')
        f.write(json.dumps({'type': 'wait_idle', 'quiet_ms': ms, 'timeout_ms': 3000}) + '\n'); f.flush(); f.readline(); s.close()

    def replug(self, what):
        """+ plugs an output in, - takes the newest away. Rust: only its debug builds."""
        import time
        os.write(self.plug, what.encode()); time.sleep(0.15); self.still()

    def tell(self, name, *fields, **request):
        """An answer over the socket, or some fields of each thing in it."""
        r = self.ask(**request)
        for x in r.get(name, r) if name else [r]: self.note(name, ' '.join(f'{f}={x.get(f)}' for f in fields or sorted(x)))

    def move(self, x, y): self.ask(type='pointer_move', x=x, y=y)
    def button(self, pressed, button='left'): self.ask(type='pointer_button', button=button, pressed=pressed)
    def key(self, keys): self.ask(type='key', keys=keys)
    def act(self, *words):
        r = subprocess.run([self.scoot, 'msg', 'action', *words], env=dict(os.environ, SCOOT_SOCKET=self.dir + '/s'), capture_output=True, text=True)
        if r.returncode: self.note('refused', r.stdout + r.stderr)

    def pixels(self, cursor=False, crop=None, **more):
        """A screenshot as RGB bytes, or the `crop` (x, y, w, h) of it."""
        import base64
        r = self.ask(type='screenshot', cursor=cursor, **more)
        data = r.get('png') or r.get('data')
        cut = ['-crop', '%dx%d+%d+%d' % (crop[2], crop[3], crop[0], crop[1])] if crop else []
        return subprocess.run(['magick', 'png:-', *cut, '-alpha', 'off', '-depth', '8', 'rgb:-'], input=base64.b64decode(data), capture_output=True).stdout

    def shot(self, name, cursor=False, crop=None):
        """The picture, as a hash of its pixels."""
        import hashlib
        p = self.pixels(cursor, crop)
        # Blood writes on the red of a lost locker why and how to get out; what is around the words is compared.
        if p[:3] == b'\xff\0\0' and len(p) == 1280 * 800 * 3 and not crop: p = p[:1280 * 290 * 3] + p[1280 * 510 * 3:]
        if APART: self.shots.append((name, p)); self.note(name, 'taken'); return
        self.note(name, f'{len(p)} bytes {hashlib.sha256(p).hexdigest()[:16]}')

    def known(self, pattern, why):
        """Lines that may differ, and why that is right."""
        self.knows.append((pattern, why))

    def fresh(self):
        """Forgets what was heard so far: how clients came up is not the matter."""
        self.still()
        for c in self.clients:
            c.sync(); c.log.clear()

    def note(self, what, value): self.lines.append(f'{what}: {value}')

    def look(self, what):
        """Writes down what every client heard since the last look."""
        self.still()
        for c in self.clients: c.sync()
        self.lines.append(f'-- {what}')
        for c in self.clients:
            while c.hear(0.02): pass
            # Order counts for each object, not from one to the other.
            self.lines += [f'{c.name}: {l}' for l in sorted(c.log, key=lambda l: l.split('.')[0])]
            c.log.clear()

    def end(self):
        alive = self.proc.poll() is None
        self.lines.append('the compositor is ' + ('up' if alive else f'GONE ({self.proc.returncode})'))
        if alive: self.proc.send_signal(signal.SIGTERM)
        try: self.proc.wait(5)
        except subprocess.TimeoutExpired: self.proc.kill(); self.proc.wait(); self.lines.append('and would not end')
        self.err.close(); self.file.close(); self.ipc.close()
        if hasattr(self, 'plug'): os.close(self.plug); del self.plug
        self.said = open(self.dir + '/err', errors='replace').read()
        shutil.rmtree(self.dir, ignore_errors=True); World.up.discard(self)
        return self.lines

    @staticmethod
    def drop():
        """Ends all that run and takes their folders away, from the middle of anything."""
        for w in list(World.up):
            # Not by Popen, whose lock may be held.
            if w.proc.returncode is None: os.kill(w.proc.pid, signal.SIGKILL)
            shutil.rmtree(w.dir, ignore_errors=True)


def run(scoot, scene):
    w = World(scoot, getattr(scene, 'config', ''), [*getattr(scene, 'flags', ()), *os.environ.get('FLAGS', '').split()], getattr(scene, 'env', {}))
    try: scene(w)
    except Exception as e: w.lines.append(f'the scene broke: {type(e).__name__} {e}')
    lines = w.end()
    run.shots = w.shots
    return [l for l in lines if not any(re.search(p, l) for p, _ in w.knows)], w.said, w.knows


def furthest(a, b):
    """How far two runs' pictures are apart at most, in one channel of a pixel."""
    if len(a) != len(b): return 256
    return max([0] + [max(map(abs, map(int.__sub__, p, q)), default=0) if len(p) == len(q) else 256 for (_, p), (_, q) in zip(a, b)])


def main():
    import difflib, compositor_scenes, compositor_motion_scenes, compositor_dmabuf_scenes, compositor_remote_scenes, compositor_desk_scenes, compositor_plug_scenes
    rust, blood = sys.argv[1:3]
    scenes = {n: f for m in (compositor_scenes, compositor_motion_scenes, compositor_dmabuf_scenes, compositor_remote_scenes, compositor_desk_scenes, compositor_plug_scenes) for n, f in vars(m).items() if callable(f) and getattr(f, '__module__', '') == m.__name__ and not n.startswith('_') and f.__code__.co_argcount == 1}
    bad = 0; stopped.at_once(World.drop)
    for n in sys.argv[3:] or scenes:
        (a, _, _), pa = run(rust, scenes[n]), run.shots
        (b, said, knows), pb = run(blood, scenes[n]), run.shots
        c, _, _ = run(rust, scenes[n])
        # One that breaks everywhere compares nothing.
        ok = (b == a or b == c) and not any('the scene broke' in l for l in a + b)
        if APART:
            far = furthest(pa, pb)
            print(f'      {len(pa)} pictures, at most {far} apart')
            if far > int(APART): print('      ' + ', '.join(f'{p[0]} {d}' for p, q in zip(pa, pb) if (d := furthest([p], [q])) > int(APART)))
            ok = ok and far <= int(APART)
        bad += not ok
        print(f'{"same" if ok else "DIFFERENT"}  {n}: {len(a)} lines{"" if a == c else " (Rust differs from itself)"}')
        for _, why in knows: print(f'      but {why}')
        if not ok or os.environ.get('SHOW'):
            if os.environ.get('SHOW'): print('\n'.join('    ' + l[:300] for l in a))
            print('\n'.join('    ' + l[:300] for l in difflib.unified_diff(a, b, 'rust', 'blood', lineterm='', n=2)))
            if os.environ.get('LOGS'): print(said)
    print(f'{bad} different')
    sys.exit(1 if bad else 0)


if __name__ == '__main__': main()
