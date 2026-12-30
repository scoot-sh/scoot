#!/usr/bin/env python3
"""Has the Rust compositor, twice, and the Blood one wear, change and lose looks
over the control socket, and compares every answer, event and screenshot.

    compositor-looks.py RUST_SCOOT BLOOD_SCOOT LOOKS

LOOKS is a folder with the looks afterglow and linen. Nothing of the user's is
read or written: each run has a home of its own and no session bus.
"""
import base64, difflib, json, os, re, shutil, signal, socket, subprocess, sys, tempfile, time
sys.path.append(os.path.dirname(os.path.abspath(__file__)) + '/..'); import stopped


class Run:
    def __init__(self, scoot, looks, config=''):
        self.dir = tempfile.mkdtemp(prefix='blood-motion-looks.')
        d = lambda n: os.path.join(self.dir, n)
        for n in ('run', 'home', 'state', 'config/scoot', 'data', 'cache'): os.makedirs(d(n))
        os.chmod(d('run'), 0o700)
        self.path = d('config/scoot/config.toml')
        self.config(config)
        self.env = {'PATH': '/run/current-system/sw/bin', 'HOME': d('home'), 'XDG_RUNTIME_DIR': d('run'), 'XDG_STATE_HOME': d('state'), 'XDG_CONFIG_HOME': d('config'), 'XDG_DATA_HOME': d('data'), 'XDG_CACHE_HOME': d('cache'), 'SCOOT_LOOKS_DIR': looks, 'NO_COLOR': '1', 'LANG': 'C.UTF-8'}
        self.log, self.out = open(d('log'), 'w'), []
        self.scoot = scoot
        self.start()

    def start(self):
        self.proc = subprocess.Popen([self.scoot, '--headless', '--width', '320', '--height', '200', '--socket', os.path.join(self.dir, 'ipc')], env=self.env, stdout=self.log, stderr=self.log, start_new_session=True, preexec_fn=stopped.tied())
        for _ in range(200):
            try: return self.call('version')
            except OSError: time.sleep(0.02)
        raise SystemExit('it does not answer')

    def config(self, text):
        with open(self.path, 'w') as f: f.write(text)

    def open(self):
        s = socket.socket(socket.AF_UNIX); s.settimeout(60); s.connect(os.path.join(self.dir, 'ipc')); return s

    def send(self, s, request):
        kind, more = (request, {}) if isinstance(request, str) else next(iter(request.items()))
        s.sendall(json.dumps({'type': kind, **more}).encode() + b'\n')

    def read(self, s):
        have = b''
        while not have.endswith(b'\n'):
            x = s.recv(1 << 20)
            if not x: return None
            have += x
        return [json.loads(l) for l in have.splitlines()]

    def call(self, request):
        s = self.open()
        self.send(s, request)
        r = self.read(s)
        s.close()
        return r[0] if r else r

    def note(self, what, r):
        if 'unknown variant' in str(r): raise SystemExit(f'not a request: {what}')
        text = json.dumps(r, sort_keys=True).replace(self.dir, 'DIR')
        self.out.append(f'{what}: {text}')
        return r

    def ask(self, request, what=None): return self.note(what or json.dumps(request), self.call(request))

    def listen(self):
        self.ear = self.open()
        self.send(self.ear, {'subscribe': {'events': ['look', 'toast']}})
        self.read(self.ear)

    def heard(self, wait=0.4):
        self.ear.settimeout(wait)
        all = []
        while True:
            try: x = self.read(self.ear)
            except (TimeoutError, socket.timeout): break
            if x is None: all.append('closed'); break
            all += x
        self.note('  heard', all)

    def shot(self, what):
        r = self.call({'screenshot': {'cursor': False}})
        png = json.dumps(r)
        found = re.search(r'"([A-Za-z0-9+/=]{100,})"', png)
        name = os.path.join(self.dir, 'shot.png')
        with open(name, 'wb') as f: f.write(base64.b64decode(found.group(1)))
        sum = subprocess.run(['magick', name, '-format', '%# %w %h', 'info:'], capture_output=True, text=True).stdout
        self.out.append(f'{what}: picture {sum}')

    def stop(self):
        self.proc.send_signal(signal.SIGTERM)
        try: code = self.proc.wait(10)
        except subprocess.TimeoutExpired: code = 'does not end'; self.proc.kill(); self.proc.wait()
        self.out.append(f'ended: {code}; left in the runtime folder: {sorted(os.listdir(os.path.join(self.dir, "run")))}; in the state: {sorted(os.listdir(os.path.join(self.dir, "state")))}')

    def clear(self): shutil.rmtree(self.dir)


def private(r): return os.path.join(r.dir, 'run', 'scoot-look-wayland-1')


def layer(r, text, name='own'):
    d = os.path.join(r.dir, name)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, 'scoot.toml'), 'w') as f: f.write(text)
    link = os.path.join(private(r), 'look')
    if os.path.lexists(link): os.unlink(link)
    os.symlink(d, link)


