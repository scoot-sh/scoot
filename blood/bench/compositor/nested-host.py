#!/usr/bin/env python3
"""A compositor as a window of a host that is written down here, so that the
host can say anything: gestures in any order, and any answer to a GPU's buffers.
    nested-host.py RUST_SCOOT BLOOD_SCOOT [NAME...]
Gestures: what a client inside hears, by Rust, Blood and Rust again; with - for
Rust only that nothing breaks.
Buffers (Blood alone, on the GPU at $CARD_NODE or /dev/dri/renderD128): what is
attached, and that no host brings it down."""
import array, importlib.util, os, random, select, shutil, signal, socket, struct, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location('talk', HERE + '/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
RUST, BLOOD, NAMES = sys.argv[1], sys.argv[2], sys.argv[3:]
NODE = os.environ.get('CARD_NODE', '/dev/dri/renderD128')
XR = 0x34325258
signal.signal(signal.SIGALRM, lambda *_: (_ for _ in ()).throw(TimeoutError('it hangs')))


class Host(threading.Thread):
    """Takes one client. offer: what it says of dma-bufs; .None for nothing."""

    def __init__(self, path, gestures=3, offer=None, takes=lambda n: 'created'):
        super().__init__(daemon=True); self.listener = socket.socket(socket.AF_UNIX); self.listener.bind(path); self.listener.listen()
        self.globals = [('wl_compositor', 4), ('wl_shm', 1), ('xdg_wm_base', 2), ('wl_seat', 7)] + [('zwp_pointer_gestures_v1', gestures)] * bool(gestures) + [('zwp_linux_dmabuf_v1', 4)] * bool(offer)
        self.offer, self.takes, self.lock = offer, takes, threading.RLock()
        self.things, self.of, self.kinds, self.shown, self.fds, self.asked, self.made, self.ids = {1: 'wl_display'}, {}, {}, [], [], 0, {}, 0xff000000
        self.pending = self.held = None; self.calls = []; self.up = False; self.error = None; self.start()

    def tell(self, id, name, *given, fds=()):
        ops = talk.IFACES[self.things[id]][1]; op = next(i for i, (n, _) in enumerate(ops) if n == name); body = b''
        for (_, kind, _, _), x in zip([a for a in ops[op][1] if a[1] != 'fd'], given):
            if kind == 'fixed': body += struct.pack('=i', int(x * 256))
            elif kind in ('string', 'array'): raw = x.encode() + b'\0' if kind == 'string' else x; body += struct.pack('=I', len(raw)) + raw + b'\0' * (-len(raw) % 4)
            else: body += struct.pack('=I', x & 0xffffffff)
        with self.lock:
            try: self.sock.sendmsg([struct.pack('=II', id, (len(body) + 8) << 16 | op) + body], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', fds))] if fds else [])
            except OSError: pass

    def named(self, iface, name, *given, **more):
        for id in self.of.get(iface, []): self.tell(id, name, *given, **more)

    def run(self):
        self.sock, _ = self.listener.accept(); have = b''
        try:
            while True:
                data, control, _, _ = self.sock.recvmsg(65536, 4096)
                if not data: return
                for _, _, v in control: f = array.array('i'); f.frombytes(v); self.fds += f
                have += data
                while len(have) >= 8:
                    id, head = struct.unpack('=II', have[:8])
                    if len(have) < head >> 16: break
                    body, have = have[8:head >> 16], have[head >> 16:]
                    with self.lock: self.request(id, head & 0xffff, body)
        except Exception as e: self.error = self.error or (None if isinstance(e, ConnectionError) else repr(e))

    def request(self, id, op, body):
        iface = self.things.get(id)
        if iface is None: self.error = f'a request to nothing: {id}'; return
        name, args = talk.IFACES[iface][0][op]; at, got = 0, []
        for a, kind, of, _ in args:
            if kind == 'fd': got.append(self.fds.pop(0)); continue
            if kind == 'new_id' and of is None:
                n, = struct.unpack_from('=I', body, at); of = body[at + 4:at + 3 + n].decode(); at += 4 + (n + 3) // 4 * 4; version, = struct.unpack_from('=I', body, at); at += 4; self.kinds[of] = version
            x, = struct.unpack_from('=I', body, at); at += 4
            if kind == 'new_id': self.things[x] = of; self.of.setdefault(of, []).append(x)
            if kind in ('string', 'array'): at += (x + 3) // 4 * 4
            got.append(x)
        self.did(id, iface, name, got)
        if name in ('destroy', 'release'):
            del self.things[id]; self.of[iface].remove(id)
            if id < 0xff000000: self.tell(1, 'delete_id', id)

    def did(self, id, iface, name, a):
        if name == 'get_registry': [self.tell(a[0], 'global', i + 1, n, v) for i, (n, v) in enumerate(self.globals)]
        elif name == 'sync': self.tell(a[0], 'done', 0); del self.things[a[0]]; self.tell(1, 'delete_id', a[0])
        elif name == 'bind' and self.things[a[1]] == 'wl_seat': self.tell(a[1], 'capabilities', 1)
        elif name == 'get_default_feedback' and self.offer: self.offer(self, a[0])
        elif name == 'get_hold_gesture' and self.kinds.get('zwp_pointer_gestures_v1', 9) < 3: self.error = 'a hold of a host that has none'
        elif name == 'attach': self.pending = a[0]
        elif name == 'frame': self.calls.append(a[0])
        elif name == 'commit':
            if not self.up: self.up = True; self.size(700, 400); return
            if self.pending is None: return
            self.shown.append(self.made.get(self.pending, 'memory' if self.things.get(self.pending) == 'wl_buffer' else f'nothing: {self.pending}'))
            if self.held and self.held != self.pending and self.held in self.things: self.tell(self.held, 'release')
            self.held, self.pending = self.pending, None
            for c in self.calls: self.tell(c, 'done', 0); del self.things[c]; self.of['wl_callback'].remove(c); self.tell(1, 'delete_id', c)
            self.calls.clear()
        elif name == 'add': os.close(a[0])
        elif name == 'create':
            self.asked += 1; what = self.takes(self.asked)
            if what == 'failed': self.tell(id, 'failed')
            elif what == 'created': self.accept(id)
            elif what == 'late': threading.Timer(0.3, lambda: self.accept(id)).start()

    def accept(self, id):
        with self.lock:
            if self.things.get(id) != 'zwp_linux_buffer_params_v1': return
            self.ids += 1; self.things[self.ids] = 'wl_buffer'; self.of.setdefault('wl_buffer', []).append(self.ids); self.made[self.ids] = 'GPU'; self.tell(id, 'created', self.ids)

    def size(self, w, h): self.named('xdg_toplevel', 'configure', w, h, struct.pack('=I', 4)); self.named('xdg_surface', 'configure', 7)

    def enter(self): self.named('wl_pointer', 'enter', 1, self.of['wl_surface'][0], 200.0, 150.0); self.named('wl_pointer', 'frame')


class Inside(talk.World):
    def __init__(self, scoot, renderer='cpu', config='[gestures]\nclient_gestures = true\n[animation]\nenabled = false\n', **host):
        self.dir = tempfile.mkdtemp(prefix='blood-nested-host.', dir='/tmp'); os.makedirs(self.dir + '/config/scoot'); open(self.dir + '/config/scoot/config.toml', 'w').write(config)
        self.host = Host(self.dir + '/host', **host); self.err = open(self.dir + '/err', 'w')
        env = dict(os.environ, XDG_RUNTIME_DIR=self.dir, XDG_CONFIG_HOME=self.dir + '/config', WAYLAND_DISPLAY=self.dir + '/host', SCOOT_RENDERER=renderer); env.pop('SCOOT_SOCKET', None)
        self.proc = subprocess.Popen([scoot, '--nested', '--width', '700', '--height', '400', '--socket', self.dir + '/s'], env=env, stdout=self.err, stderr=self.err)
        self.clients, self.lines, self.knows, self.scoot, self.shots = [], [], [], RUST, []; end = time.time() + 8
        while not (os.path.exists(self.dir + '/s') and os.path.exists(self.dir + '/wayland-1')):
            if time.time() > end or self.proc.poll() is not None: raise RuntimeError('never up: ' + open(self.dir + '/err').read()[-600:])
            time.sleep(0.02)
        self.ipc = socket.socket(socket.AF_UNIX); self.ipc.connect(self.dir + '/s'); self.file = self.ipc.makefile('rw'); self.still()


def fingers(w):
    h = w.host; w.known('.configure|wl_shm1.format', 'how a window comes up is another matter')
    w.known(r'wl_pointer1\.motion\(t, 188, 138\)', "Rust takes a host's enter for a hand's motion since #1430; it is a window that came to the pointer as often")
    c = w.client('a'); s = c.window('a'); g = c.bind('zwp_pointer_gestures_v1'); p = c.bind('wl_seat').get_pointer(); c.l = [g.get_swipe_gesture(p), g.get_pinch_gesture(p), g.get_hold_gesture(p)]
    S, P, H = ('zwp_pointer_gesture_%s_v1' % n for n in ('swipe', 'pinch', 'hold')); surface = h.of['wl_surface'][0]
    begin = lambda k, n, t=5: h.named(k, 'begin', 1, t, surface, n)
    end = lambda k, c=0, t=9: h.named(k, 'end', 1, t, c)
    w.note('bound', f"{h.kinds.get('zwp_pointer_gestures_v1')} {[len(h.of.get(k, [])) for k in (S, P, H)]}")
    h.enter(); w.look('here')
    begin(S, 4); h.named(S, 'update', 6, 1.5, -2.25); end(S); w.look('a swipe')
    begin(S, 4); end(S, 1); w.look('one taken back')
    begin(S, 3); [h.named(S, 'update', 6 + i, -30.0, 0.0) for i in range(5)]; end(S); w.look("the desktop's own")
    begin(P, 2); h.named(P, 'update', 6, 1.0, 1.0, 1.25, -3.5); h.named(P, 'update', 7, 0.0, 0.0, 0.5, 30.0); end(P); w.look('a pinch')
    begin(H, 3); end(H); begin(H, 1); end(H, 1); w.look('rests')
    h.named(S, 'update', 6, 1.0, 1.0); end(S); h.named(P, 'update', 6, 1.0, 1.0, 1.0, 1.0); end(P); end(H); w.look('ends of nothing')
    begin(S, 4); begin(S, 5); end(S); end(S); begin(P, 2); begin(P, 3); end(P); w.look('begun twice')
    begin(S, 4); begin(P, 2); begin(H, 3); h.named('wl_pointer', 'leave', 1, surface); h.named('wl_pointer', 'frame'); w.look('the pointer leaves')
    end(S); end(P); end(H); w.look('too late'); h.enter(); w.fresh()
    begin(S, 4); begin(P, 2); begin(H, 3); h.named('wl_seat', 'capabilities', 0); w.look('the pointer is gone')
    w.note('objects', str([len(h.of.get(k, [])) for k in (S, P, H)]))
    h.named('wl_seat', 'capabilities', 1); w.still(); h.enter(); w.fresh(); w.note('objects', str([len(h.of.get(k, [])) for k in (S, P, H)]))
    begin(S, 4); end(S); begin(H, 2); end(H); w.look('back again')
    w.note('host', str(h.error))


def feedback(rows=((XR, 0),), device=None, lose=0, size=None, picks=None, done=True, junk=None):
    def say(h, id):
        dev = struct.pack('=Q', device if device is not None else os.stat(NODE).st_rdev); table = b''.join(struct.pack('=IIQ', f, 0, m) for f, m in rows); fd = os.memfd_create('table'); os.write(fd, table)
        if junk:
            for _ in range(60): n = junk.choice(['format_table', 'main_device', 'tranche_done', 'tranche_target_device', 'tranche_formats', 'tranche_flags']); raw = junk.randbytes(junk.choice([0, 2, 7, 8, 16, 400])); h.tell(id, n, *([] if n == 'tranche_done' else [junk.getrandbits(junk.choice([4, 32]))] if n in ('format_table', 'tranche_flags') else [raw]), fds=[fd] if n == 'format_table' else [])
        h.tell(id, 'format_table', len(table) if size is None else size, fds=[] if lose else [fd]); h.tell(id, 'main_device', dev); h.tell(id, 'tranche_target_device', dev); h.tell(id, 'tranche_formats', struct.pack(f'={len(picks or rows)}H', *(picks or range(len(rows))))); h.tell(id, 'tranche_flags', 0); h.tell(id, 'tranche_done')
        if done: h.tell(id, 'done')
        os.close(fd)
    return say


# What the host says, and what must be attached then.
HOSTS = {
    'takes them': (dict(offer=feedback()), 'GPU'),
    'takes them late': (dict(offer=feedback(), takes=lambda n: 'late'), 'GPU'),
    'refuses the first': (dict(offer=feedback(), takes=lambda n: 'failed' if n == 1 else 'created'), 'memory'),
    'refuses the second': (dict(offer=feedback(), takes=lambda n: 'failed' if n == 2 else 'created'), 'memory'),
    'refuses all': (dict(offer=feedback(), takes=lambda n: 'failed'), 'memory'),
    'refuses after a new size': (dict(offer=feedback(), takes=lambda n: 'created' if n < 3 else 'failed'), 'memory'),
    'has no feedback': (dict(), 'memory'),
    'has no such format': (dict(offer=feedback(rows=((0x34325241, 0),))), 'memory'),
    'has no such layout': (dict(offer=feedback(rows=((XR, 0x0200000000000001),))), 'memory'),
    'has no such device': (dict(offer=feedback(device=0xdead)), 'memory'),
    'shows with device 0': (dict(offer=feedback(device=0)), 'memory'),
    'names formats that are not there': (dict(offer=feedback(picks=[9, 65535])), 'memory'),
    'has a table of 4 GB': (dict(offer=feedback(size=0xffffffff)), 'memory'),
    'cuts the table short': (dict(offer=feedback(size=9)), 'memory'),
    'never finishes': (dict(offer=feedback(done=False)), None),
    **{f'says anything, {n}': (dict(offer=feedback(junk=random.Random(n))), None) for n in range(6)},
}


def buffers(name):
    how, want = HOSTS[name]; wrong = []; began = time.time(); w = Inside(BLOOD, 'gpu', **how); h = w.host
    try:
        # "late" and "never" take a while by themselves.
        c = w.client('a'); s = c.window('a', 0xff20c040); time.sleep(0.8 if 'late' in name else 0.1)
        for i in range(12):
            s.attach(c.buffer(300, 200, 0xff000000 | i * 9999), 0, 0); s.damage_buffer(0, 0, 999, 999); s.commit(); w.still(5)
            if i in (3, 4, 8): h.size(700 + i * 10, 400 + i)
        time.sleep(0.8 if 'late' in name else 0.1); s.attach(c.buffer(300, 200, 0xff010203), 0, 0); s.damage_buffer(0, 0, 999, 999); s.commit(); w.still()
        shot = w.pixels(); fds = len(os.listdir(f'/proc/{w.proc.pid}/fd'))
        if bytes((1, 2, 3)) * 50 not in shot: wrong.append('the last picture is not there')
        if len(shot) != 780 * 408 * 3: wrong.append(f'the size is another: {len(shot) / 3}')
        if want and (not h.shown or h.shown[-1] != want): wrong.append(f'the host was given {h.shown[-6:]}')
        if any(x.startswith('nothing') for x in h.shown) or not h.shown: wrong.append(f'the host was shown {h.shown}')
        if len(h.of.get('wl_buffer', [])) > 2: wrong.append(f"{len(h.of['wl_buffer'])} buffers are left")
        if len(h.of.get('zwp_linux_buffer_params_v1', [])): wrong.append('params are left')
        for i in range(20): h.size(700 + i, 400); w.still(2)
        # A keyboard's maps come with descriptors that nobody asked for.
        h.named('wl_seat', 'capabilities', 3); w.still(); maps = os.memfd_create('map'); os.write(maps, bytes(64)); [h.named('wl_keyboard', 'keymap', 1, 64, fds=[maps]) for _ in range(30)]; os.close(maps); w.still()
        if not h.of.get('wl_keyboard'): wrong.append('it has no keyboard')
        time.sleep(0.8 if 'late' in name else 0.1); w.still(); more = len(os.listdir(f'/proc/{w.proc.pid}/fd'))
        if more > fds + 1: wrong.append(f'descriptors grew from {fds} to {more}')
    except (OSError, RuntimeError, TimeoutError, KeyError, ValueError) as e: wrong.append(repr(e))
    if h.error: wrong.append(h.error)
    said = w.end()[-1]
    if said != 'the compositor is up': wrong.append(said)
    if want and {'GPU': 'nested: presenting to the host by dma-buf (no read-back)', 'memory': 'nested: presenting to the host by read-back into wl_shm'}[want] not in w.said: wrong.append('the log does not say how the host is given frames')
    print(f"a host that {name} | {h.shown.count('GPU')} from the GPU, {h.shown.count('memory')} from memory | {time.time() - began:.1f} s | {'WRONG: ' + '; '.join(wrong) if wrong else 'right'}", flush=True)
    if wrong or os.environ.get('SHOW'): print('\n'.join('     ' + l for l in w.said.splitlines()[-10:]))
    return bool(wrong)


def gestures(version):
    got = []
    for scoot in (RUST, BLOOD, RUST) if RUST != '-' else (BLOOD,) * 3:
        w = Inside(scoot, gestures=version)
        try: fingers(w)
        except Exception as e: w.lines.append(f'the scene broke: {type(e).__name__} {e}')
        got.append([l for l in w.end() if not any(talk.re.search(p, l) for p, _ in w.knows)])
    a, b, c = got; ok = (b == a or b == c) and not any('broke' in l for l in a + b) and 'host: None' in b; print(f"gestures of version {version} | {len(a)} lines | {'the same' if ok else 'DIFFERENT'} | control {'the same' if a == c else 'DIFFERENT'}", flush=True)
    if not ok:
        import difflib; print('\n'.join('     ' + l for l in list(difflib.unified_diff(a, b, 'rust', 'blood', lineterm='', n=1))[:60]))
    if os.environ.get('SHOW'): print('\n'.join(b))
    return not ok


if __name__ == '__main__':
    unknown = [n for n in NAMES if n not in HOSTS and n not in [f'gestures {v}' for v in (3, 2, 1, 0)]]
    if unknown: sys.exit(f'no scene {unknown}: proves nothing')
    bad = 0
    for v in (3, 2, 1, 0):
        if not NAMES or f'gestures {v}' in NAMES: signal.alarm(90); bad += gestures(v)
    for n in HOSTS:
        if not NAMES or n in NAMES: signal.alarm(60); bad += buffers(n)
    signal.alarm(0); print(f'{bad} wrong'); sys.exit(bool(bad))