def story(r):
    r.listen()
    r.ask('looks')
    r.ask('reload_look'); r.heard()
    for bad in ('../x', '', 'Dusk', '/etc', 'no-such-look'): r.ask({'look_apply': {'name': bad}})
    r.ask({'look_apply': {'name': 'linen', 'for_ms': 300}}, 'for a while, with none worn')
    r.shot('nothing worn')
    # A change; another while it runs is refused.
    a, b = r.open(), r.open()
    r.send(a, {'look_apply': {'name': 'afterglow'}}); time.sleep(0.004); r.send(b, {'look_apply': {'name': 'linen'}})
    r.note('second at once', r.read(b)); r.note('first', r.read(a)); r.heard()
    time.sleep(1.5); r.shot('afterglow')
    r.ask('looks'); r.ask('reload_look'); r.heard()
    r.ask({'look_apply': {'name': 'linen', 'for_ms': 1500}}); r.heard()
    r.ask('looks', 'in the meantime')
    time.sleep(5); r.heard(); r.ask('looks', 'and after'); r.shot('afterglow again')
    # Chosen again in the meantime: it stays.
    r.ask({'look_apply': {'name': 'linen', 'for_ms': 1500}}); r.ask({'look_apply': {'name': 'linen'}})
    time.sleep(3); r.ask('looks', 'still linen'); r.shot('linen'); r.heard()
    # The user's own.
    r.config('[layout]\ngap = 20\n[appearance]\nfocus_ring_width = 2\nbackground_color = "#123456"\n')
    r.ask('reload'); r.shot('own ground'); r.heard()
    r.config('[appearance]\nbackground_color = "red"\n')
    r.ask('reload'); r.shot('ground that is none'); r.heard()
    r.config('[appearance\n')
    r.ask('reload_look'); r.shot('config broken'); r.heard()
    os.unlink(r.path)
    r.ask('reload', 'no config'); r.ask('reload_look')
    # Looks of our own making, right and wrong.
    layer(r, '[appearance]\nbackground_color = "#208040"\nfocus_ring_glow = 0.5\n[wallpaper]\ntransition = "fade"\nduration-ms = "250"\n')
    r.ask('reload'); r.heard(); r.shot('own look')
    r.ask('reload_look'); r.heard()
    for wrong in ('[appearance]\nprefer_no_csd = true\n', '[appearance]\nfocus_ring_width = 65\n', '[appearance]\nbackground_color = "red"\n', '[appearance]\nfocus_ring_glow = 2.0\n', '[appearance]\nwindow_shadow = "odd"\n', '[wallpaper]\nimage = "x.png"\n', '[wallpaper]\nscheme = "blue"\n', '[wallpaper.times]\nday = "07:00"\n', '[wallpaper]\ncommand = "x"\n', '[wallpaper.output."a/b"]\ncolor = "#112233"\n', '[wallpaper.variant.a]\ntime = "day"\n'):
        layer(r, wrong); r.ask('reload', wrong); r.ask('reload_look', wrong)
    r.heard(); r.shot('none of them')
    os.unlink(os.path.join(r.dir, 'own', 'scoot.toml'))
    r.ask('reload', 'no layer in the look'); r.ask('reload_look', 'no layer in the look'); r.heard()
    os.unlink(os.path.join(private(r), 'look'))
    r.ask('reload', 'taken off'); r.heard(); r.shot('taken off')
    r.stop()


def outside(r):
    """The user's own look, and a second session that wears it."""
    r.stop()
    d = os.path.join(r.dir, 'state', 'scoot'); os.makedirs(d)
    look = os.path.join(r.dir, 'worn'); os.makedirs(look)
    with open(os.path.join(look, 'scoot.toml'), 'w') as f: f.write('[appearance]\nbackground_color = "#804020"\n')
    with open(os.path.join(look, 'render.json'), 'w') as f: f.write('{"name":"worn","source_hash":"abc"}')
    os.symlink('../../worn', os.path.join(d, 'look'))
    r.start(); r.shot('begins with the look')
    r.listen(); r.ask('reload', 'the same look'); r.heard()
    r.ask({'look_apply': {'name': 'afterglow'}}); time.sleep(1.5); r.shot('changed')
    r.stop()
    r.out.append('the user still wears ' + os.readlink(os.path.join(d, 'look')))


def play(scoot, looks, tell):
    r = Run(scoot, looks)
    try: tell(r)
    finally:
        if r.proc.poll() is None: r.proc.kill(); r.proc.wait()
        if '--keep' in sys.argv: print(scoot, r.dir)
        else: r.clear()
    return r.out


rust, blood, looks = sys.argv[1:4]
bad = known = 0
for tell in (story, outside):
    a, b, c = play(rust, looks, tell), play(blood, looks, tell), play(rust, looks, tell)
    if '--show' in sys.argv: print('\n'.join(x[:700] for x in b))
    print(f'{tell.__name__}: {len(a)} answers; Rust differs from itself in {sum(x != y for x, y in zip(a, c))}')
    for x, y, z in zip(a, b, c):
        # Known: Blood's scoot leaves the wallpaper to others, and it ends in
        # order where Rust dies and leaves its folder and sockets.
        if y != x and (y == x.replace(', "wallpaper"]', ']') or x.startswith('ended: -15') and y.startswith('ended: 0; left in the runtime folder: [];')): known += 1; continue
        if x != y and x == z: bad += 1; print('  rust  ' + x[:900]); print('  blood ' + y[:900])
        elif x != y: print('  shaky ' + x[:900]); print('  blood ' + y[:900])
print(('all the same' if not bad else f'{bad} different') + f', but for {known} known')
sys.exit(bad != 0)
